//! Remembers the last seconds of the walk, so that a defect can be replayed with its approach.
//!
//! This is the only diagnostic that runs during normal play. It copies one small record into a
//! ring, never allocates after launch, and stops while the figure rests.

use std::collections::VecDeque;
use std::time::Duration;

use bevy::prelude::*;
use strate_core::surface::Footing;

use crate::LogicalWorld;
use crate::azimuth::Azimuth;
use crate::camera::{Tracking, ViewMode};
use crate::clearance::{self, Clearance};
use crate::explorer::{Explorer, Intent};
use crate::schedule::Phase;
use crate::tuning::Settings;
use crate::zoom::Zoom;

/// Longest approach kept.
const KEPT: Duration = Duration::from_secs(12);
/// Upper bound on the records, whatever the frame rate.
const RECORDS: usize = 3000;
/// Every transition ends within this time. What follows at rest changes nothing.
const REST: Duration = Duration::from_secs(2);
/// A longer move within one frame is a jump, not a walk.
const JUMP: f32 = 2.0;

/// One frame: what was asked for, and where it led.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Moment {
    pub delta: Duration,
    pub direction: Vec2,
    pub slow: bool,
    pub footing: Footing,
    pub heading: Vec2,
    /// Point framed by the camera, which lags behind the figure.
    pub tracked: Vec3,
    /// Side of the camera, which may turn while the figure rests.
    pub azimuth: Azimuth,
    /// How close it is, and what keeps it above an obstacle.
    pub zoom: Zoom,
    pub clearance: Clearance,
}

/// A walk that can be played again from its first moment.
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct Trail {
    /// Where the walk starts. Its time and direction are not replayed.
    pub start: Option<Moment>,
    pub steps: VecDeque<Moment>,
    length: Duration,
    rest: Duration,
}

impl Trail {
    /// Adds a frame. `fresh` starts over, because what came before can no longer lead here.
    pub fn push(&mut self, now: Moment, fresh: bool) {
        let last = self.steps.back().or(self.start.as_ref()).copied();
        let from = last.map(|last| last.footing.position);
        if fresh || from.is_none_or(|from| from.distance(now.footing.position) > JUMP) {
            self.steps.clear();
            (self.length, self.rest) = (Duration::ZERO, Duration::ZERO);
            self.start = Some(now);
            return;
        }
        let same = |l: Moment| {
            l.footing == now.footing && {
                let views = |m: Moment| (m.azimuth, m.zoom, m.clearance);
                views(l) == views(now)
            }
        };
        let still = now.direction == Vec2::ZERO && last.is_some_and(same);
        self.rest = if still { self.rest + now.delta } else { Duration::ZERO };
        if self.rest > REST {
            return;
        }
        self.length += now.delta;
        self.steps.push_back(now);
        while self.length > KEPT || self.steps.len() > RECORDS {
            let Some(oldest) = self.steps.pop_front() else { break };
            self.length -= oldest.delta;
            self.start = Some(oldest);
        }
    }
}

pub fn plugin(app: &mut App) {
    // One record more than the limit, held for a moment before the oldest one leaves.
    app.insert_resource(Trail { steps: VecDeque::with_capacity(RECORDS + 1), ..default() })
        .add_systems(Update, follow.after(Phase::Camera).after(clearance::clear));
}

/// The walk as it stands this frame.
pub fn moment(
    time: &Time,
    intent: &Intent,
    explorer: &Explorer,
    tracking: &Tracking,
    (azimuth, zoom, clearance): (Azimuth, Zoom, Clearance),
) -> Moment {
    Moment {
        delta: time.delta(),
        direction: intent.direction,
        slow: intent.slow,
        footing: explorer.footing,
        heading: explorer.heading,
        tracked: tracking.point().unwrap_or(explorer.footing.position),
        azimuth,
        zoom,
        clearance,
    }
}

