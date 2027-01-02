//! Lets the camera look over what stays in its way when it comes close.
//!
//! Buildings in front of the figure give way whatever the zoom, see `verdict`. What stays is what
//! has to: the walls of the room, the stair above, the bridge overhead. From the chosen framing
//! one looks over them. A camera that came closer looks lower, and may end up behind a wall or
//! inside a beam. It then keeps looking down from higher up, never higher than the framing does.
//! It does not come any closer than asked for, and nothing more is taken away.
//!
//! The answer only moves the camera. What gives way is decided from the view that was asked for,
//! so the two can never push one another back and forth.

use bevy::prelude::*;
use strate_core::geometry::{Bounds, OrientedBox};

use crate::LogicalWorld;
use crate::azimuth::Azimuth;
use crate::camera::{self, AIM_HEIGHT, Look, ROOM, Tracking, ViewMode, near_plane, player_view};
use crate::glide::Glide;
use crate::measure::Costs;
use crate::occlusion::{Bulk, Masking, OcclusionSettings, bulk};
use crate::region::Region;
use crate::reveal::{self, Reveal};
use crate::schedule::Phase;
use crate::verdict::{Masses, Scene, Verdict, VerdictSettings, Verdicts};
use crate::zoom::Viewpoint;

/// What is this close to the line from the body to the camera hides it, in meters.
const WIDTH: f32 = 0.1;
/// Start of that line, away from the body, in meters.
const BODY: f32 = 0.4;
/// Heights of the body to keep in sight. A wall right next to it may leave the head alone.
const SHOWN: [f32; 2] = [AIM_HEIGHT, 1.6];
/// Being inside something is as bad as not seeing the body at all, and no worse: the camera would
/// otherwise leave a wall for the other side of a ceiling.
const INSIDE: usize = SHOWN.len();
/// Pitches tried one after the other, in degrees.
const TRY: f32 = 2.0;
/// How often the last one is halved to find where the way becomes clear.
const HALVED: usize = 5;
/// Seconds that the camera takes to rise, and to come down.
const RISE: f32 = 0.45;
const FALL: f32 = 0.9;
/// Seconds that it stays up once the way is clear. A few steps along a colonnade would rock it.
const HOLD: f32 = 0.5;
/// The camera is there once it is this close, in degrees.
const ARRIVED: f32 = 0.005;

/// A solid that is still in view.
struct Left {
    shape: OrientedBox,
    cut: Option<Verdict>,
    /// Whether it hides the figure when it stands in front of it. One sees around a post.
    hides: bool,
}

/// What stands around the line of sight, after every mass that gives way has left.
pub struct Surroundings<'a> {
    scene: &'a Scene<'a>,
    left: Vec<Left>,
    body: [Vec3; SHOWN.len()],
}

impl<'a> Surroundings<'a> {
    /// Everything between a point on the ground and the places where the camera may go.
    pub fn of(scene: &'a Scene<'a>, verdicts: &Verdicts, feet: Vec3, eyes: [Vec3; 2]) -> Self {
        let body = SHOWN.map(|height| feet + Vec3::Y * height);
        let masses = scene.masses;
        let [min, max] = [Vec3::min, Vec3::max].map(|f| eyes.into_iter().chain(body).fold(feet, f));
        let mut left = Vec::new();
        masses.structure.solids().for_each_near(&Bounds { min, max }, ROOM, |solid| {
            let cut = verdicts.get(&solid.part).copied();
            if cut.is_some_and(|cut| cut.is_gone()) {
                return;
            }
            let hides = bulk(&solid.shape) == Bulk::Massive;
            left.push(Left { shape: solid.shape, cut, hides });
        });
        Self { scene, left, body }
    }

    /// How bad a place for the camera is: points of the body that it does not see, or worse when
    /// it is inside something.
    fn trouble(&self, eye: Vec3) -> usize {
        let from = self.body.map(|at| at + (eye - at).normalize_or_zero() * BODY);
        let up_to = |left: &Left, at: Vec3| {
            left.cut.map_or(f32::INFINITY, |cut| self.scene.kept(cut, Vec2::new(at.x, at.z)))
        };
        let lens = near_plane(self.body[0], eye);
        let mut hidden = [false; SHOWN.len()];
        for left in &self.left {
            if left.shape.meets_segment(lens, lens, ROOM) && lens.y < up_to(left, lens) + ROOM {
                return INSIDE;
            }
            for (hidden, from) in hidden.iter_mut().zip(from).filter(|_| left.hides) {
                if !*hidden && let Some([start, _]) = left.shape.crossing(from, eye, WIDTH) {
                    // The line only rises on its way to the camera.
                    let at = from.lerp(eye, start);
                    *hidden = at.y < up_to(left, at) + WIDTH;
                }
            }
        }
        hidden.into_iter().filter(|hidden| *hidden).count()
    }

