//! Carries out the verdicts: gives each mass that gives way a slot in a table shared with the
//! shader, and moves every slot smoothly toward what was decided.
//!
//! All sections of a mass, details included, read the same slot, so a building leaves and
//! returns as one. The state belongs to logical identities: rebuilding entities or cutting to
//! another place never leaves a stale section behind.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::time::Instant;

use bevy::math::Vec3Swizzles;
use bevy::prelude::*;
use strate_core::id::{PartId, SpaceId, SurfaceId};

use crate::LogicalWorld;
use crate::camera::{Framing, Lens, ViewMode};
use crate::dissolve::Paint;
use crate::explorer::Explorer;
use crate::focus::{Focus, Reach, Site};
use crate::joints::UNDER_FLOOR;
use crate::measure::Costs;
use crate::occlusion::{Masking, OcclusionSettings};
use crate::projection::{Projection, Section};
use crate::region::{self, Ease, Region, Timing};
use crate::schedule::Phase;
use crate::verdict::{
    Masses, Reason, Scene, Storeys, Treatment, Verdict, VerdictSettings, Verdicts, floor_behind,
};

/// Rows of the table, shared with the shader. The first one means "whole".
pub const SLOTS: usize = 512;
/// The camera or the figure moves this far before masses are judged again, in meters.
const STRIDE: f32 = 0.2;

/// What a person can adjust while playing, besides the verdicts themselves.
#[derive(Resource, Clone, Copy, Debug, PartialEq)]
pub struct RevealSettings {
    /// Radius of the open ground that masses may not hide, in meters. Meant for the distance of
    /// the P1 camera. A camera further away shows more ground, and needs more of it clear.
    pub reach: f32,
    /// Distance to a doorway at which the next room starts to show, in meters.
    pub approach: f32,
    pub timing: Timing,
}

impl Default for RevealSettings {
    fn default() -> Self {
        Self {
            reach: 8.0,
            approach: 3.5,
            timing: Timing { fade_out: 0.25, fade_in: 0.25, return_delay: 0.1 },
        }
    }
}

/// Row of the table that a section reads. Zero when nothing applies to it.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Slot(pub u16);

/// Time a wall stays low once nothing asks for it, in seconds. Turning around on a landing takes
/// less than that. The wall right behind the figure does not wait.
const PATIENCE: f32 = 1.2;

/// What a row stands for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Key {
    /// A mass, and the floor its cut follows. A long wall beside a stair uses several rows.
    Mass(PartId, Option<SurfaceId>),
    /// Masses of one building that started to leave at the same moment. They do the same thing
    /// at the same time, so one row is enough for a whole storey.
    Cohort(u32),
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Row {
    slot: u16,
    verdict: Verdict,
    /// Still asked for by the last decision.
    wanted: bool,
    /// Stands right behind the figure, and rises as soon as it may.
    behind: bool,
    /// Progress toward leaving the view.
    hide: Ease,
    /// Progress of the cut from the top of the mass down to its plane.
    sink: Ease,
    /// Slope along X and Z, then elevation at the origin.
    plane: Vec3,
    /// Height of the mass above that plane.
    span: f32,
    /// Middle of the mass in plan.
    pivot: Vec2,
    /// What the former plane adds to this one while the cut slides between them: slope, then
    /// elevation at the pivot.
    offset: Vec3,
    /// Time since the plane changed, in seconds.
    sliding: f32,
}

impl Row {
    /// The cut starts level at the top of the mass and only leans on its way down, so that a
    /// flat roof is never sliced askew.
    fn moving_plane(&self) -> Vec3 {
        let progress = self.sink.weight();
        let slope = (self.plane.xy() + self.offset.xy()) * progress;
        let level = self.level() + self.offset.z * progress + self.span * (1.0 - progress);
        slope.extend(level - slope.dot(self.pivot))
    }

    /// Time before it rises.
    fn delay(&self, timing: &Timing) -> f32 {
        if self.behind { timing.return_delay } else { timing.return_delay.max(PATIENCE) }
    }

    /// Elevation of the plane at the pivot.
    fn level(&self) -> f32 {
        self.plane.xy().dot(self.pivot) + self.plane.z
    }

