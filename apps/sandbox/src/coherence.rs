//! What remains of the architecture once every decision is made.
//!
//! These checks read the geometry that is left on screen, from every walkway and on the walks
//! where a player found parts in the air, panels taller than their wall, buildings without a
//! foot, and views that depended on the way there.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use bevy::math::Vec3Swizzles;
use bevy::prelude::*;
use district_demo::{District, Layout};
use strate_core::geometry::Bounds;
use strate_core::id::PartId;
use strate_core::structure::Role;
use strate_core::surface::Footing;

use crate::azimuth::ORIGINAL;
use crate::camera::player_view;
use crate::climb::drawn;
use crate::comparison::DYNAMIC;
use crate::focus::{Focus, Site};
use crate::headless::footing;
use crate::partitions::InteriorWalls;
use crate::reasons;
use crate::reveal::{Reveal, RevealSettings, Side, reach};
use crate::scenes;
use crate::steady::{Moves, RATES, Walk, name};
use crate::verdict::{
    Closeup, Masses, Proposal, Scene, Storeys, Treatment, VerdictSettings, Verdicts,
};
use crate::zoom::{Curve, ZoomSettings};

/// Parts closer than this in elevation touch, in meters.
const TOUCHES: f32 = 0.06;
/// A detail may stand this far above everything that still holds it, in meters.
const PROUD: f32 = 0.3;
/// Workers for the checks that visit a whole layout.
const WORKERS: usize = 4;

pub struct Place {
    pub district: District,
    pub masses: Masses,
    pub walls: InteriorWalls,
    /// Whether a close camera has rules of its own.
    pub up_close: bool,
    pub curve: Curve,
    pub side: Side,
}

/// One decision, with what it was taken from.
#[derive(Default)]
pub struct Look {
    pub focus: Focus,
    pub verdicts: Verdicts,
    pub storeys: Storeys,
    /// Side it was taken from.
    side: Side,
    log: Vec<Proposal>,
}

impl Place {
    pub fn of(layout: Layout) -> Self {
        let district = District::of(layout);
        let masses = Masses::of(&district.structure, &district.program.envelopes);
        let masses = masses.with_partitions(&district.map, &district.spaces);
        let lens = scenes::Scene::of(layout).framings[0].lens();
        let curve = Curve::around(lens, &ZoomSettings::default());
        let side = Side { azimuth: ORIGINAL, zoom: 0.0 };
        Self { district, masses, walls: InteriorWalls::default(), up_close: true, curve, side }
    }

    /// The same place under another policy for the walls between rooms.
    pub fn with_walls(self, walls: InteriorWalls) -> Self {
        Self { walls, ..self }
    }

    pub fn at(&self, surface: &str, [x, z]: [f32; 2]) -> Footing {
        let floor = self.district.map.surface_named(surface).unwrap();
        Footing { surface: floor.id, position: floor.at(Vec2::new(x, z)) }
    }

    pub fn spots(&self, spacing: f32) -> Vec<Footing> {
        let floors = self.district.map.surfaces().iter();
        let on = |floor: &strate_core::surface::Surface| {
            let grid = floor.boundary.grid(spacing);
            let grid = if grid.is_empty() { vec![floor.boundary.center()] } else { grid };
            let place = |p| Footing { surface: floor.id, position: floor.at(p) };
            grid.into_iter().map(place).collect::<Vec<_>>()
        };
        floors.flat_map(on).collect()
    }

    pub fn eye(&self, feet: Vec3) -> Vec3 {
        self.from(feet, self.side)
    }

    /// The camera of the chosen framing on one side.
    fn from(&self, feet: Vec3, side: Side) -> Vec3 {
        player_view(feet, self.curve.at(0.0), side.azimuth).translation
    }