    /// The lowest pitch, between two, from which the way is clear, or as clear as it gets.
    pub fn pitch(&self, [low, high]: [f32; 2], eye: impl Fn(f32) -> Vec3) -> f32 {
        let trouble = |pitch: f32| self.trouble(eye(pitch));
        let mut least = (trouble(low), low);
        let mut former = low;
        while least.0 > 0 && former < high {
            let next = (former + TRY).min(high);
            let found = trouble(next);
            if found < least.0 {
                let (mut below, mut above) = (former, next);
                for _ in 0..HALVED {
                    let middle = below.midpoint(above);
                    if trouble(middle) <= found { above = middle } else { below = middle }
                }
                least = (found, above);
            }
            former = next;
        }
        least.1
    }
}

/// Where the camera should be.
#[derive(Clone, Copy)]
struct Needed {
    pitch: f32,
    /// Whether it sees less from where it is. What a lower view leaves in place, such as a ceiling,
    /// may well hide the figure from a higher one.
    leave: bool,
}

/// Pitch below which the camera does not go in this frame.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub struct Clearance {
    floor: Glide,
    /// Where it heads for, and seconds since less would do.
    held: f32,
    waited: f32,
    /// Pitch that the zoom asked for.
    asked: f32,
    /// Whether it was just taken from a view seen earlier, which is no jump.
    resumed: bool,
}

impl Clearance {
    /// Goes on from a view seen earlier.
    pub fn resuming([at, speed, held, waited, asked]: [f32; 5]) -> Self {
        Self { floor: Glide::resuming([at, speed]), held, waited, asked, resumed: true }
    }

    /// Everything the next frame depends on.
    pub fn state(&self) -> [f32; 5] {
        let [at, speed] = self.floor.state();
        [at, speed, self.held, self.waited, self.asked]
    }

    /// How much further down than asked for the camera looks, in degrees.
    pub fn lift(&self) -> f32 {
        self.floor.at - self.asked
    }

    /// Keeps the lift of the last frame, within what the zoom now leaves room for.
    fn hold(&mut self, asked: f32, highest: f32) {
        let pitch = (asked + self.lift()).clamp(asked, highest.max(asked));
        *self = Self { asked, floor: Glide::resting(pitch), held: pitch, ..default() };
    }

    /// One frame later, for a view that asks for a pitch and would need another one. The highest one
    /// is that of the framing.
    fn follow(&mut self, asked: f32, needed: Needed, highest: f32, cut: bool, seconds: f32) {
        let Needed { pitch: needed, leave } = needed;
        let raised = self.floor.at > self.asked;
        let cut = cut && !std::mem::take(&mut self.resumed);
        self.asked = asked;
        let needed = needed.max(asked);
        if cut || (!raised && needed == asked) {
            *self = Self { asked, floor: Glide::resting(needed), held: needed, ..default() };
            return;
        }
        self.waited = if needed >= self.held { 0.0 } else { self.waited + seconds };
        if needed >= self.held || self.waited > HOLD || leave {
            self.held = needed;
        }
        let hurries = leave || self.held > self.floor.at;
        self.floor.toward(self.held, if hurries { RISE } else { FALL }, ARRIVED, seconds);
        // Zooming out may well be faster.
        let within = self.floor.at.clamp(asked, highest.max(asked));
        if within != self.floor.at {
            self.floor = Glide::resting(within);
        }
    }
}

pub fn plugin(app: &mut App) {
    app.init_resource::<Clearance>().add_systems(
        Update,
        clear.after(reveal::update).before(camera::frame).before(Phase::Occlude),
    );
}

pub fn clear(
    time: Res<Time>,
    (world, masses, reveal): (Res<LogicalWorld>, Res<Masses>, Res<Reveal>),
    (rules, masking, region): (Res<VerdictSettings>, Res<OcclusionSettings>, Res<Region>),
    mode: Res<ViewMode>,
    viewpoint: Viewpoint,
    (azimuth, tracking): (Res<Azimuth>, Res<Tracking>),
    mut clearance: ResMut<Clearance>,
    mut costs: ResMut<Costs>,
) {
    if *mode != ViewMode::Player {
        return;
    }
    let start = std::time::Instant::now();
    let (curve, offset) = (viewpoint.curve(), viewpoint.zoom().offset());
    let Look { lens, .. } = curve.at(offset);
    let highest = curve.at(0.0).lens.pitch;
    let mut needed = Needed { pitch: lens.pitch, leave: false };
    // The other modes keep the buildings, for comparison. There is no better place among them.
    if lens.pitch < highest
        && masking.masking() == Masking::Hybrid
        && let Some(feet) = tracking.point()
        && let Some((scene, _)) = reveal.scene(&world, &masses, *rules, &curve)
    {
        let eye = |pitch: f32| {
            let look = curve.lifted(offset, pitch - lens.pitch);
            player_view(feet, look, azimuth.degrees()).translation
        };
        let range = [lens.pitch, highest];
        let around = Surroundings::of(&scene, reveal.verdicts(), feet, range.map(eye));
        needed.pitch = around.pitch(range, eye);
        let raised = lens.pitch + clearance.lift();
        needed.leave = raised > needed.pitch + ARRIVED
            && around.trouble(eye(raised.min(highest))) > around.trouble(eye(needed.pitch));
    }
    let mut next = *clearance;
    let cut = region.is_cut() || mode.is_changed();
    if masking.masking().treatment().is_some() && !cut {
        // These treatments never move the camera. It stays where a switch from the hybrid view
        // found it, and only comes down with a zoom.
        next.hold(lens.pitch, highest);
        clearance.set_if_neq(next);
        return;
    }
    next.follow(lens.pitch, needed, highest, cut, time.delta_secs());
    clearance.set_if_neq(next);
    costs.clearance = start.elapsed();
}