    /// Aims at another plane without moving what is drawn.
    fn aim(&mut self, plane: Vec3, pivot: Vec2) {
        if plane == self.plane && pivot == self.pivot {
            return;
        }
        let former = self.plane.xy().extend(self.level()) + self.offset;
        (self.plane, self.pivot) = (plane, pivot);
        if !self.sink.is_closed() {
            let rises = self.offset.z < 0.0;
            self.offset = former - plane.xy().extend(self.level());
            // A wall that keeps waiting to rise does not start to wait again.
            if !(rises && self.offset.z < 0.0) {
                self.sliding = 0.0;
            }
        }
    }

    /// Brings the cut closer to its plane. A wall drops at once and takes its time to rise.
    fn slide(&mut self, timing: &Timing, seconds: f32) {
        let (delay, length) = match self.offset.z < 0.0 {
            true => (self.delay(timing), timing.fade_in),
            false => (0.0, timing.fade_out),
        };
        let before = (self.sliding - delay).max(0.0);
        self.sliding += seconds;
        let step = (self.sliding - delay).max(0.0) - before;
        let left = length - before;
        self.offset *= if step >= left { 0.0 } else { 1.0 - step / left };
    }
}

/// What a row tells the shader.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shown {
    pub slot: u16,
    pub reason: Reason,
    /// Share of the mass already gone, whatever the elevation.
    pub removal: f32,
    /// Nothing is drawn above this plane: slope along X and Z, then elevation at the origin.
    pub plane: Vec3,
}

#[derive(Resource, Default)]
pub struct Reveal {
    focus: Focus,
    storeys: Storeys,
    verdicts: Verdicts,
    rows: BTreeMap<Key, Row>,
    /// Number of the cohort each mass left with.
    cohorts: BTreeMap<PartId, u32>,
    /// Cohorts created so far.
    formed: u32,
    free: Vec<u16>,
    /// Cut plane of each mass for each plane asked for. Finding it reads the neighborhood, and
    /// the answer only changes with the structure.
    planes: HashMap<(PartId, [u32; 3]), Vec3>,
    judged_from: Option<(Vec3, Vec3)>,
    /// Masses left whole because the table was full.
    pub overflow: usize,
}

impl Reveal {
    pub fn focus(&self) -> &Focus {
        &self.focus
    }

    /// Storeys in use of the buildings around the feet.
    pub fn storeys(&self) -> &Storeys {
        &self.storeys
    }

    pub fn verdicts(&self) -> &Verdicts {
        &self.verdicts
    }

    /// Space under the feet, if any.
    pub fn occupied(&self) -> Option<SpaceId> {
        self.focus.patches.first().and_then(|p| p.space)
    }