    /// Runs a decision and reads the result. The log is only kept when asked for.
    pub fn judge<T>(
        &self,
        footing: Footing,
        previous: &Look,
        read: impl FnOnce(&Scene, Look) -> T,
    ) -> T {
        let District { map, spaces, structure, .. } = &self.district;
        let masses = &self.masses;
        let storeys = masses.storeys(footing.position, &previous.verdicts);
        let away = |floor| masses.is_away(map, floor, &storeys);
        let closed = |floor| masses.is_closed(map, floor, &storeys);
        let level = |floor| masses.is_level(map, floor, &storeys);
        let site = Site { map, spaces, structure, away: &away, closed: &closed, level: &level };
        let reach = reach(&RevealSettings::default(), &self.curve, self.side.zoom);
        let judging = self.curve.judging(self.side.zoom);
        let focus = Focus::around(site, footing, reach, &previous.focus);
        let scene = Scene {
            map,
            spaces,
            masses,
            focus: &focus,
            footing,
            eye: player_view(footing.position, judging, self.side.azimuth).translation,
            neutral: self.eye(footing.position),
            offset: self.eye(Vec3::ZERO),
            former: self.from(Vec3::ZERO, previous.side),
            tilt: judging.lens.pitch - self.curve.at(previous.side.zoom).lens.pitch,
            close: Closeup::of(&self.curve, self.side.zoom, |look| {
                player_view(Vec3::ZERO, look, self.side.azimuth).translation
            }),
            settings: VerdictSettings { walls: self.walls, up_close: self.up_close, ..default() },
            storeys: &storeys,
        };
        let (verdicts, log) = scene.explain(&previous.verdicts);
        let look =
            Look { focus: focus.clone(), verdicts, storeys: storeys.clone(), side: self.side, log };
        read(&scene, look)
    }

    pub fn look(&self, footing: Footing, previous: &Look) -> Look {
        self.judge(footing, previous, |_, look| look)
    }

    /// A step on foot, through the portals between floors that meet.
    pub fn step(&self, from: Footing, by: Vec2) -> Option<Footing> {
        let map = &self.district.map;
        let floor = map.surface(from.surface)?;
        let p = from.position.xz() + by;
        if floor.boundary.contains(p, 0.0) {
            return Some(Footing { surface: floor.id, position: floor.at(p) });
        }
        let next = map.exits(floor.id).filter_map(|portal| map.surface(portal.other(floor.id)));
        let meets = |next: &&strate_core::surface::Surface| {
            next.boundary.contains(p, 0.01) && (next.at(p).y - from.position.y).abs() < 0.4
        };
        let next = next.into_iter().find(meets)?;
        Some(Footing { surface: next.id, position: next.at(p) })
    }

    /// The view at the end of a walk that starts with nothing on screen.
    pub fn walk(&self, surface: &str, points: &[[f32; 2]]) -> (Footing, Look) {
        let mut at = self.at(surface, points[0]);
        let mut look = self.look(at, &Look::default());
        for &to in points {
            let to = Vec2::from(to);
            while at.position.xz().distance(to) > 1e-3 {
                let by = (to - at.position.xz()).clamp_length_max(0.1);
                at = self.step(at, by).unwrap_or_else(|| panic!("no way on at {at:?}"));
                look = self.look(at, &look);
            }
        }
        (at, look)
    }

    /// Parts that do not end where they do in another view.
    fn differences(&self, a: &Look, b: &Look) -> Vec<String> {
        let ends = |look: &Look, part: &PartId| look.verdicts.get(part).map(|v| v.treatment);
        let parts = self.masses.assembly.parts().iter();
        let other = parts.filter(|part| ends(a, part) != ends(b, part));
        other.map(|part| self.masses.structure.part(*part).unwrap().name.clone()).collect()
    }

    /// Top of what is left of a part around a place, `None` when nothing is. A long wall beside
    /// a stair ends at several heights.
    pub fn top(&self, scene: &Scene, look: &Look, i: usize, at: Vec2) -> Option<f32> {
        let own = self.bounds(i);
        let Some(cut) = look.verdicts.get(&self.masses.assembly.parts()[i]) else {
            return Some(own.max.y);
        };
        let level = scene.kept(*cut, at);
        (level > own.min.y + 0.02).then_some(level.min(own.max.y))
    }

