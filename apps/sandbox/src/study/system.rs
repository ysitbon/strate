//! Runs the shared policy once per frame, then the treatment in use.

use std::collections::{BTreeMap, BTreeSet};
use std::time::Instant;

use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use district_demo::BODY;
use strate_core::geometry::OrientedBox;
use strate_core::id::{PartId, SpaceId, SurfaceId};
use strate_core::vicinity::Vicinity;

use crate::LogicalWorld;
use crate::camera::{self, ViewMode};
use crate::explorer::Explorer;
use crate::joints::UNDER_FLOOR;
use crate::measure::Costs;
use crate::occlusion::OcclusionSettings;
use crate::preview::look_ahead;
use crate::projection::{self, Projection, Section};
use crate::region::{Region, Timing};
use crate::reveal::{self, Shown, Slot};
use crate::schedule::Phase;
use crate::study::blockers::{Blockers, CLEAR, Finding, Width};
use crate::study::blocks::{BlockId, Blocks, Obstacle};
use crate::study::cone::{Cone, TORSO};
use crate::study::controls;
use crate::study::section::{Fate, Room};
use crate::study::sightlines::{Mask, Reading, Targets};
use crate::study::table::Table;
use crate::study::watch::{Limits, Stuck, Treatment, Watch};
use crate::transition::Stand;
use crate::verdict::{Masses, Reason};

/// The camera or the figure moves this far before it looks again, in meters.
const STRIDE: f32 = 0.05;
/// The same for a figure that turns on the spot: cosine of about twenty degrees.
const TURNED: f32 = 0.94;
/// A room just left only opens again after this many meters. Pausing on a threshold or turning
/// back on a landing changes nothing.
const TURN_BACK: f32 = 0.5;

/// Starting values of the trial.
#[derive(Resource, Clone, Copy, Debug, PartialEq)]
pub struct StudySettings {
    pub limits: Limits,
    /// Walk within which the ground has to stay readable, in meters.
    pub reach: f32,
    /// Pace of buildings that leave, and of storeys that open.
    pub timing: Timing,
    /// Radii of the cone at the depth of the figure, in meters: fully clear, then untouched.
    pub radii: [f32; 2],
    /// Pace of a part that the cone goes through once it is in the way.
    pub openings: Timing,
}

impl Default for StudySettings {
    fn default() -> Self {
        Self {
            limits: Limits::default(),
            reach: 7.0,
            timing: Timing { fade_out: 0.25, fade_in: 0.35, return_delay: 0.0 },
            radii: [4.0, 7.0],
            openings: Timing { fade_out: 0.2, fade_in: 0.35, return_delay: 0.0 },
        }
    }
}

/// What one look led to, for the readout, the recordings and the tests.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Outcome {
    /// Shares of the figure and of the ground hidden by everything, before anything leaves.
    pub before: [f32; 2],
    /// The same after the treatment in use.
    pub after: [f32; 2],
    /// Share of the next steps hidden before and after, see [`Targets::immediate`].
    pub steps: [f32; 2],
}

/// What leaves with a block, as long as it has to.
#[derive(Clone, Debug)]
struct Leaving {
    /// What ends below this elevation stays. Fixed when the block starts to leave, so that
    /// walking down a slope does not take it apart piece by piece.
    level: f32,
}

#[derive(Resource, Default)]
pub struct Study {
    treatment: Option<Treatment>,
    watch: Watch,
    reading: Reading,
    /// Camera, feet and heading of the last look.
    looked: Option<([Vec3; 2], Vec2)>,
    room: Option<Room>,
    /// The place before this one, and where the figure went from one to the other.
    former: Option<(Option<SpaceId>, Vec3)>,
    kept: BTreeSet<usize>,
    leaving: BTreeMap<BlockId, Leaving>,
    /// What every part has to do, then what the sections were last told.
    proposed: BTreeMap<usize, (Fate, Reason)>,
    plan: BTreeMap<usize, (Fate, Reason)>,
    /// Room that the ceiling was last opened for.
    opened_for: Option<SpaceId>,
    table: Table,
    /// The figure and its next steps.
    next: Targets,
    /// Floors within a walk, for the route.
    near: BTreeSet<SurfaceId>,
    blockers: Blockers,
    /// What stays of the parts that only leave above the room.
    remains: BTreeMap<usize, Vec<OrientedBox>>,
    /// Whether this frame shows its result at once.
    at_once: bool,
    torso: Vec3,
    radii: [f32; 2],
    stuck: BTreeMap<Stuck, Option<Obstacle>>,
    outcome: Outcome,
}

