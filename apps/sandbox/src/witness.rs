//! Looks at a frame the way the graphics card does, to judge it from outside.
//!
//! A witness reads two things only: the tag of every section and the table that the shader
//! reads. It casts rays through the boxes and applies the rules of the shader again. It never
//! asks what was decided or why, and it finds the ground that matters on its own.

use std::collections::{BTreeMap, BTreeSet};

use bevy::math::Vec3Swizzles;
use bevy::mesh::MeshTag;
use bevy::prelude::*;
use bevy::render::storage::ShaderBuffer;
use district_demo::Layout;
use strate_core::geometry::{Bounds, OrientedBox};
use strate_core::id::{PartId, SurfaceId};
use strate_core::structure::Role;
use strate_core::surface::{Footing, Surface, WalkMap};

use crate::LogicalWorld;
use crate::apertures::Apertures;
use crate::camera::{Framing, Lens};
use crate::dissolve::{DissolveSettings, FIRST_SLOT, LOBE_ROWS, PLACE_ROWS, Shared, TIGHT};
use crate::explorer::Explorer;
use crate::headless::{app_in, camera_view, face};
use crate::occlusion::{Hidden, Masking, bulk};
use crate::places::PLACES;
use crate::projection::Section;
use crate::region::{Lobe, Region, served};
use crate::scenes::Scene;
use crate::trace::skin;
use crate::veil::{PROTECTED, SLOT_SHIFT, Veil};

/// Rays across the picture and down it.
const GRID: [usize; 2] = [128, 72];
/// Distance walked within which a person needs to see the ground, in meters.
const SOON: f32 = 4.0;
/// Height of the samples above the ground, clear of its thickness on screen.
const ABOVE: f32 = 0.06;

struct Solid {
    part: PartId,
    shape: OrientedBox,
    /// Drawn with a mesh of its own, not as a scaled box.
    is_floor: bool,
    tag: u32,
    gone: bool,
    veil: Veil,
}

pub struct Witness {
    pub eye: Vec3,
    solids: Vec<Solid>,
    rows: Vec<[f32; 4]>,
    lobes: Vec<Lobe>,
    radii: [f32; 2],
}

/// Where a ray enters and leaves a box, in shares of the way from `from` to `to`.
fn cross(shape: &OrientedBox, from: Vec3, to: Vec3) -> Option<(f32, f32)> {
    let (mut enter, mut leave) = (f32::MIN, f32::MAX);
    for (axis, half) in shape.axes().into_iter().zip(shape.half.to_array()) {
        let (start, step) = (axis.dot(from - shape.center), axis.dot(to - from));
        if step.abs() < 1e-9 {
            if start.abs() > half {
                return None;
            }
            continue;
        }
        let ends = [(-half - start) / step, (half - start) / step];
        enter = enter.max(ends[0].min(ends[1]));
        leave = leave.min(ends[0].max(ends[1]));
    }
    (enter < leave && enter > 0.0).then_some((enter, leave))
}

impl Witness {
    pub fn of(app: &mut App) -> Self {
        let eye = camera_view(app).translation;
        let mut query = app.world_mut().query::<(&Section, &MeshTag, &Veil, Has<Hidden>)>();
        let solids = query.iter(app.world()).map(|(section, tag, veil, gone)| Solid {
            part: section.part,
            shape: section.bounds,
            is_floor: section.surface.is_some(),
            tag: tag.value,
            gone,
            veil: *veil,
        });
        let mut solids: Vec<Solid> = solids.collect();
        solids.sort_by_key(|s| (s.part, s.shape.center.to_array().map(f32::to_bits)));
        let world = app.world();
        let buffer = &world.resource::<Shared>().0.mask;
        let buffer = world.resource::<Assets<ShaderBuffer>>().get(buffer).unwrap();
        let rows = buffer.cast_slice::<[f32; 4]>().unwrap().to_vec();
        let count = rows[0][3] as usize;
        assert!(rows.len() > FIRST_SLOT);
        // The halo has its own mirror of the shader, tested with the older techniques.
        let lobes = world.resource::<Region>().lobes().take(count).collect();
        let radii = world.resource::<DissolveSettings>().radii();
        Self { eye, solids, rows, lobes, radii }
    }