    pub fn shown(&self) -> impl Iterator<Item = Shown> + '_ {
        self.rows.values().map(|row| Shown {
            slot: row.slot,
            reason: row.verdict.reason,
            removal: row.hide.weight(),
            plane: if row.sink.is_closed() { Vec3::Z * f32::MAX } else { row.moving_plane() },
        })
    }

    fn clear(&mut self) {
        *self = Self::default();
    }

    /// The row for a mass, created from the state of its other rows so that changing floors
    /// or treatments never starts a transition over.
    fn row(&mut self, key: Key, verdict: Verdict) -> Option<&mut Row> {
        if !self.rows.contains_key(&key) {
            let sibling = match key {
                Key::Mass(mass, _) => self.any_row(mass),
                Key::Cohort(_) => None,
            };
            let (hide, sink) = sibling.map(|r| (r.hide, r.sink)).unwrap_or_default();
            let (plane, pivot) = sibling.map(|r| (r.plane, r.pivot)).unwrap_or_default();
            let (offset, sliding) = sibling.map(|r| (r.offset, r.sliding)).unwrap_or_default();
            let next = self.rows.len() as u16 + 1;
            let slot = self.free.pop().or((usize::from(next) < SLOTS).then_some(next))?;
            let row = Row {
                slot,
                verdict,
                wanted: true,
                behind: false,
                hide,
                sink,
                plane,
                span: 0.0,
                pivot,
                offset,
                sliding,
            };
            self.rows.insert(key, row);
        }
        self.rows.get_mut(&key)
    }

    /// A row that this mass already uses, whatever for.
    fn any_row(&self, mass: PartId) -> Option<&Row> {
        let own = self.rows.range(Key::Mass(mass, None)..).next();
        let own = own.filter(|(key, _)| matches!(key, Key::Mass(id, _) if *id == mass));
        let shared = || self.rows.get(&Key::Cohort(*self.cohorts.get(&mass)?));
        own.map(|(_, row)| row).or_else(shared)
    }

    /// Whether a detail can read the row of its mass without a jump on screen.
    fn may_join(&self, detail: PartId, host: PartId) -> bool {
        if detail == host {
            return true;
        }
        let gone = |r: &Row| r.hide.is_open();
        match (self.any_row(detail), self.any_row(host)) {
            (None, _) => true,
            (Some(own), Some(host)) => gone(own) && gone(host),
            (Some(_), None) => false,
        }
    }

    /// Lets a detail go on alone from where its mass stands.
    fn inherit(&mut self, detail: PartId, host: PartId) {
        if self.any_row(detail).is_some() {
            return;
        }
        if let Some(row) = self.any_row(host).copied()
            && let Some(own) = self.row(Key::Mass(detail, None), row.verdict)
        {
            *own = Row { slot: own.slot, wanted: false, ..row };
        }
    }

    fn form(&mut self) -> Key {
        self.formed += 1;
        Key::Cohort(self.formed)
    }

    /// Where a mass that leaves with its building belongs: the cohort it left with, its own
    /// row if a cut gave it one, or the cohort being formed by this decision.
    fn departure(&mut self, mass: PartId, forming: &mut Option<u32>) -> Key {
        if let Some(cohort) = self.cohorts.get(&mass) {
            return Key::Cohort(*cohort);
        }
        if self.any_row(mass).is_some() {
            return Key::Mass(mass, None);
        }
        let cohort = *forming.get_or_insert_with(|| {
            self.formed += 1;
            self.formed
        });
        self.cohorts.insert(mass, cohort);
        Key::Cohort(cohort)
    }

    /// Masses that come back before the rest of their cohort continue in one of their own.
    /// Returns them with their new row, or none when the table is full.
    fn split(&mut self, leaves: impl Fn(PartId) -> bool) -> Vec<(PartId, Option<u16>)> {
        let mut returning: BTreeMap<u32, Vec<PartId>> = BTreeMap::new();
        let mut staying: BTreeSet<u32> = BTreeSet::new();
        for (&mass, &cohort) in &self.cohorts {
            if leaves(mass) {
                staying.insert(cohort);
            } else {
                returning.entry(cohort).or_default().push(mass);
            }
        }
        let mut moved = Vec::new();
        for (cohort, members) in returning {
            let Some(row) = self.rows.get(&Key::Cohort(cohort)).copied() else {
                continue;
            };
            if !staying.contains(&cohort) {
                continue;
            }
            let key = self.form();
            let slot = self.row(key, row.verdict).map(|new| {
                *new = Row { slot: new.slot, wanted: false, ..row };
                new.slot
            });
            for mass in members {
                if slot.is_some() {
                    self.cohorts.insert(mass, self.formed);
                } else {
                    self.cohorts.remove(&mass);
                }
                moved.push((mass, slot));
            }
        }
        moved
    }

    fn advance(&mut self, timing: &Timing, seconds: f32, cut: bool) {
        let settle = |ease: &mut Ease, on: bool, timing: &Timing| {
            if cut {
                *ease = if on { Ease::OPEN } else { Ease::default() };
            } else {
                ease.advance(on, timing, seconds);
            }
        };
        for row in self.rows.values_mut() {
            let hidden = row.verdict.treatment == Treatment::Hidden;
            // Nobody sees where the top of a hidden mass stands. It comes back already cut, and
            // it leaves as it is.
            if cut || row.hide.is_open() || row.sink.is_closed() {
                row.offset = Vec3::ZERO;
            }
            row.slide(timing, seconds);
            if row.hide.is_open() {
                row.sink = if row.wanted && !hidden { Ease::OPEN } else { Ease::default() };
            }
            settle(&mut row.hide, row.wanted && hidden, timing);
            if !(row.wanted && hidden) {
                let patient = Timing { return_delay: row.delay(timing), ..*timing };
                settle(&mut row.sink, row.wanted, &patient);
            }
        }
    }

    /// Forgets rows that no longer change anything. Tells whether there were any.
    fn release(&mut self) -> bool {
        let idle = |r: &Row| !r.wanted && r.hide.is_closed() && r.sink.is_closed();
        let done: Vec<Key> = self.rows.iter().filter(|(_, r)| idle(r)).map(|(k, _)| *k).collect();
        for key in &done {
            if let Some(row) = self.rows.remove(key) {
                self.free.push(row.slot);
            }
        }
        if !done.is_empty() {
            let rows = &self.rows;
            self.cohorts.retain(|_, cohort| rows.contains_key(&Key::Cohort(*cohort)));
        }
        !done.is_empty()
    }
}

