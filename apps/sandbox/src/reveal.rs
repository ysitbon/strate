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
use strate_core::surface::Footing;

use crate::LogicalWorld;
use crate::azimuth::{Azimuth, shortest};
use crate::camera::{Lens, Tracking, ViewMode, player_view};
use crate::dissolve::Paint;
use crate::explorer::Explorer;
use crate::focus::{Focus, Reach, Site};
use crate::foresight::Foresight;
use crate::joints::UNDER_FLOOR;
use crate::measure::Costs;
use crate::occlusion::{Masking, OcclusionSettings};
use crate::partitions::InteriorWalls;
use crate::projection::{self, Projection, Section};
use crate::region::{self, Region, Timing};
use crate::schedule::Phase;
#[cfg(test)]
use crate::transition::level;
use crate::transition::{Passage, Stand};
use crate::verdict::{
    Closeup, Masses, Reason, Scene, Storeys, Treatment, Verdict, VerdictSettings, Verdicts,
    floor_behind,
};
use crate::zoom::{Curve, Viewpoint};

/// Rows of the table, shared with the shader. The first one means "whole".
pub const SLOTS: usize = 512;
/// The camera or the figure moves this far before masses are judged again, in meters.
const STRIDE: f32 = 0.2;
/// Ground around the feet that stays clear however close the camera is, in meters.
const CLOSE: f32 = 3.0;
/// While the view turns or zooms, what gave way waits this long before it comes back, in seconds.
/// Seen from a few degrees further, a building may well be in the way again.
const PATIENCE: f32 = 0.4;
/// Share of the usual time that a wall takes to leave the closest view. It passes in front of the
/// figure that much sooner.
const HASTE: f32 = 0.5;
/// The view has settled once it has not changed for this long, in seconds.
const SETTLED: f32 = 0.15;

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
    /// What the decision leaves of the mass, as long as it is wanted.
    target: Stand,
    /// Middle of the mass in plan.
    pivot: Vec2,
    passage: Passage,
    /// Elevation of the feet when the passage began.
    anchor: f32,
}

impl Row {
    fn goal(&self) -> Stand {
        if self.wanted { self.target } else { Stand::Whole }
    }
}

/// What a row tells the shader.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shown {
    pub slot: u16,
    pub reason: Reason,
    /// Everything below the first plane is drawn and nothing above the second one is: slope
    /// along X and Z, then elevation at the origin.
    pub planes: [Vec3; 2],
    /// Share gone of what lies between them.
    pub gone: f32,
    /// Elevation where the pattern of the band lies still. Everything that starts to change
    /// together shares it, so holes line up along the line of sight.
    pub anchor: f32,
}

impl Shown {
    /// Elevation up to which a box is drawn at a place, counting only the share that is left of
    /// the band above its lower plane.
    #[cfg(test)]
    pub fn top(&self, at: Vec2, [low, high]: [f32; 2]) -> f32 {
        let [kept, drawn] = self.planes.map(|plane| level(plane, at).clamp(low, high));
        kept.lerp(drawn, 1.0 - self.gone)
    }
}

/// Where the camera is, as far as decisions go: its side in degrees, and its zoom.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Side {
    pub azimuth: f32,
    pub zoom: f32,
}

/// Ground that masses may not hide from a view.
pub fn reach(settings: &RevealSettings, curve: &Curve, zoom: f32) -> Reach {
    let ground = settings.reach * curve.at(zoom).lens.distance / Lens::P1.distance;
    Reach { ground: ground.max(CLOSE), doorway: settings.approach }
}

/// What every side is judged from while the figure rests and the view changes around it.
///
/// Going on from one side to the next would leave traces: a building that gave way on the way
/// would stay away longer than one that did not. Here each side only depends on this place, so
/// turning back, all the way around, or zooming in and out ends with the same view.
#[derive(Clone, Debug, PartialEq)]
struct Seat {
    footing: Footing,
    /// Point framed by the camera.
    framed: Vec3,
    side: Side,
    focus: Focus,
    verdicts: Verdicts,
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
    /// Where the figure was when it last moved, with what was decided there.
    seat: Option<Seat>,
    /// Side of the camera in the last decision.
    side: Side,
    /// The camera in the last frame, and seconds since it last turned or zoomed.
    changed: (Side, f32),
    foresight: Foresight,
    /// Seconds since the figure last moved.
    stood: f32,
    judged_with: InteriorWalls,
    /// Masses left whole because the table was full.
    pub overflow: usize,
}