    /// Whether the shader leaves out the fragment of a solid at this point.
    fn is_open(&self, solid: &Solid, point: Vec3) -> bool {
        if solid.gone {
            return true;
        }
        if solid.tag & PROTECTED != 0 {
            return false;
        }
        let slot = (solid.tag >> SLOT_SHIFT) as usize;
        if slot != 0 {
            let row = self.rows[FIRST_SLOT + 2 * slot];
            let removal = row[0] - 2.0 * (row[0] / 2.0).floor();
            if removal > 0.5 || point.y > row[1] * point.x + row[2] * point.z + row[3] + 0.01 {
                return true;
            }
            let opens = self.rows[FIRST_SLOT + 2 * slot + 1].map(f32::to_bits);
            for place in 0..PLACES {
                let share = (opens[place / 4] >> (8 * (place % 4)) & 0xff) as f32 / 255.0;
                if share > 0.0 && self.stands_before(solid, place, share, point) {
                    return true;
                }
            }
        }
        let strength = solid.veil.strength();
        if strength == 0.0 || self.lobes.is_empty() {
            return false;
        }
        let tight = 1.0 + (TIGHT - 1.0) * solid.veil.tightness();
        let radii = self.radii.map(|r| r * tight);
        let lobes = served(&self.lobes, bulk(&solid.shape)).iter();
        lobes.map(|l| l.opening(self.eye, point, Some(&solid.shape), radii)).fold(0.0, f32::max)
            * strength
            > 0.5
    }

    /// The rule of the shader, from the rows of the table: the ray goes into the volume after
    /// the point, and the solid is not a wall around it seen below its foot.
    fn stands_before(&self, solid: &Solid, place: usize, share: f32, point: Vec3) -> bool {
        let rows = &self.rows[2 + LOBE_ROWS + PLACE_ROWS * place..][..PLACE_ROWS];
        let [slope_x, slope_z, level, height] = rows[0];
        let sides = rows[1][0] as usize;
        let above = |p: Vec3| p.y - slope_x * p.x - slope_z * p.z - level;
        // How far inside a limit the eye and the point stand.
        let (mut enter, mut leave) = (f32::MIN, f32::MAX);
        let mut limit = |near: f32, far: f32| {
            let change = far - near;
            if change.abs() < 1e-9 {
                if near < 0.0 {
                    leave = f32::MIN;
                }
            } else if change > 0.0 {
                enter = enter.max(-near / change);
            } else {
                leave = leave.min(-near / change);
            }
        };
        let (near, far) = (above(self.eye), above(point));
        limit(near, far);
        limit(height * share - near, height * share - far);
        for s in &rows[2..2 + sides] {
            let inside = |p: Vec3| s[0] * p.x + s[1] * p.z + s[2];
            limit(inside(self.eye), inside(point));
        }
        let front = rows[1][1] * point.x + rows[1][2] * point.z + rows[1][3] > 0.0;
        if enter >= leave || !(enter > 1.0 || front && leave > 1.0) {
            return false;
        }
        let at = self.eye.lerp(point, enter);
        let away = solid.shape.rotation.inverse() * (at - solid.shape.center);
        let away = (away.abs() - solid.shape.half).max(Vec3::ZERO).length();
        let touches = if solid.is_floor { at.distance(point) < 1.0 } else { away < 0.5 };
        above(at) >= rows[2][3] || !touches
    }

    /// Which points of the surface of a solid stand before a place, opened that far.
    pub fn shows(&self, solid: usize, place: usize, share: f32) -> Vec<bool> {
        let solid = &self.solids[solid];
        let points = skin(&solid.shape).into_iter();
        points.map(|p| self.stands_before(solid, place, share, p)).collect()
    }

    /// Whether a solid stands right behind a person, seen from the camera.
    pub fn stands_behind(&self, solid: usize, feet: Vec3) -> bool {
        let away = (feet - self.eye).with_y(0.0).normalize();
        let shape = &self.solids[solid].shape;
        let Bounds { min, max } = shape.bounds();
        // From the storey below to the head: a flight runs along the walls of two storeys.
        let level = feet.y.clamp(min.y, max.y);
        let steps = (1..=5).map(|i| (feet + away * (i as f32 * 0.5)).with_y(level));
        (feet.y - level).abs() < 2.0 && steps.into_iter().any(|p| shape.distance(p) < 0.3)
    }

    /// Slope, elevation, and height of a place. A row of the table serves one place after another.
    pub fn plane(&self, place: usize) -> [f32; 4] {
        self.rows[2 + LOBE_ROWS + PLACE_ROWS * place]
    }