impl Study {
    pub fn treatment(&self) -> Option<Treatment> {
        self.treatment
    }

    pub fn watch(&self) -> &Watch {
        &self.watch
    }

    /// The room in use, with the height of its cut.
    pub fn room(&self) -> Option<&Room> {
        self.room.as_ref()
    }

    pub fn outcome(&self) -> &Outcome {
        &self.outcome
    }

    /// Obstructions that the treatment may not touch.
    pub fn stuck(&self) -> impl Iterator<Item = (Stuck, Option<Obstacle>)> + '_ {
        self.stuck.iter().map(|(stuck, why)| (*stuck, *why))
    }

    /// Number of parts that are not whole.
    pub fn given_way(&self) -> usize {
        self.plan.len()
    }

    /// How the cone goes through a part, if it does.
    pub fn width(&self, part: PartId) -> Option<Width> {
        let on = self.treatment == Some(Treatment::Cone);
        self.blockers.width(part).filter(|_| on)
    }

    /// Whether a part has to be whole in this very frame: the footing and its rails.
    pub fn keeps(&self, part: PartId) -> bool {
        self.blockers.keeps(part)
    }

    /// What lines of sight meet on their way to the figure and its next steps.
    pub fn findings<'a>(&'a self, masses: &'a Masses) -> impl Iterator<Item = Finding> + 'a {
        let on = self.treatment == Some(Treatment::Cone);
        self.blockers.findings(masses).filter(move |_| on)
    }

    /// Shares of the figure and of its next steps among the lines of a finding.
    pub fn shares(&self, lines: Mask) -> [f32; 2] {
        self.next.shares(lines)
    }

    /// Whether nothing has to fade in this frame: after a cut, or a switch.
    pub fn is_at_once(&self) -> bool {
        self.at_once
    }

    #[cfg(test)]
    pub fn is_settled(&self) -> bool {
        self.table.is_settled()
    }

    pub fn shown(&self) -> impl Iterator<Item = Shown> + '_ {
        self.table.shown()
    }

    /// The cone of treatment B.
    pub fn cone(&self) -> Option<Cone> {
        let on = self.treatment == Some(Treatment::Cone);
        on.then_some(Cone { torso: self.torso, radii: self.radii })
    }

    /// Requests that the table of transitions had no room for.
    #[cfg(test)]
    pub fn overflow(&self) -> usize {
        self.table.overflow
    }

    /// What every part around the figure does.
    #[cfg(test)]
    pub fn fate(&self, part: usize) -> Option<Fate> {
        self.plan.get(&part).map(|(fate, _)| *fate)
    }
}

pub fn plugin(app: &mut App) {
    app.add_plugins(controls::plugin)
        .init_resource::<Study>()
        .init_resource::<StudySettings>()
        .init_resource::<Blocks>()
        .add_systems(
            Update,
            index
                .run_if(resource_exists_and_changed::<Masses>)
                .in_set(Phase::Project)
                .after(projection::reconcile),
        )
        // The older view and this one use the same table, one at a time.
        .add_systems(Update, retire.after(Phase::Project).before(reveal::update))
        .add_systems(
            Update,
            update
                .after(camera::frame)
                .after(reveal::update)
                .after(Phase::Project)
                .before(Phase::Occlude),
        );
}

fn index(world: Res<LogicalWorld>, masses: Res<Masses>, mut blocks: ResMut<Blocks>) {
    let district = &world.0;
    let floors = district.map.surfaces().iter();
    let rooms = floors.filter_map(|s| Some((s.id, district.room(s.id)?.id))).collect();
    *blocks = Blocks::of(&masses, &district.map, district.ground(), rooms);
}

/// Puts everything back once another view takes over.
pub fn retire(
    mode: Res<ViewMode>,
    masking: Res<OcclusionSettings>,
    mut study: ResMut<Study>,
    mut slots: Query<&mut Slot>,
) {
    let active = *mode == ViewMode::Player && masking.masking().treatment().is_some();
    if active || study.treatment.is_none() {
        return;
    }
    *study = Study::default();
    for mut slot in &mut slots {
        slot.set_if_neq(Slot::default());
    }
}

/// Everything the policy reads.
#[derive(SystemParam)]
pub struct Input<'w, 's> {
    time: Res<'w, Time>,
    world: Res<'w, LogicalWorld>,
    masses: Res<'w, Masses>,
    blocks: Res<'w, Blocks>,
    projection: Res<'w, Projection>,
    region: Res<'w, Region>,
    settings: Res<'w, StudySettings>,
    explorer: Single<'w, 's, &'static Explorer>,
    camera: Single<'w, 's, &'static Transform, With<Camera3d>>,
}