pub fn follow(
    time: Res<Time>,
    intent: Res<Intent>,
    explorer: Single<&Explorer>,
    tracking: Res<Tracking>,
    (azimuth, zoom, clearance): (Res<Azimuth>, Res<Zoom>, Res<Clearance>),
    world: Res<LogicalWorld>,
    mode: Res<ViewMode>,
    settings: Settings,
    mut trail: ResMut<Trail>,
) {
    let fresh = world.is_changed() || mode.is_changed() || settings.changed();
    let view = (*azimuth, *zoom, *clearance);
    trail.push(moment(&time, &intent, &explorer, &tracking, view), fresh);
}

#[cfg(test)]
mod tests {
    use strate_core::id::SurfaceId;

    use super::*;

    fn at(x: f32, direction: Vec2, millis: u64) -> Moment {
        let position = Vec3::X * x;
        Moment {
            delta: Duration::from_millis(millis),
            direction,
            slow: false,
            footing: Footing { surface: SurfaceId::from_name("floor"), position },
            heading: Vec2::X,
            tracked: position,
            azimuth: Azimuth::default(),
            zoom: Zoom::default(),
            clearance: Clearance::default(),
        }
    }

    #[test]
    fn a_long_walk_keeps_its_last_seconds_and_a_start_that_leads_to_them() {
        let mut trail = Trail::default();
        for i in 0..5000 {
            trail.push(at(i as f32 * 0.04, Vec2::X, 10), false);
        }
        assert_eq!(trail.steps.len(), 1200);
        assert!((trail.start.unwrap().footing.position.x - 3799.0 * 0.04).abs() < 1e-3);
        assert_eq!(trail.steps.back(), Some(&at(4999.0 * 0.04, Vec2::X, 10)));
        let fast = (0..9000).map(|i| at(i as f32 * 1e-3, Vec2::X, 1));
        fast.for_each(|now| trail.push(now, false));
        assert_eq!(trail.steps.len(), RECORDS);
    }

    #[test]
    fn standing_still_never_pushes_the_approach_out() {
        let mut trail = Trail::default();
        for i in 0..100 {
            trail.push(at(i as f32 * 0.04, Vec2::X, 10), false);
        }
        let end = at(99.0 * 0.04, Vec2::ZERO, 10);
        (0..10_000).for_each(|_| trail.push(end, false));
        assert_eq!(trail.start, Some(at(0.0, Vec2::X, 10)));
        assert_eq!(trail.steps.len(), 99 + 200, "two seconds of rest");
        trail.push(at(4.0, Vec2::X, 10), false);
        assert_eq!(trail.steps.len(), 300, "walking on is recorded again");
    }

    #[test]
    fn moving_the_view_at_rest_is_recorded() {
        let mut trail = Trail::default();
        let rest = at(0.0, Vec2::ZERO, 10);
        (0..1000).for_each(|_| trail.push(rest, false));
        assert_eq!(trail.steps.len(), 200);
        for i in 1..=100 {
            trail.push(Moment { azimuth: rest.azimuth.at(45.0 + i as f32), ..rest }, false);
        }
        assert_eq!(trail.steps.len(), 300);
        assert_eq!(trail.steps.back().unwrap().azimuth.degrees(), 145.0);
        let turned = *trail.steps.back().unwrap();
        for i in 1..=100 {
            trail.push(Moment { zoom: rest.zoom.at(i as f32 * -0.01), ..turned }, false);
        }
        assert_eq!(trail.steps.len(), 400);
        assert_eq!(trail.steps.back().unwrap().zoom.offset(), -1.0);
    }

    #[test]
    fn a_jump_or_an_edit_starts_over() {
        let mut trail = Trail::default();
        for x in [0.0, 0.1, 0.2, 9.0, 9.1] {
            trail.push(at(x, Vec2::X, 10), false);
        }
        assert_eq!((trail.start, trail.steps.len()), (Some(at(9.0, Vec2::X, 10)), 1));
        trail.push(at(9.2, Vec2::X, 10), true);
        assert_eq!((trail.start, trail.steps.len()), (Some(at(9.2, Vec2::X, 10)), 0));
    }
}