    /// How far each section opens for each row of the table of places, and which are protected.
    pub fn openings(&self) -> Vec<(PartId, bool, [f32; PLACES])> {
        let of = |solid: &Solid| {
            let slot = (solid.tag >> SLOT_SHIFT) as usize;
            let row = self.rows[FIRST_SLOT + 2 * slot + 1].map(f32::to_bits);
            let share = |i: usize| (row[i / 4] >> (8 * (i % 4)) & 0xff) as f32 / 255.0;
            let shares = if slot == 0 { [0.0; PLACES] } else { std::array::from_fn(share) };
            (solid.part, solid.tag & PROTECTED != 0, shares)
        };
        self.solids.iter().map(of).collect()
    }

    /// The first solid drawn on the way to a point, and where.
    fn first(&self, to: Vec3, among: &[usize]) -> Option<(usize, f32)> {
        let hits = among.iter().filter_map(|i| {
            let solid = &self.solids[*i];
            let (enter, _) = cross(&solid.shape, self.eye, to)?;
            Some((*i, enter))
        });
        let mut hits: Vec<(usize, f32)> = hits.filter(|(_, enter)| *enter < 1.0).collect();
        hits.sort_by(|a, b| a.1.total_cmp(&b.1).then(a.0.cmp(&b.0)));
        hits.into_iter()
            .find(|(i, enter)| !self.is_open(&self.solids[*i], self.eye.lerp(to, *enter)))
    }

    fn sees(&self, point: Vec3, among: &[usize]) -> bool {
        self.first(point, among).is_none()
    }

    /// Solids that may stand between the eye and a ball.
    fn near(&self, center: Vec3, radius: f32) -> Vec<usize> {
        let toward = center - self.eye;
        let is_near = |s: &Solid| {
            let offset = s.shape.center - self.eye;
            let along = (offset.dot(toward) / toward.length_squared()).clamp(0.0, 1.0);
            (offset - toward * along).length() < s.shape.half.length() + radius
        };
        (0..self.solids.len()).filter(|i| is_near(&self.solids[*i])).collect()
    }
}

/// Ground that a person walks to within a few steps, found on a fine grid of points that spread
/// from the feet, and the floors on the way. It shares nothing with the search for places.
pub fn ground_ahead(
    map: &WalkMap,
    footing: Footing,
    reach: f32,
) -> (Vec<Vec3>, BTreeSet<SurfaceId>) {
    const STEP: f32 = 0.4;
    let mut known: BTreeMap<(SurfaceId, i32, i32), f32> = BTreeMap::new();
    let mut edge = vec![(footing.surface, footing.position, 0.0)];
    let mut out = Vec::new();
    while !edge.is_empty() {
        let mut next = Vec::new();
        for (floor, at, away) in edge {
            let cell = |p: Vec3| ((p.x / STEP).round() as i32, (p.z / STEP).round() as i32);
            let (x, z) = cell(at);
            if known.get(&(floor, x, z)).is_some_and(|before| *before <= away) {
                continue;
            }
            let surface = map.surface(floor).unwrap();
            if known.insert((floor, x, z), away).is_none() {
                // Off the grid, or a whole row would hide behind one thin rail.
                let turn = 2.4 * out.len() as f32;
                let to = at.xz() + Vec2::from_angle(turn) * STEP * 0.45;
                out.push(if surface.boundary.contains(to, 0.0) { surface.at(to) } else { at });
            }
            for (dx, dz) in [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)] {
                let to = at.xz() + Vec2::new(dx, dz) * STEP;
                if away + STEP <= reach && surface.boundary.contains(to, 0.0) {
                    next.push((floor, surface.at(to), away + STEP));
                }
            }
            for portal in map.exits(floor) {
                let [a, b] = portal.ends;
                let share = (at - a).dot(b - a) / (b - a).length_squared();
                let gate = a.lerp(b, share.clamp(0.0, 1.0));
                let away = away + gate.distance(at);
                if gate.distance(at) <= 1.5 * STEP && away <= reach {
                    next.push((portal.other(floor), gate, away));
                }
            }
        }
        edge = next;
    }
    (out, known.into_keys().map(|(floor, _, _)| floor).collect())
}