pub fn plugin(app: &mut App) {
    app.init_resource::<Reveal>()
        .init_resource::<RevealSettings>()
        .init_resource::<VerdictSettings>()
        .add_systems(
            Update,
            (index.run_if(resource_changed::<LogicalWorld>), update)
                .chain()
                .after(Phase::Camera)
                .after(Phase::Project)
                // A jump seen by one and not yet by the other would fade masses that should
                // already be gone.
                .after(region::update)
                .before(Phase::Occlude),
        );
}

/// Outlines the spaces being shown with lines that ignore depth.
pub fn overlay_plugin(app: &mut App) {
    app.add_systems(Update, draw.after(update));
}

fn index(
    mut commands: Commands,
    world: Res<LogicalWorld>,
    masses: Option<Res<Masses>>,
    mut costs: ResMut<Costs>,
) {
    let start = Instant::now();
    let structure = &world.0.structure;
    if !masses.is_some_and(|m| m.describes(structure)) {
        commands.insert_resource(Masses::of(structure, &world.0.program.envelopes));
    }
    costs.index = start.elapsed();
}

fn update(
    time: Res<Time>,
    world: Res<LogicalWorld>,
    (mode, masking, region): (Res<ViewMode>, Res<OcclusionSettings>, Res<Region>),
    (settings, rules, framing): (Res<RevealSettings>, Res<VerdictSettings>, Res<Framing>),
    masses: Res<Masses>,
    projection: Res<Projection>,
    explorer: Single<&Explorer>,
    camera: Single<&Transform, With<Camera3d>>,
    mut reveal: ResMut<Reveal>,
    mut costs: ResMut<Costs>,
    mut sections: Query<(&Section, &mut Slot)>,
) {
    let start = Instant::now();
    if world.is_changed() {
        reveal.planes.clear();
    }
    if *mode != ViewMode::Player || masking.masking() != Masking::Hybrid {
        if !reveal.rows.is_empty() || reveal.judged_from.is_some() {
            reveal.clear();
            for (_, mut slot) in &mut sections {
                slot.set_if_neq(Slot::default());
            }
        }
        return;
    }
    let cut = region.is_cut() || reveal.judged_from.is_none();
    let (eye, feet) = (camera.translation, explorer.footing.position);
    let moved =
        reveal.judged_from.is_none_or(|(e, f)| e.distance(eye).max(f.distance(feet)) > STRIDE);
    let changed =
        world.is_changed() || settings.is_changed() || rules.is_changed() || framing.is_changed();
    if cut || moved || changed {
        reveal.judged_from = Some((eye, feet));
        let reach = Reach {
            ground: settings.reach * framing.lens().distance / Lens::P1.distance,
            doorway: settings.approach,
        };
        let (map, spaces, structure) = (&world.0.map, &world.0.spaces, &world.0.structure);
        if cut {
            // Nothing on screen to be consistent with.
            (reveal.focus, reveal.verdicts) = default();
        }
        let storeys = masses.storeys(feet, &reveal.verdicts);
        let away = |floor| masses.is_away(map, floor, &storeys);
        let closed = |floor| masses.is_closed(map, floor, &storeys);
        let site = Site { map, spaces, structure, away: &away, closed: &closed };
        let focus = Focus::around(site, explorer.footing, reach, &reveal.focus);
        let footing = explorer.footing;
        let scene = Scene {
            map,
            structure,
            spaces,
            masses: &masses,
            focus: &focus,
            footing,
            eye,
            settings: *rules,
            storeys: &storeys,
        };
        let verdicts = scene.decide(&reveal.verdicts);
        for (key, row) in &mut reveal.rows {
            let index = match key {
                Key::Mass(mass, _) => masses.assembly.index(*mass),
                Key::Cohort(_) => None,
            };
            row.behind = index.is_some_and(|i| scene.backs_floor(i));
        }
        (reveal.focus, reveal.verdicts) = (focus, verdicts);
        reveal.storeys = storeys;
        assign(&mut reveal, &world, &masses, &projection, *rules, eye, &mut sections);
    }
    reveal.advance(&settings.timing, time.delta_secs(), cut);
    if reveal.release() {
        let used: HashSet<u16> = reveal.rows.values().map(|r| r.slot).collect();
        for (_, mut slot) in &mut sections {
            if slot.0 != 0 && !used.contains(&slot.0) {
                *slot = Slot::default();
            }
        }
    }
    costs.verdicts = start.elapsed();
}