pub fn update(
    input: Input,
    (mode, masking): (Res<ViewMode>, Res<OcclusionSettings>),
    mut study: ResMut<Study>,
    mut costs: ResMut<Costs>,
    mut sections: Query<(&Section, &mut Slot)>,
) {
    let Some(treatment) = masking.masking().treatment().filter(|_| *mode == ViewMode::Player)
    else {
        return;
    };
    let start = Instant::now();
    let study = &mut *study;
    let rebuilt = input.masses.is_changed() || input.blocks.is_changed();
    let entered = study.treatment.is_none();
    let switched = study.treatment != Some(treatment);
    // After a cut nothing on screen has to be consistent with the past.
    let cut = input.region.is_cut() || entered || rebuilt;
    study.treatment = Some(treatment);
    study.radii = input.settings.radii;
    let seconds = input.time.delta_secs();
    let footing = input.explorer.footing;
    let (eye, feet) = (input.camera.translation, footing.position);
    study.torso = feet + Vec3::Y * TORSO;

    let changed = study.enter(&input, cut);
    let heading = input.explorer.heading;
    let moved = study.looked.is_none_or(|([e, f], h)| {
        // Turning around on the spot changes what comes next.
        e.distance(eye).max(f.distance(feet)) > STRIDE || h.dot(heading) < TURNED
    });
    let look = cut || changed || moved || input.world.is_changed() || input.settings.is_changed();
    if look {
        study.looked = Some(([eye, feet], heading));
        study.look(&input, eye);
    }
    let weighed = look || study.watch.is_waiting();
    if weighed {
        study.watch.follow(&input.settings.limits, &study.reading, seconds, cut);
    }
    let decided = look || switched || (weighed && study.watch.is_changing());
    if decided {
        study.decide(&input, treatment);
        study.measure(&input, &sections);
    }
    let follows = treatment == Treatment::Cone && (decided || study.blockers.is_waiting());
    let opened = follows && study.open(&input, eye, decided, cut || switched);
    // A switch compares two treatments of one moment, so it shows the other one at once.
    let now = cut || switched;
    if rebuilt {
        for (_, mut slot) in &mut sections {
            slot.set_if_neq(Slot::default());
        }
        (study.table, study.plan) = default();
    }
    study.at_once = now;
    study.carry_out(&input, now, feet.y, &mut sections);
    study.table.advance(&input.settings.timing, if now { 0.0 } else { seconds });
    if study.table.is_loose() {
        study.table.tidy(sections.iter_mut().map(|(_, slot)| slot));
    }
    if decided || opened {
        study.judge(&input, eye);
    }
    costs.verdicts = start.elapsed();
}

impl Study {
    /// Follows the figure from room to room, and out of them. Tells whether the room changed.
    fn enter(&mut self, input: &Input, cut: bool) -> bool {
        let footing = input.explorer.footing;
        let feet = footing.position;
        let next = input.blocks.room(footing.surface);
        let current = self.room.as_ref().map(|r| r.space);
        if cut {
            self.former = None;
        } else {
            let back = self
                .former
                .is_some_and(|(former, at)| former == next && at.distance(feet) < TURN_BACK);
            if next == current || back {
                return false;
            }
            self.former = Some((current, feet));
        }
        let space = next.and_then(|id| input.world.0.spaces.get(id));
        self.room =
            space.and_then(|s| Room::of(s, &input.world.0.map, &input.masses, &input.blocks));
        true
    }