/// What a person can read in one frame. All shares go from 0 to 1.
#[derive(Clone, Debug)]
pub struct Reading {
    /// Points of the figure in sight.
    pub body: f32,
    /// Ground within one meter of the feet.
    pub footing: f32,
    /// Ground within a few steps, along the ways that are open.
    pub route: f32,
}

pub fn read(app: &mut App) -> Reading {
    let witness = Witness::of(app);
    let footing = app.world_mut().query::<&Explorer>().single(app.world()).unwrap().footing;
    let map = &app.world().resource::<LogicalWorld>().0.map;
    witness.read(map, footing)
}

impl Witness {
    pub fn read(&self, map: &WalkMap, footing: Footing) -> Reading {
        let feet = footing.position;
        let among = self.near(feet, SOON + 1.5);
        let across = (self.eye - feet).cross(Vec3::Y).normalize();
        let mut body = Vec::new();
        for up in [0.15, 0.5, 0.9, 1.3, 1.65] {
            body.extend([-0.2, 0.0, 0.2].map(|side| feet + across * side + Vec3::Y * up));
        }
        let (ground, reached) = ground_ahead(map, footing, SOON);
        let share = |points: &[Vec3], up: f32| {
            let seen = points.iter().filter(|p| self.sees(**p + Vec3::Y * up, &among)).count();
            seen as f32 / points.len().max(1) as f32
        };
        // A fine spiral: a thin rail then counts for the strip that it hides.
        let floors: Vec<_> = map.surfaces().iter().filter(|s| reached.contains(&s.id)).collect();
        let near: Vec<Vec3> = (0..64)
            .filter_map(|i| {
                let i = i as f32 + 0.5;
                let to = feet.xz() + Vec2::from_angle(2.4 * i) * (i / 64.0).sqrt();
                let on = floors.iter().filter(|s| s.boundary.contains(to, 0.0)).map(|s| s.at(to));
                on.min_by(|a, b| a.distance(feet).total_cmp(&b.distance(feet)))
            })
            .filter(|p| p.distance(feet) < 1.3)
            .collect();
        Reading {
            body: share(&body, 0.0),
            footing: share(&near, ABOVE),
            route: share(&ground, ABOVE),
        }
    }
}

/// Ways out of the rooms that a person sees within a few steps, and how much of each opening is
/// in sight. A doorway seen from its back tells nothing, so those near the camera do not count.
pub fn doorways(app: &mut App) -> Vec<(String, f32, BTreeSet<String>)> {
    let witness = Witness::of(app);
    let footing = app.world_mut().query::<&Explorer>().single(app.world()).unwrap().footing;
    let world = &app.world().resource::<LogicalWorld>().0;
    let (_, reached) = ground_ahead(&world.map, footing, SOON);
    let among = witness.near(footing.position, SOON + 6.0);
    let mut out = Vec::new();
    // A level room is read as a whole. Of a stair, only the flights within reach are.
    let height = |floor: &SurfaceId| world.map.surface(*floor).map(|s| (s.is_flat(), s.center().y));
    let mut floors = BTreeMap::new();
    for floor in &reached {
        let Some(room) = world.spaces.of_floor(*floor) else { continue };
        let is_level = room.floors.iter().all(|f| height(f) == height(floor));
        let seen = room.floors.iter().filter(|f| is_level || *f == floor);
        floors.extend(seen.map(|f| (*f, room)));
    }
    for (floor, room) in floors {
        for portal in world.map.exits(floor) {
            let beyond = world.map.surface(portal.other(floor)).unwrap();
            if room.floors.contains(&beyond.id) {
                continue;
            }
            let [a, b] = portal.ends;
            let within = world.map.surface(floor).unwrap().center() - portal.middle();
            let across = (b - a).cross(Vec3::Y);
            let inward = across * across.dot(within).signum();
            if inward.dot(witness.eye - a) <= 0.0 {
                continue;
            }
            let points = [0.2, 0.5, 0.8].map(|t| a.lerp(b, t));
            let points =
                points.into_iter().flat_map(|p| [0.4, 1.0, 1.6].map(|up| p + Vec3::Y * up));
            let hides = points.filter_map(|p| witness.first(p, &among));
            let hides: Vec<_> = hides.map(|(i, _)| witness.solids[i].part).collect();
            let seen = 1.0 - hides.len() as f32 / 9.0;
            let name = |id: PartId| world.structure.part(id).unwrap().name.clone();
            let hides = hides.into_iter().map(name).collect();
            out.push((format!("{} to {}", room.name, beyond.name), seen, hides));
        }
    }
    out
}