    pub fn bounds(&self, i: usize) -> Bounds {
        let part = self.masses.assembly.parts()[i];
        self.masses.structure.part(part).unwrap().shape.bounds()
    }

    /// Parts in view that nothing in view links to the ground, details that lost everything of
    /// their owner, and details above all that holds them although they were fixed higher.
    pub fn incoherent(&self, scene: &Scene, look: &Look) -> Vec<String> {
        let assembly = &self.masses.assembly;
        let structure = &self.masses.structure;
        let count = assembly.parts().len();
        let part = |i: usize| structure.part(assembly.parts()[i]).unwrap();
        let middle = |i: usize| self.bounds(i).min.midpoint(self.bounds(i).max).xz();
        let tops: Vec<_> = (0..count).map(|i| self.top(scene, look, i, middle(i))).collect();
        let bases: Vec<f32> = (0..count).map(|i| self.bounds(i).min.y).collect();
        let reaches = |a: usize, b: usize| tops[a].is_some_and(|top| top >= bases[b] - TOUCHES);
        let mut held: Vec<bool> = (0..count).map(|i| part(i).role == Role::Foundation).collect();
        let mut next: Vec<usize> = (0..count).filter(|i| held[*i]).collect();
        while let Some(i) = next.pop() {
            for j in assembly.carried(i).chain(assembly.supports(i)) {
                if !held[j] && reaches(i, j) && reaches(j, i) {
                    held[j] = true;
                    next.push(j);
                }
            }
        }
        let mut out = Vec::new();
        for (i, top) in tops.iter().enumerate() {
            let Some(top) = *top else { continue };
            if !held[i] {
                out.push(format!("{} hangs in the air", part(i).name));
            }
            // A bracket is what remains of a wall below the box it carried.
            let host = assembly.host(i);
            // A rail ends with its floor. `railings_stay_with_their_floor` covers it.
            let rail = part(i).name.starts_with("edging/");
            if rail || host == i || part(host).surface.is_some() || part(i).role == Role::Bracket {
                continue;
            }
            let own = assembly.supports(i).filter(|&j| part(j).group == part(i).group);
            let own: Vec<usize> = own.collect();
            if !own.is_empty() && own.iter().all(|&j| tops[j].is_none()) {
                out.push(format!("{} outlasts its owner", part(i).name));
            }
            let contacts = || assembly.supports(i);
            let left = contacts().filter_map(|j| self.top(scene, look, j, middle(i)));
            let left = left.fold(f32::MIN, f32::max);
            let once = contacts().map(|j| self.bounds(j).max.y).fold(f32::MIN, f32::max);
            if top.min(once) > left + PROUD {
                out.push(format!("{} ends at {top}, what holds it at {left}", part(i).name));
            }
        }
        out
    }
}

/// Visits places on a few threads and gathers what is wrong there.
pub fn gather<T: Sync, U: Send>(places: &[T], visit: impl Fn(&T) -> Vec<U> + Sync) -> Vec<U> {
    let next = AtomicUsize::new(0);
    let found = Mutex::new(Vec::new());
    std::thread::scope(|scope| {
        for _ in 0..WORKERS {
            scope.spawn(|| {
                while let Some(place) = places.get(next.fetch_add(1, Ordering::Relaxed)) {
                    let own = visit(place);
                    found.lock().unwrap().extend(own);
                }
            });
        }
    });
    found.into_inner().unwrap()
}

/// Holds for every walkway of both layouts: cornices, beams, panels, railings and shutters.
#[test]
fn nothing_is_left_in_the_air_or_above_its_wall() {
    for layout in Layout::ALL {
        let place = Place::of(layout);
        let problems = gather(&place.spots(4.0), |spot| {
            place.judge(*spot, &Look::default(), |scene, look| {
                let found = place.incoherent(scene, &look);
                found.into_iter().map(|what| format!("{spot:?}: {what}")).collect()
            })
        });
        let first = &problems[..problems.len().min(8)];
        assert!(problems.is_empty(), "{layout:?}: {}, first {first:#?}", problems.len());
    }
}

