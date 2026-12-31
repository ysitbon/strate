//! Plays a defect report again: the same world, the same settings, then the same walk, one
//! recorded frame at a time.
//!
//! A replay checks itself. It tells how far the figure strayed from the recorded walk, and
//! whether the view and the masses that give way are the ones of the report.

use std::time::Duration;

use bevy::prelude::*;
use bevy::time::TimeUpdateStrategy;

use crate::LogicalWorld;
use crate::azimuth::Azimuth;
use crate::camera::Tracking;
use crate::clearance::Clearance;
use crate::cutaway::Cutaway;
use crate::edits::Notice;
use crate::explorer::{Autopilot, Explorer, Intent};
use crate::occlusion::OcclusionSettings;
use crate::region::Region;
use crate::report::{Expected, Report, masses_digest, world_digest};
use crate::reveal::Reveal;
use crate::schedule::Phase;
use crate::trail::Moment;
use crate::tuning;
use crate::zoom::Zoom;

/// Two views closer than this are the same, in meters. A tenth of a pixel.
const SAME: f32 = 2e-3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stage {
    /// Waits for a frame that takes no time, to start from exactly the recorded state.
    Hold,
    /// Plays the step with this number.
    Step(usize),
    Done,
}

/// What a replay found.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Outcome {
    /// Largest distance from the recorded walk, in meters.
    pub drift: f32,
    /// Distance between both cameras, in meters.
    pub eye: f32,
    pub same_world: bool,
    pub same_masses: bool,
}

impl Outcome {
    pub fn is_faithful(&self) -> bool {
        self.drift < SAME && self.eye < SAME && self.same_world && self.same_masses
    }
}

impl std::fmt::Display for Outcome {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if self.is_faithful() {
            return write!(f, "same world, walk, view, and masses as in the report");
        }
        let differs = |same: bool| if same { "same" } else { "different" };
        write!(
            f,
            "not the reported view: {} world, {} masses, walk {:.3} m apart, camera {:.3} m apart",
            differs(self.same_world),
            differs(self.same_masses),
            self.drift,
            self.eye,
        )
    }
}

#[derive(Resource)]
pub struct Replay {
    start: Moment,
    steps: Vec<Moment>,
    expected: Expected,
    stage: Stage,
    drift: f32,
    outcome: Option<Outcome>,
    /// Gives the controls to the player at the end. A study keeps them instead.
    hand_over: bool,
}

impl Replay {
    pub fn is_done(&self) -> bool {
        self.stage == Stage::Done
    }

    pub fn outcome(&self) -> Option<Outcome> {
        self.outcome
    }

    /// Goes back to the start, for another pass.
    pub fn rewind(&mut self) {
        (self.stage, self.drift, self.outcome) = (Stage::Hold, 0.0, None);
    }

    /// Frames of the recorded walk.
    pub fn len(&self) -> usize {
        self.steps.len()
    }

    /// Step being played in this frame.
    pub fn playing(&self) -> Option<usize> {
        if let Stage::Step(i) = self.stage { Some(i) } else { None }
    }
}

/// Puts the reported state in place of the defaults. To be added after every other plugin.
pub fn plugin(report: Report, hand_over: bool) -> impl Fn(&mut App) {
    move |app| {
        let setting = &report.setting;
        app.insert_resource(setting.mode)
            .insert_resource(setting.orbit)
            .insert_resource(setting.azimuth)
            .insert_resource(setting.zoom)
            .insert_resource(OcclusionSettings::starting_with(setting.masking))
            .insert_resource(setting.display)
            .insert_resource(setting.paint)
            .insert_resource(Cutaway { on: setting.cutaway })
            .insert_resource(Autopilot)
            .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::ZERO));
        tuning::restore(&mut app.world_mut().commands(), &setting.dials);
        app.world_mut().flush();
        // The end is the last step, unless the figure rested for so long that the walk stopped
        // being recorded. Both views are then the same.
        app.insert_resource(Replay {
            start: report.start,
            steps: report.steps.iter().copied().collect(),
            expected: report.expected,
            stage: Stage::Hold,
            drift: 0.0,
            outcome: None,
            hand_over,
        })
        .add_systems(
            Update,
            (drive.in_set(Phase::Edit), check.after(Phase::Occlude))
                .run_if(|replay: Res<Replay>| !replay.is_done()),
        );
    }
}

/// Sets the pose at the start, then asks for each recorded step.
pub fn drive(
    time: Res<Time>,
    replay: Res<Replay>,
    mut strategy: ResMut<TimeUpdateStrategy>,
    mut intent: ResMut<Intent>,
    (mut tracking, mut azimuth): (ResMut<Tracking>, ResMut<Azimuth>),
    (mut zoom, mut clearance): (ResMut<Zoom>, ResMut<Clearance>),
    mut region: ResMut<Region>,
    mut explorer: Single<&mut Explorer>,
) {
    // The duration of a frame is chosen during the one before.
    let next = |i: usize, steps: &[Moment]| steps.get(i).map_or(Duration::ZERO, |s| s.delta);
    match replay.stage {
        Stage::Hold => {
            *strategy = TimeUpdateStrategy::ManualDuration(Duration::ZERO);
            intent.direction = Vec2::ZERO;
            if !time.delta().is_zero() {
                return;
            }
            let start = replay.start;
            (explorer.footing, explorer.heading) = (start.footing, start.heading);
            tracking.resume(start.tracked);
            azimuth.set_if_neq(start.azimuth);
            zoom.set_if_neq(start.zoom);
            *clearance = Clearance::resuming(start.clearance.state());
            region.forget();
            *strategy = TimeUpdateStrategy::ManualDuration(next(0, &replay.steps));
        }
        Stage::Step(i) => {
            let step = replay.steps[i];
            (intent.direction, intent.slow) = (step.direction, step.slow);
            azimuth.set_if_neq(step.azimuth);
            zoom.set_if_neq(step.zoom);
            *strategy = TimeUpdateStrategy::ManualDuration(next(i + 1, &replay.steps));
        }
        Stage::Done => {}
    }
}

/// Compares each frame with the recorded one, and the last view with the reported one.
fn check(
    mut commands: Commands,
    time: Res<Time>,
    world: Res<LogicalWorld>,
    reveal: Res<Reveal>,
    explorer: Single<&Explorer>,
    camera: Single<&Transform, With<Camera3d>>,
    mut replay: ResMut<Replay>,
    mut intent: ResMut<Intent>,
    mut strategy: ResMut<TimeUpdateStrategy>,
    mut notice: ResMut<Notice>,
) {
    let next = match replay.stage {
        Stage::Hold if !time.delta().is_zero() => return,
        Stage::Hold => 0,
        Stage::Step(i) => {
            let apart = explorer.footing.position.distance(replay.steps[i].footing.position);
            replay.drift = replay.drift.max(apart);
            i + 1
        }
        Stage::Done => return,
    };
    if next < replay.steps.len() {
        replay.stage = Stage::Step(next);
        return;
    }
    let outcome = Outcome {
        drift: replay.drift,
        eye: camera.translation.distance(replay.expected.eye),
        same_world: world_digest(&world.0) == replay.expected.world,
        same_masses: masses_digest(reveal.verdicts()) == replay.expected.masses,
    };
    (replay.stage, replay.outcome) = (Stage::Done, Some(outcome));
    intent.direction = Vec2::ZERO;
    if replay.hand_over {
        info!("replay: {outcome}");
        notice.0 = format!("replay: {outcome}");
        *strategy = TimeUpdateStrategy::Automatic;
        commands.remove_resource::<Autopilot>();
    }
}