/// The part and the point that a ray meets first.
type Hit = Option<(PartId, Vec3)>;

/// A coarse picture: what each ray meets first.
pub struct Picture {
    pub hits: Vec<Hit>,
}

pub fn picture(app: &mut App) -> Picture {
    let witness = Witness::of(app);
    let view = camera_view(app);
    let lens: Lens = app.world().resource::<Framing>().lens();
    let up = (lens.field_of_view.to_radians() * 0.5).tan();
    let [wide, high] = GRID;
    // The boxes that each column of the picture may meet.
    let mut columns: Vec<Vec<usize>> = vec![Vec::new(); wide];
    let back = view.rotation.inverse();
    for (i, solid) in witness.solids.iter().enumerate() {
        let corners = solid.shape.corners().map(|c| back * (c - witness.eye));
        let place = |c: Vec3| c.x / (-c.z).max(0.05) / (up * 16.0 / 9.0) * 0.5 + 0.5;
        let low = corners.iter().map(|c| place(*c)).fold(f32::MAX, f32::min);
        let high = corners.iter().map(|c| place(*c)).fold(f32::MIN, f32::max);
        let at = |x: f32| (x * wide as f32).clamp(0.0, wide as f32) as usize;
        if corners.iter().any(|c| c.z < 0.0) {
            (at(low).saturating_sub(1)..(at(high) + 1).min(wide)).for_each(|x| columns[x].push(i));
        }
    }
    let mut hits = Vec::with_capacity(wide * high);
    for y in 0..high {
        for (x, column) in columns.iter().enumerate() {
            let at = Vec2::new((x as f32 + 0.5) / wide as f32, (y as f32 + 0.5) / high as f32);
            let ray =
                Vec3::new((at.x * 2.0 - 1.0) * up * 16.0 / 9.0, (1.0 - at.y * 2.0) * up, -1.0);
            let to = witness.eye + view.rotation * ray * 220.0;
            let hit = witness.first(to, column);
            hits.push(hit.map(|(i, t)| (witness.solids[i].part, witness.eye.lerp(to, t))));
        }
    }
    Picture { hits }
}

/// What a technique takes from the picture, compared with the whole city.
#[derive(Clone, Copy, Debug)]
pub struct Loss {
    /// Share of the picture where something was taken away.
    pub changed: f32,
    /// Share of the picture changed without showing ground within reach, the room above it, or
    /// what encloses it.
    pub needless: f32,
    /// Parts in the picture that have left it entirely, and how many there were.
    pub vanished: usize,
    pub parts: usize,
}

pub fn compare(whole: &Picture, shown: &Picture, ground: &[Vec3]) -> Loss {
    let count = whole.hits.len() as f32;
    let changed = |(a, b): &(&Hit, &Hit)| match (a, b) {
        (Some((_, a)), Some((_, b))) => a.distance(*b) > 0.05,
        (a, b) => a.is_some() != b.is_some(),
    };
    let pairs: Vec<_> = whole.hits.iter().zip(&shown.hits).filter(changed).collect();
    let useful = |hit: &Hit| {
        hit.is_some_and(|(_, at)| {
            ground
                .iter()
                .any(|p| p.xz().distance(at.xz()) < 1.2 && (-0.5..5.5).contains(&(at.y - p.y)))
        })
    };
    let needless = pairs.iter().filter(|(_, b)| !useful(b)).count();
    let parts = |picture: &Picture| {
        let mut counts: BTreeMap<PartId, usize> = BTreeMap::new();
        picture.hits.iter().flatten().for_each(|(id, _)| *counts.entry(*id).or_default() += 1);
        counts
    };
    let (before, after) = (parts(whole), parts(shown));
    let present: BTreeSet<PartId> =
        before.iter().filter(|(_, n)| **n >= 4).map(|(id, _)| *id).collect();
    Loss {
        changed: pairs.len() as f32 / count,
        needless: needless as f32 / count,
        vanished: present.iter().filter(|id| !after.contains_key(*id)).count(),
        parts: present.len(),
    }
}