/// Points the sections of every judged part to their rows. Details share the row of their mass
/// as long as they give way in the same manner.
fn assign(
    reveal: &mut Reveal,
    world: &LogicalWorld,
    masses: &Masses,
    projection: &Projection,
    rules: VerdictSettings,
    eye: Vec3,
    sections: &mut Query<(&Section, &mut Slot)>,
) {
    let map = &world.0.map;
    for row in reveal.rows.values_mut() {
        row.wanted = false;
    }
    let shown: Vec<SurfaceId> = reveal.focus.floors().collect();
    let verdicts = std::mem::take(&mut reveal.verdicts);
    reveal.overflow = 0;
    let assembly = &masses.assembly;
    let mut forming: BTreeMap<usize, Option<u32>> = BTreeMap::new();
    let leaves =
        |mass| verdicts.get(&mass).is_some_and(|v: &Verdict| v.treatment == Treatment::Hidden);
    for (mass, slot) in reveal.split(leaves) {
        let details = assembly.index(mass).into_iter().flat_map(|i| assembly.details(i));
        let details = details.map(|i| assembly.parts()[i]);
        let details = details.filter(|d| reveal.any_row(*d).is_none());
        for part in std::iter::once(mass).chain(details) {
            for &entity in projection.entities(part) {
                if let Ok((_, mut own)) = sections.get_mut(entity) {
                    own.set_if_neq(slot.map_or(Slot::default(), Slot));
                }
            }
        }
    }
    for (&part, &verdict) in &verdicts {
        let host = assembly.index(part).map_or(part, |i| assembly.parts()[assembly.host(i)]);
        let alike = verdicts.get(&host).is_some_and(|v| v.treatment == verdict.treatment);
        let mass = if alike && reveal.may_join(part, host) { host } else { part };
        if mass != host {
            reveal.inherit(mass, host);
        }
        let Some(solid) = world.0.structure.part(mass).map(|p| p.shape) else {
            continue;
        };
        let pivot = solid.center.xz();
        let building = masses.building(mass).filter(|_| verdict.treatment == Treatment::Hidden);
        let departure = building.map(|b| reveal.departure(mass, forming.entry(b).or_default()));
        for &entity in projection.entities(part) {
            let Ok((section, mut slot)) = sections.get_mut(entity) else {
                continue;
            };
            let at = section.bounds.center.xz();
            let (floor, plane) = match verdict.treatment {
                Treatment::Hidden => (None, Vec3::ZERO),
                Treatment::CutAt(level) => (None, Vec3::Z * (level - UNDER_FLOOR)),
                Treatment::CutAlongFloors => {
                    let Some(floor) = floor_behind(map, shown.iter().copied(), at, eye) else {
                        continue;
                    };
                    let slope = floor.gradient();
                    let origin = floor.height_at(Vec2::ZERO) + rules.cut_height;
                    (Some(floor.id), slope.extend(origin))
                }
            };
            let plane = if verdict.treatment == Treatment::Hidden {
                plane
            } else {
                let asked = (mass, plane.to_array().map(f32::to_bits));
                *reveal.planes.entry(asked).or_insert_with(|| {
                    let details =
                        assembly.index(mass).into_iter().flat_map(|i| assembly.details(i));
                    let details = details.map(|i| assembly.parts()[i]);
                    let parts: Vec<PartId> = std::iter::once(mass).chain(details).collect();
                    projection.joints().clear_cut(&world.0.structure, &parts, plane)
                })
            };
            let Some(row) = reveal.row(departure.unwrap_or(Key::Mass(mass, floor)), verdict) else {
                reveal.overflow += 1;
                continue;
            };
            if !row.wanted {
                // First section of this pass.
                (row.wanted, row.verdict, row.span) = (true, verdict, 0.0);
            }
            if verdict.treatment != Treatment::Hidden {
                row.aim(plane, pivot);
                let top = section.bounds.bounds().max.y;
                row.span = row.span.max(top - plane.xy().dot(pivot) - plane.z);
            }
            slot.set_if_neq(Slot(row.slot));
        }
        if departure.is_none() {
            // Its own row now holds its progress.
            reveal.cohorts.remove(&mass);
        }
    }
    reveal.verdicts = verdicts;
}