    /// Measures what is in the way, and what may not leave.
    fn look(&mut self, input: &Input, eye: Vec3) {
        let Input { world, masses, blocks, settings, explorer, .. } = input;
        let (map, footing) = (&world.0.map, explorer.footing);
        let feet = footing.position;
        let space = self.room.as_ref().map(|r| r.space);
        // Out in the street, rooms are closed. Inside, so are all the others.
        let here = |floor: SurfaceId| floor == footing.surface || blocks.room(floor) == space;
        let vicinity = Vicinity::around(map, footing, settings.reach, |p| here(p.a) && here(p.b));
        let solids = world.0.structure.solids();
        let ahead = look_ahead(map, solids, &BODY, footing, explorer.heading, settings.reach);
        let ahead = ahead.path.nodes.iter().copied().skip(1);
        let ahead: Vec<Vec3> = ahead
            .filter(|at| {
                // The way ahead may lead into the next room, which does not show yet.
                let on = |id: SurfaceId| {
                    map.surface(id).is_some_and(|s| {
                        let plan = Vec2::new(at.x, at.z);
                        s.boundary.contains(plan, 0.01) && (s.height_at(plan) - at.y).abs() < 0.1
                    })
                };
                vicinity.floors().any(|(id, _)| on(id))
            })
            .collect();
        self.next = Targets::immediate(map, &vicinity, feet, eye, &ahead);
        let targets = Targets::around(map, &vicinity, feet, eye, &ahead, settings.reach);
        let inside = [self.room.as_ref().map(|r| r.building), self.room.as_ref().map(|r| r.wing)];
        let reach = settings.limits.near[1];
        self.reading = Reading::take(masses, blocks, targets, eye, feet, inside, reach);
        if self.room.is_some() {
            // Indoors nothing is a neighbor: what stands in front of the room leaves.
            self.reading.blocks.values_mut().for_each(|b| b.distance = f32::INFINITY);
        }
        let mut floors: BTreeSet<SurfaceId> = vicinity.floors().map(|(id, _)| id).collect();
        if let Some(space) = space.and_then(|id| world.0.spaces.get(id)) {
            // The flight that leads to another storey, and the landing where it ends.
            floors.extend(space.floors.iter().copied());
            let next = map.exits(footing.surface).map(|p| (p.other(footing.surface), p.middle().y));
            let shown = |id| blocks.floor(id).iter().any(|i| self.kept.contains(i));
            let next = next.filter(|(id, level)| Room::shows(level - feet.y, shown(*id)));
            floors.extend(next.map(|(id, _)| id));
        }
        self.kept = floors.iter().flat_map(|id| blocks.furnished(*id)).copied().collect();
        self.near = floors;
    }

    /// Finds what the cone goes through, once it is known what has left. Tells whether that changed.
    fn open(&mut self, input: &Input, eye: Vec3, fresh: bool, at_once: bool) -> bool {
        let Some(cone) = self.cone() else { return false };
        let with = (&*input.masses, &*input.blocks);
        if fresh {
            let own = input.explorer.footing.surface;
            let (plan, remains) = (&self.proposed, &self.remains);
            let shows = |i: usize, ends: [Vec3; 2]| shows(plan, remains, i, ends);
            self.blockers.look(with, own, &self.near, (&self.next, eye, cone), shows);
        }
        self.blockers.follow(with, &self.next, input.time.delta_secs(), at_once)
    }

    /// Chooses what every part does. The cone removes nothing but the storeys above a room.
    fn decide(&mut self, input: &Input, treatment: Treatment) {
        let Input { masses, blocks, .. } = input;
        let level = self.reading.targets.lowest();
        let removal = treatment == Treatment::Removal;
        let far: BTreeSet<BlockId> = self.watch.far().collect();
        let near: BTreeSet<BlockId> = self.watch.blockers().collect();
        let wanted: BTreeSet<BlockId> =
            far.iter().chain(&near).copied().filter(|_| removal).collect();
        self.leaving.retain(|id, _| wanted.contains(id));
        self.stuck.clear();
        let mut plan: BTreeMap<usize, (Fate, Reason)> = BTreeMap::new();
        if let Some(room) = &self.room {
            let fates = room.fates(masses, blocks, &self.kept);
            plan.extend(fates.into_iter().map(|(i, fate)| {
                let reason = if fate == Fate::Opened { Reason::Overhead } else { Reason::Storey };
                (i, (fate, reason))
            }));
        }
        for id in wanted {
            let level = self.leaving.get(&id).map_or(level, |l| l.level);
            let parts = blocks.leaving(masses, id, level, &self.kept);
            match &parts {
                Ok(parts) => {
                    let reason =
                        if far.contains(&id) { Reason::Foreground } else { Reason::Boundary };
                    plan.extend(parts.iter().map(|i| (*i, (Fate::Gone, reason))));
                }
                Err(obstacle) => {
                    self.stuck.insert(Stuck::Kept(id), Some(*obstacle));
                }
            }
            self.leaving.insert(id, Leaving { level });
        }
        self.proposed = plan;
    }

    /// Notes what is left of a slab that opens above the room only.
    fn measure(&mut self, input: &Input, sections: &Query<(&Section, &mut Slot)>) {
        self.remains.clear();
        let Some(room) = &self.room else { return };
        let ids = input.masses.assembly.parts();
        for (&i, _) in self.proposed.iter().filter(|(_, (fate, _))| *fate == Fate::Opened) {
            let pieces = input.projection.entities(ids[i]).iter();
            let bounds = pieces.filter_map(|e| sections.get(*e).ok()).map(|(s, _)| s.bounds);
            self.remains.insert(i, bounds.filter(|b| !room.is_under(b)).collect());
        }
    }