/// What hides ground within a few steps, with the count of points, for a failing pose.
pub fn blockers(app: &mut App) -> BTreeMap<String, usize> {
    let witness = Witness::of(app);
    let footing = app.world_mut().query::<&Explorer>().single(app.world()).unwrap().footing;
    let world = &app.world().resource::<LogicalWorld>().0;
    let among = witness.near(footing.position, SOON + 1.5);
    let mut out = BTreeMap::new();
    for point in ground_ahead(&world.map, footing, SOON).0 {
        if let Some((i, _)) = witness.first(point + Vec3::Y * ABOVE, &among) {
            let name = world.structure.part(witness.solids[i].part).unwrap().name.clone();
            *out.entry(name).or_default() += 1;
        }
    }
    out
}

/// Every pose of a scene in one mode.
fn survey(layout: Layout, masking: Masking) -> Vec<(&'static str, Reading, Loss)> {
    let mut app = app_in(layout, masking);
    let mut whole = app_in(layout, Masking::Off);
    let mut out = Vec::new();
    for (name, surface, at, heading) in Scene::of(layout).places() {
        for app in [&mut app, &mut whole] {
            face(app, surface, at.to_array(), heading);
        }
        let footing = app.world_mut().query::<&Explorer>().single(app.world()).unwrap().footing;
        let map = &app.world().resource::<LogicalWorld>().0.map;
        let (ground, _) = ground_ahead(map, footing, 9.0);
        let loss = compare(&picture(&mut whole), &picture(&mut app), &ground);
        out.push((name, read(&mut app), loss));
    }
    out
}

const MODES: [(&str, Masking); 4] = [
    ("off", Masking::Off),
    ("hybrid", Masking::Hybrid),
    ("cuts", Masking::Cuts),
    ("sightlines", Masking::Sightlines),
];

/// Writes the comparison that the documents quote. `STRATE_SURVEY` names the file.
#[test]
#[ignore = "writes a table for the documents"]
fn write_the_comparison() {
    let path = std::env::var("STRATE_SURVEY").expect("STRATE_SURVEY names a file");
    let mut out = String::from(
        "layout,pose,mode,figure,footing,route,changed,needless,vanished parts,visible parts\n",
    );
    let runs: Vec<_> = Layout::ALL.into_iter().flat_map(|l| MODES.map(|m| (l, m))).collect();
    let tables = std::thread::scope(|scope| {
        let runs = runs.iter().map(|(l, (_, m))| scope.spawn(|| survey(*l, *m)));
        let runs: Vec<_> = runs.collect();
        runs.into_iter().map(|run| run.join().unwrap()).collect::<Vec<_>>()
    });
    for ((layout, (mode, _)), table) in runs.iter().zip(tables) {
        for (pose, r, l) in table {
            out += &format!(
                "{layout:?},{pose},{mode},{:.3},{:.3},{:.3},{:.4},{:.4},{},{}\n",
                r.body, r.footing, r.route, l.changed, l.needless, l.vanished, l.parts
            );
        }
    }
    std::fs::write(path, out).unwrap();
}

#[test]
#[ignore = "explains a survey"]
fn name_the_blockers() {
    for layout in Layout::ALL {
        let mut app = app_in(layout, Masking::Sightlines);
        for (name, surface, at, heading) in Scene::of(layout).places() {
            face(&mut app, surface, at.to_array(), heading);
            let reading = read(&mut app);
            if reading.route < 0.88 || reading.footing < 0.95 {
                println!(
                    "{name} {:.2} {:.2} {:?}",
                    reading.footing,
                    reading.route,
                    blockers(&mut app)
                );
            }
        }
    }
}

/// The rule of the core, which studies use, against the rule of the shader, over every pose.
#[test]
fn the_core_and_the_shader_open_the_same_points() {
    let (mut checked, mut opened) = (0, 0);
    for layout in Layout::ALL {
        let mut app = app_in(layout, Masking::Sightlines);
        for (pose, surface, at, heading) in Scene::of(layout).places() {
            face(&mut app, surface, at.to_array(), heading);
            let witness = Witness::of(&mut app);
            let state = app.world().resource::<Apertures>();
            let rows = state.prisms().filter(|(_, p)| p.height > 0.0).collect::<Vec<_>>();
            for (i, solid) in witness.solids.iter().enumerate().filter(|(_, s)| !s.is_floor) {
                for (row, prism) in &rows {
                    let seen = witness.shows(i, *row, 1.0);
                    for (point, shader) in skin(&solid.shape).into_iter().zip(seen) {
                        // On an edge of the volume, single precision may go either way.
                        let is_open = |p: Vec3| prism.is_hidden_by(witness.eye, p, &solid.shape);
                        let nudged = [Vec3::X, Vec3::Y, Vec3::Z].map(|v| v * 2e-3);
                        let core = is_open(point);
                        if nudged
                            .iter()
                            .any(|v| is_open(point + v) != core || is_open(point - v) != core)
                        {
                            continue;
                        }
                        assert_eq!(core, shader, "{pose}, {:?} at {point}", solid.shape);
                        checked += 1;
                        opened += usize::from(core);
                    }
                }
            }
        }
    }
    assert!(checked > 100_000 && opened > 1000, "{opened} of {checked}");
}