#[cfg(test)]
mod tests {
    use super::*;

    const FRAME: f32 = 1.0 / 60.0;

    fn to(pitch: f32) -> Needed {
        Needed { pitch, leave: false }
    }

    #[test]
    fn a_clear_way_leaves_the_view_alone() {
        let mut clearance = Clearance::default();
        clearance.follow(40.0, to(40.0), 40.0, true, FRAME);
        for i in 0..=100 {
            let asked = 40.0 - 0.28 * i as f32;
            clearance.follow(asked, to(asked), 40.0, false, FRAME);
            assert_eq!(clearance.lift(), 0.0);
        }
    }

    /// The camera stays where the way ends while the zoom goes on, then goes on itself.
    #[test]
    fn a_zoom_goes_on_while_the_pitch_stays_above_a_wall() {
        let mut clearance = Clearance::resuming([40.0, 0.0, 40.0, 0.0, 40.0]);
        let mut last = 40.0;
        for i in 0..200 {
            let asked = (40.0 - 0.5 * i as f32).max(12.0);
            clearance.follow(asked, to(asked.max(30.0)), 40.0, false, FRAME);
            let pitch = asked + clearance.lift();
            assert!((30.0..=last).contains(&pitch), "{pitch} after {last}");
            last = pitch;
        }
        assert_eq!(last, 30.0);
        // Back to the framing: exactly there, although the camera was still held up.
        for asked in [20.0, 30.0, 38.0, 40.0] {
            clearance.follow(asked, to(asked), 40.0, false, FRAME);
        }
        assert_eq!(clearance.lift(), 0.0);
    }

    #[test]
    fn it_rises_and_comes_down_once_without_rocking() {
        let mut clearance = Clearance::resuming([12.0, 0.0, 12.0, 0.0, 12.0]);
        let mut pitches = Vec::new();
        for i in 0..400 {
            // Pillars, one after the other.
            let needed = if i < 150 && i % 25 < 10 { 28.0 } else { 12.0 };
            clearance.follow(12.0, to(needed), 40.0, false, FRAME);
            pitches.push(clearance.lift());
        }
        let turns = pitches.windows(3).filter(|w| (w[1] - w[0]) * (w[2] - w[1]) < 0.0).count();
        assert!(turns <= 1, "{turns}");
        assert!(pitches.iter().all(|lift| (0.0..=16.0).contains(lift)));
        assert_eq!(pitches.last(), Some(&0.0));
        let fastest = pitches.windows(2).map(|w| (w[1] - w[0]).abs() / FRAME).fold(0.0, f32::max);
        assert!(fastest < 90.0, "{fastest} degrees per second");
    }

    /// A ceiling that the lower view left in place is between the raised camera and the figure.
    #[test]
    fn it_does_not_wait_where_it_sees_less() {
        let left = [false, true].map(|leave| {
            let mut clearance = Clearance::resuming([30.0, 0.0, 30.0, 0.0, 12.0]);
            let needed = Needed { pitch: 12.0, leave };
            (0..24).for_each(|_| clearance.follow(12.0, needed, 40.0, false, FRAME));
            clearance.lift()
        });
        assert!(left[0] == 18.0 && left[1] < 6.0, "{left:?}");
    }

    #[test]
    fn it_does_not_depend_on_the_frame_rate() {
        let ends = [30, 60, 240].map(|rate| {
            let mut clearance = Clearance::resuming([12.0, 0.0, 12.0, 0.0, 12.0]);
            for i in 0..rate * 6 / 5 {
                let needed = if i < rate / 5 { 30.0 } else { 12.0 };
                clearance.follow(12.0, to(needed), 40.0, false, 1.0 / rate as f32);
            }
            clearance.lift()
        });
        assert!(ends.iter().all(|e| (e - ends[0]).abs() < 0.6), "{ends:?}");
    }
}
