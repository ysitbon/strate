//! Runs the shared policy once per frame, then the treatment in use.

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::time::Instant;

use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use district_demo::BODY;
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
use crate::region::{Ease, Region, Timing};
use crate::reveal::{self, Shown, Slot};
use crate::schedule::Phase;
use crate::study::blocks::{BlockId, Blocks, Obstacle};
use crate::study::controls;
use crate::study::radial::{Radial, TORSO};
use crate::study::section::{Fate, Room};
use crate::study::sightlines::{Mask, Reading, Targets};
use crate::study::table::Table;
use crate::study::watch::{Limits, Stuck, Treatment, Watch};
use crate::transition::Stand;
use crate::verdict::{Masses, Reason};

/// The camera or the figure moves this far before it looks again, in meters.
const STRIDE: f32 = 0.05;
/// A room just left only opens again after this many meters. Pausing on a threshold or turning
/// back on a landing changes nothing.
const TURN_BACK: f32 = 0.5;
/// A blocker that opens this much on a line of sight no longer hides what is behind it.
const CLEAR: f32 = 0.5;
/// A camera this close to the inside of a face is in the solid, in meters.
const INSIDE: f32 = 0.1;

/// Starting values of the trial. The treatments share everything but the last two.
#[derive(Resource, Clone, Copy, Debug, PartialEq)]
pub struct StudySettings {
    pub limits: Limits,
    /// Walk within which the ground has to stay readable, in meters.
    pub reach: f32,
    /// Pace of buildings that leave, and of storeys that open.
    pub timing: Timing,
    /// Radii of the opening of treatment B, in meters: fully clear, then untouched.
    pub radii: [f32; 2],
    /// Pace of that opening.
    pub opening: Timing,
}