fn assert_poses(layout: Layout) {
    let table = survey(layout, Masking::Sightlines);
    let cuts = survey(layout, Masking::Cuts);
    let mut flaws = Vec::new();
    for ((pose, r, l), (_, _, before)) in table.iter().zip(&cuts) {
        // A rail may cross the figure. The feet of near walls and overlapping flights always hide
        // a strip of the ground.
        if r.body < 0.86 || r.footing < 0.8 || r.route < 0.65 {
            flaws.push(format!("{pose}: {r:?}"));
        }
        if l.needless > before.needless * 0.6 + 0.02 {
            flaws.push(format!("{pose}: {l:?}, was {before:?}"));
        }
    }
    assert!(flaws.is_empty(), "{flaws:#?}");
    let sum = |t: &[(_, Reading, Loss)]| t.iter().map(|(_, _, l)| l.vanished).sum::<usize>();
    assert!(sum(&table) * 3 < sum(&cuts), "{} parts lost, was {}", sum(&table), sum(&cuts));
}

#[test]
fn every_view_of_the_reference_layout_reads_well_and_keeps_the_city() {
    assert_poses(Layout::Reference);
}

#[test]
fn every_view_of_the_human_scale_reads_well_and_keeps_the_city() {
    assert_poses(Layout::Scale);
}

/// The witness must be able to say no.
#[test]
fn the_witness_notices_what_the_whole_city_hides() {
    for (pose, reading, loss) in survey(Layout::Scale, Masking::Off) {
        assert_eq!((loss.changed, loss.vanished), (0.0, 0), "{pose}");
        if ["hall", "stairs", "half-landing"].contains(&pose) {
            assert!(reading.body < 0.1 && reading.route < 0.1, "{pose}: {reading:?}");
        }
    }
}

/// A room is understood by its ways out. Its ground can be in sight while something above it
/// hides the doorway in its far wall. Lone columns stay whole, and may stand before one.
#[test]
fn the_ways_out_of_a_room_are_in_sight() {
    let mut flaws = BTreeMap::new();
    let mut count = 0;
    for layout in Layout::ALL {
        let mut app = app_in(layout, Masking::Sightlines);
        let (_, far, away, _) = Scene::of(layout).places().next().unwrap();
        let world = &app.world().resource::<LogicalWorld>().0;
        let inside = |s: &&Surface| world.spaces.of_floor(s.id).is_some();
        let spots = world.map.surfaces().iter().filter(inside).flat_map(|floor| {
            let middle = floor.center().xz();
            let gates = world.map.exits(floor.id).map(|p| p.middle().xz());
            let gates = gates.map(|gate| gate.lerp(middle, 0.3));
            let spots = gates.chain(floor.boundary.grid(1.5)).chain([middle]);
            spots.map(|at| (floor.name.clone(), at.to_array())).collect::<Vec<_>>()
        });
        for (floor, at) in spots.collect::<Vec<_>>() {
            // From far away, everything is open at once.
            face(&mut app, far, [away.x, away.y], Vec2::NEG_Y);
            face(&mut app, &floor, at, Vec2::NEG_Y);
            for (way, share, hides) in doorways(&mut app) {
                count += 1;
                let world = &app.world().resource::<LogicalWorld>().0;
                let part = |name: &String| world.structure.part(PartId::from_name(name)).unwrap();
                if share < 0.4 && hides.iter().any(|name| part(name).role != Role::Column) {
                    flaws
                        .entry(way)
                        .or_insert_with(Vec::new)
                        .push(format!("{share:.2} from {floor} {at:.1?}: {hides:?}"));
                }
            }
        }
    }
    assert!(count > 100, "{count} ways");
    assert!(flaws.is_empty(), "of {count}: {flaws:#?}");
}