/// The check above has to see the defects it was written for.
#[test]
fn a_cornice_without_its_building_and_a_panel_above_its_bench_are_found() {
    let place = Place::of(Layout::Scale);
    let at = place.at("works/floor", [-27.0, 1.0]);
    let found = place.judge(at, &Look::default(), |scene, mut look| {
        assert_eq!(place.incoherent(scene, &look), Vec::<String>::new());
        look.verdicts.remove(&PartId::from_name("south-row/west/cornice"));
        look.verdicts.remove(&PartId::from_name("works/door/leaf"));
        place.incoherent(scene, &look)
    });
    assert_eq!(found.len(), 2, "{found:?}");
    assert!(found.iter().any(|f| f.starts_with("south-row/west/cornice outlasts")), "{found:?}");
    assert!(found.iter().any(|f| f.starts_with("works/door/leaf ends")), "{found:?}");
}

/// Routes to one place, each from another side, and none at all.
#[test]
fn a_place_looks_the_same_whichever_way_one_came() {
    let place = Place::of(Layout::Scale);
    type Way = (&'static str, &'static [[f32; 2]]);
    let ways: [(&str, [f32; 2], &[Way]); 4] = [
        (
            "low/street",
            [-11.0, 3.0],
            &[
                ("low/passage", &[[-16.5, -5.0], [-16.5, 2.0], [-11.0, 3.0]]),
                ("low/under", &[[-20.0, 3.0], [-11.0, 3.0]]),
                ("low/street", &[[4.0, 3.0], [-11.0, 3.0]]),
                ("low/street", &[[-11.0, 0.5], [-11.0, 3.0]]),
            ],
        ),
        (
            "low/under",
            [-16.5, 2.0],
            &[
                ("low/passage", &[[-16.5, -5.0], [-16.5, 2.0]]),
                ("low/street", &[[-8.0, 3.0], [-16.5, 2.0]]),
                ("works/floor", &[[-26.0, 3.0], [-16.5, 2.0]]),
            ],
        ),
        (
            "low/passage",
            [-16.5, -7.0],
            &[
                ("low/street", &[[-8.0, 3.0], [-16.5, 2.0], [-16.5, -7.0]]),
                ("works/floor", &[[-26.0, 3.0], [-16.5, 2.0], [-16.5, -7.0]]),
            ],
        ),
        (
            "works/floor",
            [-27.0, 1.0],
            &[
                ("low/under", &[[-18.0, 3.0], [-22.7, 3.0], [-27.0, 1.0]]),
                ("works/floor", &[[-32.0, 2.0], [-27.0, 1.0]]),
                ("works/floor", &[[-26.0, -6.0], [-27.0, 1.0]]),
            ],
        ),
    ];
    for (surface, at, ways) in ways {
        let there = place.at(surface, at);
        let placed = place.look(there, &Look::default());
        for (from, points) in ways {
            let (reached, look) = place.walk(from, points);
            assert_eq!(reached.surface, there.surface);
            let differences = place.differences(&placed, &look);
            assert!(differences.is_empty(), "{surface} {at:?} from {from}: {differences:?}");
        }
    }
}