    /// Sends the sections of every part that changed to where they have to be.
    fn carry_out(
        &mut self,
        input: &Input,
        now: bool,
        ground: f32,
        sections: &mut Query<(&Section, &mut Slot)>,
    ) {
        let room = self.room.clone();
        let space = room.as_ref().map(|r| r.space);
        if !now && self.proposed == self.plan && self.opened_for == space {
            return;
        }
        let ids = input.masses.assembly.parts();
        let same_room = self.opened_for == space;
        let parts: BTreeSet<usize> =
            self.plan.keys().chain(self.proposed.keys()).copied().collect();
        self.table.begin();
        for i in parts {
            let (old, new) = (self.plan.get(&i), self.proposed.get(&i));
            let opened = |f: Option<&(Fate, Reason)>| f.is_some_and(|f| f.0 == Fate::Opened);
            if !now && old.map(|f| f.0) == new.map(|f| f.0) && (same_room || !opened(new)) {
                continue;
            }
            let reason = new.or(old).map_or(Reason::Foreground, |f| f.1);
            for &entity in input.projection.entities(ids[i]) {
                let Ok((section, mut slot)) = sections.get_mut(entity) else { continue };
                let to = match new.map(|f| f.0) {
                    None => Stand::Whole,
                    Some(Fate::Gone) => Stand::Gone,
                    Some(Fate::Cut(level)) => Stand::Cut(Vec3::Z * (level - UNDER_FLOOR)),
                    Some(Fate::Opened) => {
                        let over = room.as_ref().is_some_and(|r| r.is_under(&section.bounds));
                        if over { Stand::Gone } else { Stand::Whole }
                    }
                };
                let next = self.table.shift(*slot, to, reason, ground, now);
                slot.set_if_neq(next);
            }
        }
        self.plan.clone_from(&self.proposed);
        self.opened_for = space;
    }

    /// Looks again through what the treatment leaves, the room cut included.
    fn judge(&mut self, input: &Input, eye: Vec3) {
        let reading = &self.reading;
        let (masses, blocks) = (&input.masses, &input.blocks);
        let cone = self.cone();
        let ids = masses.assembly.parts();
        let count = |targets: &Targets| {
            let [mut all, mut rest]: [Mask; 2] = [0; 2];
            targets.cross(
                masses,
                eye,
                |i| if cone.is_some() { blocks.shields(i) } else { blocks.hides(i) },
                |i, line, ends| {
                    let Some(face) = masses.face(i, eye, ends) else { return };
                    all |= 1 << line;
                    let open = cone.zip(self.width(ids[i])).is_some_and(|(cone, width)| {
                        cone.opening(eye, face, width.tight()) > CLEAR
                    });
                    if shows(&self.plan, &self.remains, i, [ends[0], face]) && !open {
                        rest |= 1 << line;
                    }
                },
            );
            [all, rest]
        };
        let after = reading.shares(count(&reading.targets)[1]);
        let steps = count(&self.next).map(|lines| self.next.shares(lines)[1]);
        let before = reading.shares(Watch::rest(reading, &BTreeSet::new()));
        self.outcome = Outcome { before, after, steps };
        let limits = &input.settings.limits;
        let hidden = |[body, route]: [f32; 2]| body > limits.body[0] && route > limits.route[0];
        self.stuck.remove(&Stuck::Ground);
        self.stuck.remove(&Stuck::Walls);
        self.stuck.remove(&Stuck::Remains);
        if cone.is_some() {
            // What it leaves in the way is told part by part.
        } else if self.room.is_some() {
            if hidden(after) {
                self.stuck.insert(Stuck::Walls, None);
            }
        } else if hidden(reading.shares(reading.ground)) {
            self.stuck.insert(Stuck::Ground, None);
        }
        let explained = !self.stuck.is_empty() || self.watch.is_waiting();
        if hidden(after) && !explained {
            self.stuck.insert(Stuck::Remains, None);
        }
    }
}

/// Whether a part still shows where a line goes through it.
fn shows(
    plan: &BTreeMap<usize, (Fate, Reason)>,
    remains: &BTreeMap<usize, Vec<OrientedBox>>,
    part: usize,
    [a, b]: [Vec3; 2],
) -> bool {
    match plan.get(&part).map(|(fate, _)| *fate) {
        None => true,
        Some(Fate::Gone) => false,
        Some(Fate::Opened) => {
            let left = remains.get(&part).into_iter().flatten();
            left.into_iter().any(|piece| piece.crossing(a, b, 0.0).is_some())
        }
        Some(Fate::Cut(level)) => a.y.min(b.y) < level,
    }
}