impl Default for StudySettings {
    fn default() -> Self {
        Self {
            limits: Limits::default(),
            reach: 7.0,
            timing: Timing { fade_out: 0.25, fade_in: 0.35, return_delay: 0.0 },
            radii: [4.0, 7.0],
            opening: Timing { fade_out: 0.2, fade_in: 0.35, return_delay: 0.0 },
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
    /// The opening leaves the figure hidden behind a confirmed blocker.
    pub missed: bool,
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
    /// Camera and feet of the last look.
    looked: Option<[Vec3; 2]>,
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
    /// Parts that the opening may go through.
    open: HashSet<PartId>,
    opening: Ease,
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

    /// Whether the opening may go through a part.
    pub fn opens(&self, part: PartId) -> bool {
        self.open.contains(&part)
    }

    #[cfg(test)]
    pub fn is_settled(&self) -> bool {
        self.table.is_settled() && (self.opening.is_open() || self.opening.is_closed())
    }

    pub fn shown(&self) -> impl Iterator<Item = Shown> + '_ {
        self.table.shown()
    }

    /// The opening of treatment B, closed most of the time.
    pub fn radial(&self) -> Option<Radial> {
        let Some(Treatment::Reveal(variant)) = self.treatment else { return None };
        let weight = self.opening.weight();
        (weight > 0.0).then_some(Radial { variant, torso: self.torso, radii: self.radii, weight })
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
    let moved = study.looked.is_none_or(|[e, f]| e.distance(eye).max(f.distance(feet)) > STRIDE);
    let look = cut || changed || moved || input.world.is_changed() || input.settings.is_changed();
    if look {
        study.looked = Some([eye, feet]);
        study.look(&input, eye);
    }
    let weighed = look || study.watch.is_waiting();
    if weighed {
        study.watch.follow(&input.settings.limits, &study.reading, seconds, cut);
    }
    let decided = look || switched || (weighed && study.watch.is_changing());
    if decided {
        study.decide(&input, treatment);
    }
    // A switch compares two treatments of one moment, so it shows the other one at once.
    let now = cut || switched;
    if rebuilt {
        for (_, mut slot) in &mut sections {
            slot.set_if_neq(Slot::default());
        }
        (study.table, study.plan) = default();
    }
    study.carry_out(&input, now, feet.y, &mut sections);
    study.table.advance(&input.settings.timing, if now { 0.0 } else { seconds });
    let wanted = matches!(treatment, Treatment::Reveal(_)) && study.watch.is_severe();
    if now {
        study.opening = if wanted { Ease::OPEN } else { Ease::default() };
    } else {
        study.opening.advance(wanted, &input.settings.opening, seconds);
    }
    if study.opening.is_closed() {
        study.open.clear();
    }
    if study.table.is_loose() {
        study.table.tidy(sections.iter_mut().map(|(_, slot)| slot));
    }
    if decided {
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
    }

    /// Chooses what every part does, and what the opening goes through.
    fn decide(&mut self, input: &Input, treatment: Treatment) {
        let Input { masses, blocks, .. } = input;
        let level = self.reading.targets.lowest();
        let removal = treatment == Treatment::Removal;
        let far: BTreeSet<BlockId> = self.watch.far().collect();
        let near: BTreeSet<BlockId> = self.watch.blockers().collect();
        let wanted: BTreeSet<BlockId> =
            far.iter().copied().chain(near.iter().copied().filter(|_| removal)).collect();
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
        if let Treatment::Reveal(_) = treatment {
            let carriers = blocks.carriers(masses, &self.kept);
            let ids = masses.assembly.parts();
            if self.watch.is_severe() {
                let parts = near.iter().flat_map(|id| &blocks.get(*id).parts);
                let may = parts.filter(|i| !self.kept.contains(i) && !carriers.contains(i));
                self.open = may.map(|i| ids[*i]).collect();
            } else {
                // While it closes, only what is still in the way keeps its opening.
                let blocked = &self.reading.blocks;
                self.open.retain(|part| {
                    let block = masses.assembly.index(*part).and_then(|i| blocks.building(i));
                    block.is_some_and(|block| blocked.contains_key(&block))
                });
            }
        } else {
            self.open.clear();
        }
        self.proposed = plan;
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
        let opening = match self.treatment {
            Some(Treatment::Reveal(variant)) if self.watch.is_severe() => {
                Some(Radial { variant, torso: self.torso, radii: self.radii, weight: 1.0 })
            }
            _ => None,
        };
        let ids = masses.assembly.parts();
        let near: BTreeSet<BlockId> = self.watch.blockers().collect();
        let (mut rest, mut closed): (Mask, Mask) = (0, 0);
        reading.targets.cross(
            masses,
            eye,
            |i| blocks.hides(i),
            |i, line, [inner, outer]| {
                let drawn = match self.plan.get(&i).map(|(fate, _)| *fate) {
                    None => true,
                    Some(Fate::Gone | Fate::Opened) => false,
                    Some(Fate::Cut(level)) => inner.y.min(outer.y) < level,
                };
                // A camera inside a solid sees none of its faces.
                if outer.distance(eye) < INSIDE {
                    return;
                }
                // A solid is seen by the face that the camera looks at, the last one on the way
                // out. Its far side does not show.
                let open = opening.is_some_and(|radial| {
                    self.open.contains(&ids[i]) && radial.opening(eye, outer) > CLEAR
                });
                if drawn && !open {
                    rest |= 1 << line;
                    if blocks.building(i).is_some_and(|b| near.contains(&b)) {
                        closed |= 1 << line;
                    }
                }
            },
        );
        let after = reading.shares(rest);
        self.outcome = Outcome {
            before: reading.shares(Watch::rest(reading, &BTreeSet::new())),
            after,
            missed: opening.is_some() && reading.shares(closed)[0] > CLEAR,
        };
        let limits = &input.settings.limits;
        let hidden = |[body, route]: [f32; 2]| body > limits.body[0] && route > limits.route[0];
        self.stuck.remove(&Stuck::Ground);
        self.stuck.remove(&Stuck::Walls);
        self.stuck.remove(&Stuck::Remains);
        if self.room.is_some() {
            if hidden(after) {
                self.stuck.insert(Stuck::Walls, None);
            }
        } else if hidden(reading.shares(reading.ground)) {
            self.stuck.insert(Stuck::Ground, None);
        }
        let explained = !self.stuck.is_empty() || self.outcome.missed || self.watch.is_waiting();
        if hidden(after) && !explained {
            self.stuck.insert(Stuck::Remains, None);
        }
    }
}