/// Arrives from eight sides at places all over the layout. A part may only end elsewhere than
/// for a figure placed there if it does so for one placed within a step or two.
#[test]
fn the_way_there_only_matters_near_a_limit() {
    const AROUND: f32 = 1.6;
    /// Walks that may still end otherwise. Most of them are on a stair, where walls wait longer.
    const LATE: f32 = 0.04;
    let place = Place::of(Layout::Scale);
    let side = |k: usize| Vec2::from_angle(k as f32 * std::f32::consts::FRAC_PI_4);
    let walks = gather(&place.spots(7.0), |spot| {
        let placed = place.look(*spot, &Look::default());
        let mut near = Vec::new();
        for k in 0..8 {
            let mut at = Some(*spot);
            for _ in 0..2 {
                at = at.and_then(|at| place.step(at, side(k) * 0.5 * AROUND));
                near.extend(at.map(|at| place.look(at, &Look::default())));
            }
        }
        let mut out = Vec::new();
        for k in 0..8 {
            let mut way = vec![*spot];
            while let Some(next) = place.step(*way.last().unwrap(), side(k) * 0.25)
                && way.len() < 26
            {
                way.push(next);
            }
            if way.len() < 4 {
                continue;
            }
            let start = Look::default();
            let look = way.iter().rev().fold(start, |look, at| place.look(*at, &look));
            let treatment = |look: &Look, part| look.verdicts.get(part).map(|v| v.treatment);
            let same = place.masses.assembly.parts().iter().all(|part| {
                let own = treatment(&look, part);
                own == treatment(&placed, part) || near.iter().any(|n| treatment(n, part) == own)
            });
            out.push(same);
        }
        out
    });
    let late = walks.iter().filter(|same| !**same).count();
    assert!(walks.len() > 400);
    assert!(late as f32 <= LATE * walks.len() as f32, "{late} of {}", walks.len());
}

const SEEN: f32 = 0.05;

/// Top of what is drawn of each named part, none of it below its own foot.
fn tops_of(app: &mut App, parts: &BTreeMap<PartId, &str>) -> BTreeMap<String, f32> {
    let mut out = BTreeMap::new();
    for piece in drawn(app).iter().filter(|piece| piece.height > SEEN) {
        if let Some(name) = parts.get(&piece.part) {
            let top = out.entry(name.to_string()).or_insert(f32::MIN);
            *top = f32::max(*top, piece.foot + piece.height);
        }
    }
    out
}

fn named<'a>(names: &[&'a str]) -> BTreeMap<PartId, &'a str> {
    names.iter().map(|name| (PartId::from_name(name), *name)).collect()
}

const FROM_THE_WORKS: [[f32; 2]; 6] =
    [[-22.7, 3.0], [-19.6, 1.6], [-16.8, 1.2], [-16.8, -6.0], [-16.8, 1.6], [-10.0, 3.4]];

/// From the works to the street, under the viaduct and back. On every frame, the houses along
/// the street keep their foot, the booth behind the figure keeps its corner, and a cornice never
/// outlasts the wall that carries it.
#[test]
fn a_walk_under_the_viaduct_keeps_feet_and_corners() {
    let feet = ["south-row/west/street/west/pier/0", "south-row/west/street/back/pier/0"];
    let corner = ["viaduct/booth/wall/3", "viaduct/booth/wall/4"];
    let all = [&feet[..], &corner[..], &["south-row/west/cornice", "south-row/west/mass"]].concat();
    let parts = named(&all);
    // The booth stands between two rooms: its walls end with the storey, or at their own height.
    let runs = RATES.map(|rate| [(rate, DYNAMIC, 2.3), (rate, InteriorWalls::default(), 1.75)]);
    for (rate, walls, height) in runs.into_iter().flatten() {
        let mut walk = Walk::under(walls, rate, "works/floor", [-25.6, 3.0]);
        let check = |app: &mut App| {
            let tops = tops_of(app, &parts);
            let at = footing(app).position;
            for foot in feet {
                let top = tops.get(foot).copied().unwrap_or(f32::MIN);
                assert!(top > 0.75, "{rate} Hz at {at}: {foot} ends at {top}");
            }
            for wall in corner {
                // It is lower from inside the works, and rises on the way out.
                let top = tops.get(wall).copied().unwrap_or(f32::MIN);
                let stands = at.x < -20.0 || top > height;
                assert!(stands, "{walls}, {rate} Hz at {at}: {wall} ends at {top}");
            }
            if let Some(cornice) = tops.get("south-row/west/cornice") {
                let wall = tops.get("south-row/west/mass").copied().unwrap_or(f32::MIN);
                assert!(wall > *cornice - 1.0, "{rate} Hz at {at}: {cornice} above {wall}");
            }
        };
        walk.along(&FROM_THE_WORKS, check);
        walk.wait(0.5, check);
    }
}