impl Reveal {
    pub fn focus(&self) -> &Focus {
        &self.focus
    }

    /// Storeys in use of the buildings around the feet.
    #[cfg(test)]
    pub fn storeys(&self) -> &Storeys {
        &self.storeys
    }

    pub fn verdicts(&self) -> &Verdicts {
        &self.verdicts
    }

    /// The scene as it was last judged, for a reader who wants to know why. Its `focus`, `storeys`
    /// and the decision it went on from come along.
    pub fn scene<'a>(
        &'a self,
        world: &'a LogicalWorld,
        masses: &'a Masses,
        settings: VerdictSettings,
        curve: &Curve,
    ) -> Option<(Scene<'a>, &'a Verdicts)> {
        self.scene_from(self.side, world, masses, settings, curve)
    }

    /// The same place seen from another side, at the same zoom.
    fn scene_from<'a>(
        &'a self,
        side: Side,
        world: &'a LogicalWorld,
        masses: &'a Masses,
        settings: VerdictSettings,
        curve: &Curve,
    ) -> Option<(Scene<'a>, &'a Verdicts)> {
        let seat = self.seat.as_ref()?;
        let neutral = curve.at(0.0);
        let view = |at, side: Side| player_view(at, neutral, side.azimuth).translation;
        let judging = curve.judging(side.zoom);
        let scene = Scene {
            map: &world.0.map,
            spaces: &world.0.spaces,
            masses,
            focus: &self.focus,
            footing: seat.footing,
            eye: player_view(seat.framed, judging, side.azimuth).translation,
            neutral: view(seat.framed, side),
            offset: view(Vec3::ZERO, side),
            former: view(Vec3::ZERO, seat.side),
            tilt: judging.lens.pitch - curve.at(seat.side.zoom).lens.pitch,
            close: Closeup::of(curve, side.zoom, |look| {
                player_view(Vec3::ZERO, look, side.azimuth).translation
            }),
            settings,
            storeys: &self.storeys,
        };
        Some((scene, &seat.verdicts))
    }

    /// Decides for a side, going on from what the seat remembers.
    fn judge(
        &self,
        side: Side,
        world: &LogicalWorld,
        masses: &Masses,
        settings: VerdictSettings,
        curve: &Curve,
    ) -> Verdicts {
        let scene = self.scene_from(side, world, masses, settings, curve);
        scene.map(|(scene, previous)| scene.decide(previous)).unwrap_or_default()
    }

    /// Side of the camera in the last decision.
    #[cfg(test)]
    pub fn side(&self) -> Side {
        self.side
    }

    /// Space under the feet, if any.
    pub fn occupied(&self) -> Option<SpaceId> {
        self.focus.patches.first().and_then(|p| p.space)
    }

    pub fn shown(&self) -> impl Iterator<Item = Shown> + '_ {
        self.rows.values().map(|row| Shown {
            slot: row.slot,
            reason: row.verdict.reason,
            planes: row.passage.planes(),
            gone: row.passage.gone(),
            anchor: row.anchor,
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
            let passage = sibling.map(|r| r.passage).unwrap_or_default();
            let pivot = sibling.map(|r| r.pivot).unwrap_or_default();
            let anchor = sibling.map(|r| r.anchor).unwrap_or_default();
            let next = self.rows.len() as u16 + 1;
            let slot = self.free.pop().or((usize::from(next) < SLOTS).then_some(next))?;
            let target = passage.rest().unwrap_or_default();
            let row = Row { slot, verdict, wanted: true, target, pivot, passage, anchor };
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
        let gone = |r: &Row| r.passage.rest() == Some(Stand::Gone);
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

    /// A row that takes a section back to its whole height from where another row left it. None if
    /// it is whole already, or if the table is full.
    fn back(&mut self, key: Key, from: u16) -> Option<u16> {
        let row = *self.rows.values().find(|row| row.slot == from)?;
        let known = self.rows.contains_key(&key);
        let own = self.row(key, row.verdict)?;
        if !known {
            *own = Row { slot: own.slot, ..row };
        }
        own.wanted = false;
        Some(own.slot)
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

    fn advance(&mut self, timing: &Timing, seconds: f32, cut: bool, ground: f32) {
        let cohorts = self.cohorts.iter().filter(|_| !self.foresight.is_idle());
        let cohorts = cohorts.filter(|(mass, _)| self.foresight.needs(**mass, false));
        let cohorts: BTreeSet<u32> = cohorts.map(|(_, cohort)| *cohort).collect();
        for (key, row) in &mut self.rows {
            let needed = match key {
                Key::Mass(mass, _) => self.foresight.needs(*mass, row.wanted),
                Key::Cohort(cohort) => cohorts.contains(cohort),
            };
            let target = row.goal();
            if row.passage.rest().is_some() {
                row.anchor = ground;
            }
            if cut {
                row.passage = Passage::resting(target);
            } else {
                // One that is on its way back already goes on.
                let waits = needed && target != Stand::Gone && row.passage.is_left();
                let delay = if waits { f32::INFINITY } else { timing.return_delay };
                let timing = Timing { return_delay: delay, ..*timing };
                row.passage.advance(target, row.pivot, &timing, seconds);
            }
        }
    }

    /// Forgets rows that no longer change anything. Tells whether there were any.
    fn release(&mut self) -> bool {
        let idle = |r: &Row| !r.wanted && r.passage.rest() == Some(Stand::Whole);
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
            index
                .run_if(resource_changed::<LogicalWorld>)
                .in_set(Phase::Project)
                .before(projection::reconcile),
        )
        .add_systems(
            Update,
            update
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
        let masses = Masses::of(structure, &world.0.program.envelopes);
        commands.insert_resource(masses.with_partitions(&world.0.map, &world.0.spaces));
    }
    costs.index = start.elapsed();
}

pub fn update(
    time: Res<Time>,
    world: Res<LogicalWorld>,
    (mode, masking, region): (Res<ViewMode>, Res<OcclusionSettings>, Res<Region>),
    (settings, rules, viewpoint): (Res<RevealSettings>, Res<VerdictSettings>, Viewpoint),
    masses: Res<Masses>,
    projection: Res<Projection>,
    explorer: Single<&Explorer>,
    (tracking, azimuth): (Res<Tracking>, Res<Azimuth>),
    mut reveal: ResMut<Reveal>,
    mut costs: ResMut<Costs>,
    mut sections: Query<(&Section, &mut Slot)>,
) {
    let start = Instant::now();
    if world.is_changed() {
        reveal.planes.clear();
    }
    if *mode != ViewMode::Player || masking.masking() != Masking::Hybrid {
        if !reveal.rows.is_empty() || reveal.seat.is_some() {
            reveal.clear();
            for (_, mut slot) in &mut sections {
                slot.set_if_neq(Slot::default());
            }
        }
        return;
    }
    let cut = region.is_cut() || reveal.seat.is_none();
    let footing = explorer.footing;
    let feet = footing.position;
    let framed = tracking.point().unwrap_or(feet);
    // The camera turns by less than a sector, or zooms by less than a step, without a new decision,
    // and a decision never depends on where the camera happened to be caught on the way.
    let (curve, zoom) = (viewpoint.curve(), viewpoint.zoom());
    let side = Side { azimuth: azimuth.judged(), zoom: zoom.judged() };
    let moved = reveal.seat.as_ref().is_none_or(|seat| {
        seat.framed.distance(framed).max(seat.footing.position.distance(feet)) > STRIDE
    });
    let changed = world.is_changed()
        || settings.is_changed()
        || rules.is_changed()
        || viewpoint.is_redefined();
    let anew = cut || moved || changed;
    let (map, spaces, structure) = (&world.0.map, &world.0.spaces, &world.0.structure);
    let around = |storeys: &Storeys, zoom: f32, previous: &Focus| {
        let away = |floor| masses.is_away(map, floor, storeys);
        let closed = |floor| masses.is_closed(map, floor, storeys);
        let level = |floor| masses.is_level(map, floor, storeys);
        let site = Site { map, spaces, structure, away: &away, closed: &closed, level: &level };
        Focus::around(site, footing, reach(&settings, &curve, zoom), previous)
    };
    reveal.stood = if anew { 0.0 } else { reveal.stood + time.delta_secs() };
    let mut judged = anew;
    if anew {
        if cut {
            // Nothing on screen to be consistent with.
            (reveal.focus, reveal.verdicts) = default();
        }
        let storeys = masses.storeys(feet, &reveal.verdicts);
        let focus = around(&storeys, side.zoom, &reveal.focus);
        (reveal.focus, reveal.storeys) = (focus.clone(), storeys);
        // What one policy lowered says nothing about another. The view is judged as if the figure
        // had just been put there.
        if reveal.judged_with != rules.walls {
            reveal.judged_with = rules.walls;
            reveal.verdicts.clear();
        }
        let verdicts = std::mem::take(&mut reveal.verdicts);
        let former = Seat { footing, framed, side: reveal.side, focus: focus.clone(), verdicts };
        reveal.seat = Some(former);
        reveal.side = side;
        reveal.verdicts = reveal.judge(side, &world, &masses, *rules, &curve);
        let verdicts = reveal.verdicts.clone();
        reveal.seat = Some(Seat { footing, framed, side, focus, verdicts });
        reveal.foresight.move_on();
        assign(&mut reveal, &world, &masses, &projection, &curve, &mut sections);
    } else if reveal.side != side {
        let zoomed = reveal.side.zoom != side.zoom;
        reveal.side = side;
        if zoomed {
            reveal.foresight.move_on();
        }
        let Some(seat) = &reveal.seat else { return };
        if seat.side == side {
            let (focus, verdicts) = (seat.focus.clone(), seat.verdicts.clone());
            (reveal.focus, reveal.verdicts) = (focus, verdicts);
        } else {
            if zoomed {
                reveal.focus = around(&reveal.storeys, side.zoom, &seat.focus);
            }
            let known = reveal.foresight.recall(side);
            judged = known.is_none();
            reveal.verdicts =
                known.unwrap_or_else(|| reveal.judge(side, &world, &masses, *rules, &curve));
        }
        assign(&mut reveal, &world, &masses, &projection, &curve, &mut sections);
    }
    let (former, since) = reveal.changed;
    let now = Side { azimuth: azimuth.degrees(), zoom: zoom.offset() };
    let since = if !cut && former != now { 0.0 } else { since + time.delta_secs() };
    reveal.changed = (now, if cut { SETTLED } else { since });
    let mut timing = settings.timing;
    timing.fade_out *= 1.0.lerp(HASTE, curve.closeness(side.zoom));
    if reveal.changed.1 < SETTLED {
        timing.return_delay = timing.return_delay.max(PATIENCE);
    }
    // From the framing and beyond, buildings pass slowly enough. On foot, what is foreseen from one
    // place is lost at the next one, so it only uses the frames that decide nothing else.
    let has_time = !judged || reveal.stood > SETTLED;
    if cut || side.zoom >= 0.0 || reveal.changed.1 >= SETTLED {
        reveal.foresight.forget();
    } else {
        reveal.foresight.follow(shortest(former.azimuth, now.azimuth), time.delta_secs());
        if let Some(next) = reveal.foresight.next(side)
            && has_time
            && !reveal.foresight.knows(next)
        {
            let verdicts = reveal.judge(next, &world, &masses, *rules, &curve);
            reveal.foresight.look(next, verdicts);
        }
    }
    reveal.advance(&timing, time.delta_secs(), cut, feet.y);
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
    curve: &Curve,
    sections: &mut Query<(&Section, &mut Slot)>,
) {
    let map = &world.0.map;
    for row in reveal.rows.values_mut() {
        row.wanted = false;
    }
    let on_screen: HashMap<u16, (Passage, f32)> =
        reveal.rows.values().map(|row| (row.slot, (row.passage, row.anchor))).collect();
    let shown: Vec<SurfaceId> = reveal.focus.floors().collect();
    let framed = reveal.seat.as_ref().map_or(Vec3::ZERO, |seat| seat.framed);
    let eye = player_view(framed, curve.at(0.0), reveal.side.azimuth).translation;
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
        let Some(solid) = masses.structure.part(mass).map(|p| p.shape) else {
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
                Treatment::CutAlongFloors(height) => {
                    let Some(floor) = floor_behind(map, shown.iter().copied(), at, eye) else {
                        continue;
                    };
                    let slope = floor.gradient();
                    let origin = floor.height_at(Vec2::ZERO) + height;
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
                    let parts = std::iter::once(mass).chain(details).map(|part| masses.whole(part));
                    let parts: Vec<PartId> = parts.collect();
                    projection.joints().clear_cut(&world.0.structure, &parts, plane)
                })
            };
            let Some(row) = reveal.row(departure.unwrap_or(Key::Mass(mass, floor)), verdict) else {
                reveal.overflow += 1;
                continue;
            };
            // A row left over from a moment ago has gone its own way since.
            if row.slot != slot.0
                && !row.wanted
                && !matches!(departure, Some(Key::Cohort(_)))
                && let Some(&(passage, anchor)) = on_screen.get(&slot.0)
            {
                (row.passage, row.anchor) = (passage, anchor);
            }
            (row.wanted, row.verdict, row.pivot) = (true, verdict, pivot);
            row.target = match verdict.treatment {
                Treatment::Hidden => Stand::Gone,
                _ => Stand::Cut(plane),
            };
            slot.set_if_neq(Slot(row.slot));
        }
        if departure.is_none() {
            // Its own row now holds its progress.
            reveal.cohorts.remove(&mass);
        }
    }
    // A detail that shared the row of its wall may stand whole again before the wall does.
    let wanted: HashSet<u16> =
        reveal.rows.values().filter(|row| row.wanted).map(|row| row.slot).collect();
    for (section, mut slot) in sections.iter_mut().filter(|(_, slot)| wanted.contains(&slot.0)) {
        if !verdicts.contains_key(&section.mass)
            && let Some(row) = reveal.back(Key::Mass(section.mass, None), slot.0)
        {
            *slot = Slot(row);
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
    fn a_mass_that_changes_floors_or_treatment_continues_its_transition() {
        let mut reveal = Reveal::default();
        let timing = RevealSettings::default().timing;
        let mass = PartId::from_name("wall");
        let cut = Verdict { treatment: Treatment::CutAlongFloors(0.8), reason: Reason::Boundary };
        let key = |floor: &str| Key::Mass(mass, Some(SurfaceId::from_name(floor)));
        reveal.row(key("hall"), cut).unwrap().target = Stand::Cut(Vec3::Z);
        reveal.advance(&timing, 0.2, false, 0.0);
        let passage = reveal.rows[&key("hall")].passage;
        assert!(passage.gone() > 0.0 && passage.gone() < 1.0);
        assert_eq!(reveal.row(key("stairs"), cut).unwrap().passage, passage);
        assert_eq!(reveal.row(Key::Mass(mass, None), HIDDEN).unwrap().passage, passage);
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
            reveal.row(key, HIDDEN).unwrap().target = Stand::Gone;
        }
        assert_eq!(reveal.rows.len(), 1);
        reveal.advance(&timing, 0.2, false, 0.0);
        let on_its_way = reveal.any_row(masses[0]).unwrap().passage;
        assert!(on_its_way.gone() > 0.0 && on_its_way.gone() < 1.0);

        let moved = reveal.split(|mass| mass != masses[3]);
        assert_eq!(moved.len(), 1);
        assert_eq!((moved[0].0, reveal.rows.len()), (masses[3], 2));
        let [back, away] = [masses[3], masses[4]].map(|m| *reveal.any_row(m).unwrap());
        assert_eq!((back.passage, back.wanted), (on_its_way, false));
        assert_eq!((away.passage, away.wanted), (on_its_way, true));
        assert!(reveal.split(|mass| mass != masses[3]).is_empty(), "already apart");

        // Once whole again, it can leave with others.
        for _ in 0..20 {
            reveal.advance(&timing, 0.2, false, 0.0);
            reveal.release();
        }
        assert_eq!(reveal.rows.len(), 1);
        assert!(reveal.any_row(masses[3]).is_none());
    }
}