fn draw(paint: Res<Paint>, world: Res<LogicalWorld>, reveal: Res<Reveal>, mut gizmos: Gizmos) {
    if *paint != Paint::Spaces {
        return;
    }
    let map = &world.0.map;
    for (i, patch) in reveal.focus().patches.iter().enumerate() {
        let strength = if i == 0 { 1.0 } else { 0.45 };
        let color = match patch.space {
            Some(_) => Color::srgba(0.35, 0.8, 1.0, strength),
            None => Color::srgba(1.0, 0.8, 0.3, strength),
        };
        for sample in &patch.samples {
            gizmos.cross(Isometry3d::from_translation(sample.at), 0.12 * sample.weight, color);
        }
        let Some(space) = patch.space.and_then(|id| world.0.spaces.get(id)) else {
            for floor in patch.floors.iter().filter_map(|id| map.surface(*id)) {
                for (a, b) in floor.boundary.edges() {
                    gizmos.line(floor.at(a), floor.at(b), color);
                }
            }
            continue;
        };
        let height = if space.height.is_finite() { space.height } else { 0.0 };
        let level = |p: Vec2| space.floor_at(map, p).map_or(0.0, |(_, y)| y);
        for (a, b) in space.outline.edges() {
            let [a, b] = [a, b].map(|p| Vec3::new(p.x, level(p), p.y));
            let up = Vec3::Y * height;
            gizmos.line(a, b, color);
            gizmos.line(a + up, b + up, color);
            gizmos.line(a, a + up, color);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HIDDEN: Verdict = Verdict { treatment: Treatment::Hidden, reason: Reason::Foreground };

    #[test]
    fn a_full_table_leaves_masses_whole_and_frees_rows_later() {
        let mut reveal = Reveal::default();
        let part = |i: usize| Key::Mass(PartId::from_name(&i.to_string()), None);
        for i in 1..SLOTS {
            assert!(reveal.row(part(i), HIDDEN).is_some());
        }
        assert!(reveal.row(part(SLOTS), HIDDEN).is_none());
        reveal.rows.get_mut(&part(7)).unwrap().wanted = false;
        assert!(reveal.release());
        assert!(reveal.row(part(SLOTS), HIDDEN).is_some());
        let mut slots: Vec<u16> = reveal.rows.values().map(|r| r.slot).collect();
        slots.sort_unstable();
        slots.dedup();
        assert_eq!(slots.len(), SLOTS - 1, "one row for each mass");
        assert_eq!((slots[0], slots[SLOTS - 2]), (1, SLOTS as u16 - 1));
    }

    #[test]
    fn a_cut_starts_level_and_ends_along_the_slope() {
        let cut = Verdict { treatment: Treatment::CutAlongFloors, reason: Reason::Boundary };
        let mut row = Row {
            slot: 1,
            verdict: cut,
            wanted: true,
            behind: false,
            hide: Ease::default(),
            sink: Ease::default(),
            plane: Vec3::new(0.5, 0.0, 1.0),
            span: 4.0,
            pivot: Vec2::new(10.0, 3.0),
            offset: Vec3::ZERO,
            sliding: 0.0,
        };
        assert_eq!(row.moving_plane(), Vec3::new(0.0, 0.0, 10.0));
        row.sink = Ease::OPEN;
        assert!(row.moving_plane().distance(row.plane) < 1e-5);
    }

    /// A cut that changes height slides there. It drops at once and waits before it rises.
    #[test]
    fn a_cut_slides_to_its_next_height() {
        let timing = RevealSettings::default().timing;
        let mut row = Row {
            slot: 1,
            verdict: Verdict { treatment: Treatment::CutAt(1.0), reason: Reason::Boundary },
            wanted: true,
            behind: false,
            hide: Ease::default(),
            sink: Ease::OPEN,
            plane: Vec3::Z,
            span: 4.0,
            pivot: Vec2::ZERO,
            offset: Vec3::ZERO,
            sliding: 0.0,
        };
        let level = |row: &Row| row.moving_plane().z;
        row.aim(Vec3::Z * 3.0, Vec2::ZERO);
        assert_eq!(level(&row), 1.0);
        row.slide(&timing, PATIENCE * 0.9);
        assert_eq!(level(&row), 1.0, "still waiting");
        row.slide(&timing, PATIENCE * 0.1 + timing.fade_in * 0.5);
        assert!((1.5..2.5).contains(&level(&row)), "{}", level(&row));
        let halfway = level(&row);
        row.aim(Vec3::Z, Vec2::ZERO);
        assert!((level(&row) - halfway).abs() < 1e-5);
        row.slide(&timing, timing.fade_out);
        assert!((level(&row) - 1.0).abs() < 1e-5, "no wait on the way down");
    }

    #[test]
    fn a_mass_that_changes_floors_or_treatment_continues_its_transition() {
        let mut reveal = Reveal::default();
        let timing = RevealSettings::default().timing;
        let mass = PartId::from_name("wall");
        let cut = Verdict { treatment: Treatment::CutAlongFloors, reason: Reason::Boundary };
        let key = |floor: &str| Key::Mass(mass, Some(SurfaceId::from_name(floor)));
        reveal.row(key("hall"), cut).unwrap();
        reveal.advance(&timing, 0.2, false);
        let sink = reveal.rows[&key("hall")].sink;
        assert!(sink.weight() > 0.0 && sink.weight() < 1.0);
        assert_eq!(reveal.row(key("stairs"), cut).unwrap().sink, sink);
        assert_eq!(reveal.row(Key::Mass(mass, None), HIDDEN).unwrap().sink, sink);
    }

    /// A storey uses one row. A wall that comes back earlier than the others does so from where
    /// it stands, and does not take them along.
    #[test]
    fn a_storey_shares_a_row_until_a_part_of_it_returns() {
        let mut reveal = Reveal::default();
        let timing = RevealSettings::default().timing;
        let masses: Vec<PartId> =
            (0..700).map(|i: u32| PartId::from_name(&format!("storey/{i}"))).collect();
        let mut forming = None;
        for mass in &masses {
            let key = reveal.departure(*mass, &mut forming);
            assert!(reveal.row(key, HIDDEN).is_some());
        }
        assert_eq!(reveal.rows.len(), 1);
        reveal.advance(&timing, 0.2, false);
        let gone = reveal.any_row(masses[0]).unwrap().hide;
        assert!(gone.weight() > 0.0 && gone.weight() < 1.0);

        let moved = reveal.split(|mass| mass != masses[3]);
        assert_eq!(moved.len(), 1);
        assert_eq!((moved[0].0, reveal.rows.len()), (masses[3], 2));
        let [back, away] = [masses[3], masses[4]].map(|m| *reveal.any_row(m).unwrap());
        assert_eq!((back.hide, back.wanted), (gone, false));
        assert_eq!((away.hide, away.wanted), (gone, true));
        assert!(reveal.split(|mass| mass != masses[3]).is_empty(), "already apart");

        // Once whole again, it can leave with others.
        for _ in 0..20 {
            reveal.advance(&timing, 0.2, false);
            reveal.release();
        }
        assert_eq!(reveal.rows.len(), 1);
        assert!(reveal.any_row(masses[3]).is_none());
    }
}