/// The panes of a shop front end with its wall, and the leaf of a gate with its bench.
#[test]
fn panels_end_with_the_wall_they_are_set_in() {
    let mut walk = Walk::starting(60.0, "low/street", [-11.0, 3.0]);
    let world = &walk.app.world().resource::<crate::LogicalWorld>().0;
    let front = world.structure.parts().filter(|p| p.name.starts_with("south-row/west/street"));
    let front: BTreeSet<PartId> = front.map(|p| p.id).collect();
    let tops: Vec<(String, f32)> = drawn(&mut walk.app)
        .into_iter()
        .filter(|piece| front.contains(&piece.part) && piece.height > SEEN)
        .map(|piece| (name(&walk.app, piece.part), piece.foot + piece.height))
        .collect();
    assert!(tops.iter().any(|(name, _)| name.ends_with("pane")), "{tops:?}");
    assert!(tops.iter().all(|(_, top)| *top < 1.85), "{tops:?}");

    let parts = named(&["works/door/leaf", "works/bench/east/1"]);
    let mut walk = Walk::starting(60.0, "works/floor", [-27.0, 1.0]);
    let tops = tops_of(&mut walk.app, &parts);
    let leaf = tops.get("works/door/leaf").copied().unwrap_or(f32::MIN);
    assert!(leaf <= tops["works/bench/east/1"] + 0.05, "{tops:?}");
}

/// Every crossing between the street and the viaduct shows the same two views, and moves each
/// part once at most.
#[test]
fn the_street_and_the_viaduct_can_be_crossed_again_and_again() {
    for rate in RATES {
        let mut walk = Walk::starting(rate, "low/street", [-9.0, 3.0]);
        let mut views: [Option<Verdicts>; 2] = [None, None];
        for crossing in 0..6 {
            let inside = crossing % 2 == 0;
            let mut moves = Moves::default();
            let to = if inside { [-18.0, 3.0] } else { [-9.0, 3.0] };
            walk.along(&[to], |app| moves.watch(app));
            walk.wait(0.5, |app| moves.watch(app));
            let most = moves.most().map(|(part, n)| (name(&walk.app, part), n));
            assert!(most.as_ref().is_none_or(|m| m.1 <= 2), "{rate} Hz, {crossing}: {most:?}");
            let now = walk.app.world().resource::<Reveal>().verdicts().clone();
            let view = views[usize::from(inside)].get_or_insert_with(|| now.clone());
            let ends = |v: &Verdicts| -> Vec<(PartId, Treatment)> {
                v.iter().map(|(part, verdict)| (*part, verdict.treatment)).collect()
            };
            assert!(ends(view) == ends(&now), "{rate} Hz, crossing {crossing}");
        }
    }
}

/// The table of a defect report names what decided, and agrees with the view.
#[test]
fn a_report_explains_every_part_that_gives_way() {
    let place = Place::of(Layout::Scale);
    let at = place.at("low/street", [-11.0, 3.0]);
    let look = place.look(at, &Look::default());
    assert!(look.storeys.is_empty(), "the figure is outside");
    let structure = &place.masses.structure;
    let table = reasons::table(&place.masses, &look.verdicts, &look.log);
    let row = |name: &str| table.lines().find(|l| l.split(',').next() == Some(name));
    for part in look.verdicts.keys() {
        let name = &structure.part(*part).unwrap().name;
        assert!(row(name).is_some(), "{name}");
    }
    let columns = table.lines().next().unwrap().split(',').count();
    assert!(table.lines().all(|line| line.split(',').count() == columns));
    let pier = row("south-row/west/street/west/pier/0").unwrap();
    assert!(pier.contains("wing in front: cut at 1.80,cut at 1.80,Boundary"), "{pier}");
}
