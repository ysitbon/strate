//! How close the player camera is, and what its distance does to the view.
//!
//! One number says it all: the *offset*, the natural logarithm of the distance over the one of the
//! chosen framing. At zero the view is exactly that framing. Equal steps of the offset look alike
//! at any distance. [`Curve`] turns it into a distance, a pitch, and a place for the figure on
//! screen, so these can never drift apart. It is a plain function, and so is the motion.

use bevy::ecs::system::SystemParam;
use bevy::input::mouse::{AccumulatedMouseScroll, MouseScrollUnit};
use bevy::prelude::*;

use crate::azimuth::let_go;
use crate::camera::{Framing, Lens, Look, ViewMode, choose_framing};
use crate::explorer::Autopilot;
use crate::glide::Glide;
use crate::schedule::Phase;

/// Distances in meters, and how far the camera looks down from each, in degrees. The P1 framing is
/// one of them.
const REFERENCE: [[f32; 2]; 6] =
    [[6.0, 12.0], [10.0, 20.0], [18.0, 30.0], [30.7, 40.0], [40.0, 47.0], [55.0, 55.0]];
/// Steepest change of the pitch, in degrees each time the distance is multiplied by e. A framing
/// that is far from the reference stops short of it instead of tilting at once.
const STEEPEST: f32 = 50.0;
/// Reference distances closer than this to the chosen one are left out, as an offset. Two points
/// next to one another would bend the curve between them.
const APART: f32 = 0.1;
/// Width of the steps from which masses are judged, as an offset. Zero is the middle of one, so
/// the city is judged from exactly the chosen framing there.
pub const STEP: f32 = 0.04;
/// Share of a step that the camera goes past its end before the next one counts.
const SLACK: f32 = 0.25;
/// What gives way is judged from this much further back than a camera that came closer, as an
/// offset. A building behind it has then left by the time the camera goes back through it.
const AHEAD: f32 = 0.3;
/// The view has arrived once its offset is this close to the one asked for. A tenth of a pixel.
pub const ARRIVED: f32 = 1e-4;
/// Scrolling by this many pixels is worth one notch of a wheel.
const NOTCH: f32 = 100.0;

/// What a person can adjust while playing.
#[derive(Resource, Clone, Copy, Debug, PartialEq)]
pub struct ZoomSettings {
    /// Offset of one notch of the wheel. 0.12 brings the camera 11 % closer.
    pub step: f32,
    /// Seconds in which most of a change is done. Zero changes at once.
    pub duration: f32,
    /// Limits of the distance, in meters. A framing beyond them moves them.
    pub nearest: f32,
    pub farthest: f32,
    /// How far below the middle the figure is at the nearest distance, as a share of the height of
    /// the view.
    pub lowered: f32,
}

impl Default for ZoomSettings {
    fn default() -> Self {
        Self { step: 0.12, duration: 0.35, nearest: 6.0, farthest: 55.0, lowered: 0.1 }
    }
}

/// A point of the curve: offset, pitch, and slope there.
type Knot = [f32; 3];

/// Everything the view can be around one framing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Curve {
    neutral: Lens,
    knots: [Knot; REFERENCE.len() + 2],
    count: usize,
    lowered: f32,
}

impl Curve {
    /// Bends the reference so that it goes through a framing. Each side of the framing keeps the
    /// shape of the reference, stretched between the framing and its own end.
    pub fn around(neutral: Lens, settings: &ZoomSettings) -> Self {
        let offset = |distance: f32| (distance / neutral.distance).ln();
        let nearest = offset(settings.nearest.max(0.5)).min(0.0);
        let farthest = offset(settings.farthest).max(0.0);
        let reference = |at: f32| reference(neutral.distance * at.exp());
        let steepest = |end: f32| (reference(end) - neutral.pitch).abs().min(STEEPEST * end.abs());
        // Never the wrong way, for a framing that already looks lower or higher than the end.
        let low = neutral.pitch - steepest(nearest) * f32::from(reference(nearest) < neutral.pitch);
        let high =
            neutral.pitch + steepest(farthest) * f32::from(reference(farthest) > neutral.pitch);
        let bent = |at: f32| {
            let (end, pitch) = if at < 0.0 { (nearest, low) } else { (farthest, high) };
            let share = (reference(at) - reference(0.0)) / (reference(end) - reference(0.0));
            [at, neutral.pitch + (pitch - neutral.pitch) * share, 0.0]
        };
        let mut knots = [[0.0; 3]; REFERENCE.len() + 2];
        let mut count = 0;
        let mut add = |knot: Knot| {
            knots[count] = knot;
            count += 1;
        };
        if nearest < 0.0 {
            add([nearest, low, 0.0]);
        }
        let inner = |sign: f32| {
            let end = if sign < 0.0 { nearest } else { farthest };
            let at = REFERENCE.iter().map(move |[distance, _]| offset(*distance));
            at.filter(move |at| at * sign > APART && (end - at) * sign > APART)
        };
        inner(-1.0).for_each(|at| add(bent(at)));
        add([0.0, neutral.pitch, 0.0]);
        inner(1.0).for_each(|at| add(bent(at)));
        if farthest > 0.0 {
            add([farthest, high, 0.0]);
        }
        slope(&mut knots[..count]);
        Self { neutral, knots, count, lowered: settings.lowered }
    }

    /// Offsets of the nearest and of the farthest view.
    pub fn range(&self) -> [f32; 2] {
        [self.knots[0][0], self.knots[self.count - 1][0]]
    }

    /// How close a view is: from 0, at the framing and beyond, to 1, at the nearest one.
    pub fn closeness(&self, offset: f32) -> f32 {
        let [nearest, _] = self.range();
        if offset < 0.0 && nearest < 0.0 { (offset / nearest).min(1.0) } else { 0.0 }
    }

    /// The view at an offset. At zero it is the framing, to the last digit.
    pub fn at(&self, offset: f32) -> Look {
        let [nearest, farthest] = self.range();
        let offset = offset.clamp(nearest, farthest);
        if offset == 0.0 {
            return self.neutral.into();
        }
        let distance = self.neutral.distance * offset.exp();
        let pitch = between(&self.knots[..self.count], offset);
        self.framed(Lens { distance, pitch, ..self.neutral }, offset)
    }

    /// The same view from higher up by an angle. The figure keeps its place on screen.
    pub fn lifted(&self, offset: f32, lift: f32) -> Look {
        let look = self.at(offset);
        if lift == 0.0 {
            return look;
        }
        self.framed(Lens { pitch: look.lens.pitch + lift, ..look.lens }, offset)
    }

    /// Aims a lens so that the figure stands where it belongs on screen.
    fn framed(&self, lens: Lens, offset: f32) -> Look {
        let [nearest, _] = self.range();
        // It starts to rise without a corner, and only on the way in.
        let closeness = if offset < 0.0 { offset / nearest } else { 0.0 };
        let share = self.lowered * closeness * closeness;
        let height = 2.0 * lens.distance * (0.5 * lens.field_of_view.to_radians()).tan();
        Look { lens, raise: share * height / lens.pitch.to_radians().cos() }
    }

    /// The view from which it is decided what gives way for a camera at an offset. It looks along
    /// the same line, and never from further than the framing.
    pub fn judging(&self, offset: f32) -> Look {
        let look = self.at(offset);
        let distance = self.at((offset + AHEAD).min(0.0).max(offset)).lens.distance;
        Look { lens: Lens { distance, ..look.lens }, ..look }
    }

    pub fn offset_of(&self, distance: f32) -> f32 {
        let [nearest, farthest] = self.range();
        (distance / self.neutral.distance).ln().clamp(nearest, farthest)
    }
}

/// Pitch of the reference at a distance.
fn reference(distance: f32) -> f32 {
    let mut knots = REFERENCE.map(|[distance, pitch]| [distance.ln(), pitch, 0.0]);
    slope(&mut knots);
    let [first, last] = [knots[0], knots[knots.len() - 1]];
    let at = distance.ln();
    match () {
        () if at <= first[0] => first[1],
        () if at >= last[0] => last[1],
        () => between(&knots, at),
    }
}

/// Gives each point a slope with which the curve between two of them only goes one way. The rule
/// is the one of Fritsch and Butland.
fn slope(knots: &mut [Knot]) {
    let steep = |a: Knot, b: Knot| (b[1] - a[1]) / (b[0] - a[0]);
    let Some(last) = knots.len().checked_sub(1).filter(|last| *last > 0) else { return };
    knots[0][2] = steep(knots[0], knots[1]);
    knots[last][2] = steep(knots[last - 1], knots[last]);
    for i in 1..last {
        let [a, b, c] = [knots[i - 1], knots[i], knots[i + 1]];
        let (before, after) = (steep(a, b), steep(b, c));
        knots[i][2] = if before * after <= 0.0 {
            0.0
        } else {
            let (near, far) = (b[0] - a[0], c[0] - b[0]);
            let (first, second) = (2.0 * far + near, far + 2.0 * near);
            (first + second) / (first / before + second / after)
        };
    }
}

/// Value between two points, with their slopes.
fn between(knots: &[Knot], at: f32) -> f32 {
    let i = knots.partition_point(|knot| knot[0] <= at).clamp(1, knots.len() - 1);
    let [[x0, y0, s0], [x1, y1, s1]] = [knots[i - 1], knots[i]];
    let (width, t) = (x1 - x0, (at - x0) / (x1 - x0));
    let (t2, t3) = (t * t, t * t * t);
    (2.0 * t3 - 3.0 * t2 + 1.0) * y0
        + (t3 - 2.0 * t2 + t) * width * s0
        + (3.0 * t2 - 2.0 * t3) * y1
        + (t3 - t2) * width * s1
}

/// How close the player camera is in this frame. The only place that knows it.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub struct Zoom {
    applied: f32,
    judged: f32,
}

impl Zoom {
    /// The offset and the step of a view seen earlier, if both can go together.
    pub fn resuming(applied: f32, judged: f32) -> Option<Self> {
        let zoom = Self { applied, judged };
        (zoom.at(applied) == zoom).then_some(zoom)
    }

    pub fn offset(self) -> f32 {
        self.applied
    }

    /// Offset from which it is decided what gives way. It follows the camera step by step.
    pub fn judged(self) -> f32 {
        self.judged
    }

    /// Share of their size that the openings around the figure keep. A soft edge of two meters is
    /// narrow from far away, and would fill the screen up close.
    pub fn opening(self) -> f32 {
        (0.5 * self.applied).exp().min(1.0)
    }

    /// The camera once it stands at another offset.
    pub fn at(self, offset: f32) -> Self {
        let held = (offset - self.judged).abs() <= STEP * (0.5 + SLACK);
        let judged = if held { self.judged } else { (offset / STEP).round() * STEP };
        Self { applied: offset, judged }
    }
}

/// What the hands do to the distance.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub struct Zooming {
    glide: Glide,
    /// Offset asked for.
    goal: f32,
    /// Framing it is measured from.
    neutral: Option<Lens>,
}

/// What the player asks for in one frame.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Asked {
    /// Notches of the wheel, toward the figure.
    notches: f32,
    /// Back to the framing.
    neutral: bool,
}

impl Zooming {
    /// Whether a person moves the camera, and not a script.
    fn is_steered(&self) -> bool {
        self.neutral.is_some()
    }

    /// Whether the view is the framing and stays there.
    pub fn is_neutral(&self) -> bool {
        self.goal == 0.0 && self.glide.at == 0.0
    }

    /// The offset after a frame.
    fn step(
        &mut self,
        asked: Asked,
        [nearest, farthest]: [f32; 2],
        settings: &ZoomSettings,
        seconds: f32,
    ) -> f32 {
        let by = -asked.notches * settings.step;
        // Turning back starts from the view as it is, not from where it was heading.
        if by * (self.goal - self.glide.at) < 0.0 {
            self.goal = self.glide.at;
        }
        self.goal = if asked.neutral { 0.0 } else { self.goal + by }.clamp(nearest, farthest);
        self.glide.toward(self.goal, settings.duration, ARRIVED, seconds);
        self.glide.at
    }
}

/// Notches of a wheel, or the same for a pad that scrolls by pixels.
pub fn notches(scroll: &AccumulatedMouseScroll) -> f32 {
    match scroll.unit {
        MouseScrollUnit::Line => scroll.delta.y,
        MouseScrollUnit::Pixel => scroll.delta.y / NOTCH,
    }
}

/// The player camera of this frame, for whoever draws, judges, or reports it.
#[derive(SystemParam)]
pub struct Viewpoint<'w> {
    framing: Res<'w, Framing>,
    zoom: Res<'w, Zoom>,
    settings: Res<'w, ZoomSettings>,
}

impl Viewpoint<'_> {
    /// The chosen framing, at rest in the middle of the range.
    pub fn neutral(&self) -> Lens {
        self.framing.lens()
    }

    pub fn curve(&self) -> Curve {
        Curve::around(self.neutral(), &self.settings)
    }

    pub fn zoom(&self) -> Zoom {
        *self.zoom
    }

    /// The view that the zoom asks for, before anything is in its way.
    pub fn asked(&self) -> Look {
        self.curve().at(self.zoom.applied)
    }

    /// The camera in words, for a reader: what is asked for, what is shown, and why they differ.
    pub fn described(&self, zooming: &Zooming, lift: f32) -> String {
        let (neutral, look) = (self.neutral(), self.asked());
        let lens = look.lens;
        let goal = if zooming.is_steered() { zooming.goal } else { self.zoom.applied };
        let height = 2.0 * lens.distance * (0.5 * lens.field_of_view.to_radians()).tan();
        let lowered = look.raise * lens.pitch.to_radians().cos() / height;
        format!(
            "zoom: {:.1} m (asked {:.1} m)   pitch: {:.1} deg (asked {:.1}, cleared by {lift:.1})   \
             neutral: {:.1} m, {:.0} deg   figure {:.1} % below the middle",
            lens.distance,
            self.curve().at(goal).lens.distance,
            lens.pitch + lift,
            lens.pitch,
            neutral.distance,
            neutral.pitch,
            lowered * 100.0,
        )
    }

    /// Whether the same offset may now stand for another view.
    pub fn is_redefined(&self) -> bool {
        self.framing.is_changed() || self.settings.is_changed()
    }
}

pub fn plugin(app: &mut App) {
    app.init_resource::<Zoom>()
        .init_resource::<ZoomSettings>()
        .init_resource::<Zooming>()
        .add_systems(
            Update,
            steer
                .after(choose_framing)
                .after(let_go)
                .run_if(not(resource_exists::<Autopilot>))
                .in_set(Phase::Steer),
        );
}

/// Opens with the camera this far away, in meters.
pub fn start_at(app: &mut App, distance: f32) {
    let world = app.world_mut();
    let neutral = world.resource::<Framing>().lens();
    let curve = Curve::around(neutral, world.resource::<ZoomSettings>());
    let mut zoom = world.resource_mut::<Zoom>();
    *zoom = zoom.at(curve.offset_of(distance));
}

/// Brings the camera closer or further. A change under way goes on during an inspection, whose
/// wheel moves its own camera.
fn steer(
    time: Res<Time>,
    mode: Res<ViewMode>,
    keys: Res<ButtonInput<KeyCode>>,
    buttons: Res<ButtonInput<MouseButton>>,
    scroll: Res<AccumulatedMouseScroll>,
    framing: Res<Framing>,
    settings: Res<ZoomSettings>,
    mut zooming: ResMut<Zooming>,
    mut zoom: ResMut<Zoom>,
) {
    let neutral = framing.lens();
    // Another framing is a new neutral view. A script may have moved the camera meanwhile.
    let replaced = zooming.neutral.is_some_and(|former| former != neutral);
    let mut next = *zooming;
    if keys.just_pressed(KeyCode::Backspace) || replaced {
        next = Zooming::default();
        zoom.set_if_neq(Zoom::default());
    } else if next.glide.at != zoom.applied {
        next = Zooming { glide: Glide::resting(zoom.applied), goal: zoom.applied, neutral: None };
    }
    next.neutral = Some(neutral);
    let mut asked = Asked::default();
    if *mode == ViewMode::Player {
        asked.notches = notches(&scroll);
        asked.neutral = buttons.just_pressed(MouseButton::Middle);
    }
    let range = Curve::around(neutral, &settings).range();
    let offset = zoom.at(next.step(asked, range, &settings, time.delta_secs()));
    zoom.set_if_neq(offset);
    zooming.set_if_neq(next);
}

#[cfg(test)]
mod tests {
    use super::*;

    const IN: Asked = Asked { notches: 1.0, neutral: false };
    const OUT: Asked = Asked { notches: -1.0, neutral: false };
    const NOTHING: Asked = Asked { notches: 0.0, neutral: false };
    const NEUTRAL: Asked = Asked { notches: 0.0, neutral: true };

    fn curve(lens: Lens) -> Curve {
        Curve::around(lens, &ZoomSettings::default())
    }

    /// Every preset, and the corners of what the panel allows.
    fn framings() -> Vec<Lens> {
        let mut lenses = vec![Lens::P1, Lens::RAISED, Lens::DISTANT, Lens::REMOTE];
        for distance in [15.0, 22.0, 31.0, 54.0, 60.0] {
            for pitch in [20.0, 38.0, 55.0, 75.0] {
                lenses.push(Lens { distance, pitch, field_of_view: 28.0 });
            }
        }
        lenses
    }

    #[test]
    fn the_curve_goes_through_every_reference_view_of_p1() {
        let curve = curve(Lens::P1);
        for [distance, pitch] in REFERENCE {
            let look = curve.at(curve.offset_of(distance));
            assert!((look.lens.distance - distance).abs() < 1e-3, "{look:?}");
            assert!((look.lens.pitch - pitch).abs() < 1e-3, "{look:?} at {distance}");
        }
    }

    #[test]
    fn every_framing_is_left_exactly_as_it_is() {
        for lens in framings() {
            assert_eq!(curve(lens).at(0.0), Look { lens, raise: 0.0 });
            // The first digits next to it are next to it as well.
            for near in [-1e-4, 1e-4] {
                let look = curve(lens).at(near);
                assert!((look.lens.pitch - lens.pitch).abs() < 0.01, "{lens:?}: {look:?}");
                assert!(look.raise < 1e-3);
            }
        }
    }

    /// Distance and pitch only grow, without a corner, whatever the framing.
    #[test]
    fn the_view_rises_steadily_with_the_distance() {
        for lens in framings() {
            let curve = curve(lens);
            let [nearest, farthest] = curve.range();
            // As many samples on both sides of the framing, however short one of them is.
            const SIDE: usize = 2000;
            let width = [-nearest, farthest].map(|side| side / SIDE as f32);
            let at = |i: usize| {
                let from = i as f32 - SIDE as f32;
                curve.at(from * width[usize::from(i > SIDE)]).lens
            };
            let mut former: Option<f32> = None;
            for i in (0..2 * SIDE).filter(|i| width[i / SIDE] > 0.0) {
                let ([a, b], width) = ([at(i), at(i + 1)], width[i / SIDE]);
                assert!(b.distance > a.distance, "{lens:?}");
                assert!(b.pitch >= a.pitch - 1e-4, "{lens:?}: {a:?} then {b:?}");
                assert_eq!(b.field_of_view, lens.field_of_view);
                let slope = (b.pitch - a.pitch) / width;
                assert!(slope < STEEPEST * 3.0, "{lens:?}: {slope} at {a:?}");
                // Rounding of the pitch alone makes about 0.03 of slope for each step.
                let turn = former.map_or(0.0, |former| (slope - former).abs());
                assert!(turn < 4.0, "{lens:?}: a corner of {turn} at {a:?}");
                former = Some(slope);
            }
        }
    }

    #[test]
    fn the_limits_hold_and_make_room_for_the_framing() {
        for lens in framings() {
            let curve = curve(lens);
            let [near, far] = [curve.at(-9.0), curve.at(9.0)].map(|look| look.lens.distance);
            assert!((near - 6.0).abs() < 1e-3, "{near}");
            assert!((far - lens.distance.max(55.0)).abs() < 1e-3, "{far}");
        }
    }

    /// The figure goes down on screen on the way in, and all of it stays there.
    #[test]
    fn the_whole_figure_stays_on_screen_a_little_below_the_middle() {
        for lens in [Lens::P1, Lens::DISTANT] {
            let curve = curve(lens);
            let [nearest, _] = curve.range();
            let mut former = 0.0;
            for i in 0..=100 {
                let look = curve.at(nearest * i as f32 / 100.0);
                let view = crate::camera::player_view(Vec3::ZERO, look, 45.0);
                let place = view.to_matrix().inverse();
                let on_screen = |p: Vec3| {
                    let v = place.transform_point3(p);
                    v.xy() / -v.z / (lens.field_of_view.to_radians() * 0.5).tan() * 0.5
                };
                let [feet, middle, head] = [0.0, 0.9, 1.8].map(|y| on_screen(Vec3::Y * y));
                assert!(feet.y > -0.42 && head.y < 0.42, "{look:?}: {feet} {head}");
                assert!(middle.x.abs() < 1e-5, "no drift to the side: {middle}");
                assert!(middle.y <= former + 1e-5, "{look:?}: {middle}");
                former = middle.y;
            }
            assert!((-0.13..-0.07).contains(&former), "{former}");
        }
    }

    /// A hand on the wheel, frame by frame.
    #[derive(Default)]
    struct Hand {
        zooming: Zooming,
        settings: ZoomSettings,
        at: f32,
    }

    impl Hand {
        fn frame(&mut self, asked: Asked, seconds: f32) -> f32 {
            let before = self.at;
            let range = curve(Lens::P1).range();
            self.at = self.zooming.step(asked, range, &self.settings, seconds);
            self.at - before
        }

        fn settle(&mut self) {
            for i in 0..200_u32 {
                self.frame(NOTHING, 0.004 + (i * 7 % 13) as f32 * 0.002);
            }
            assert_eq!((self.zooming.goal, self.frame(NOTHING, 0.016)), (self.at, 0.0));
        }
    }

    #[test]
    fn notches_add_up_and_stop_at_the_limits() {
        let mut hand = Hand::default();
        for _ in 0..3 {
            hand.frame(IN, 0.016);
        }
        hand.settle();
        assert!((hand.at + 0.36).abs() < 1e-6, "{}", hand.at);
        let [nearest, farthest] = curve(Lens::P1).range();
        for (asked, end) in [(IN, nearest), (OUT, farthest)] {
            for _ in 0..60 {
                hand.frame(asked, 0.016);
                assert!((nearest..=farthest).contains(&hand.at));
            }
            hand.settle();
            assert_eq!(hand.at, end);
        }
    }

    #[test]
    fn a_small_scroll_counts_as_much_as_a_wheel() {
        let scroll = |unit, y| AccumulatedMouseScroll { unit, delta: Vec2::new(3.0, y) };
        assert_eq!(notches(&scroll(MouseScrollUnit::Line, -2.0)), -2.0);
        assert_eq!(notches(&scroll(MouseScrollUnit::Pixel, 150.0)), 1.5);
        let mut pad = Hand::default();
        (0..25).for_each(|_| {
            pad.frame(Asked { notches: 0.04, neutral: false }, 0.008);
        });
        pad.settle();
        assert!((pad.at + 0.12).abs() < 1e-5, "{}", pad.at);
    }

    /// Wherever it is caught, a view that is sent back goes back in the same frame, and never
    /// further than it was asked to.
    #[test]
    fn turning_back_answers_at_once() {
        for frames in 1..25 {
            let mut hand = Hand::default();
            (0..4).for_each(|_| {
                hand.frame(OUT, 0.016);
            });
            (0..frames).for_each(|_| {
                hand.frame(NOTHING, 0.016);
            });
            let caught = hand.at;
            assert!(hand.frame(IN, 0.016) < 0.0, "after {frames} frames");
            for _ in 0..60 {
                assert!(hand.frame(NOTHING, 0.016) <= 0.0);
            }
            hand.settle();
            assert!((hand.at - (caught - 0.12)).abs() < 1e-5, "{} from {caught}", hand.at);
        }
    }

    #[test]
    fn the_neutral_view_comes_back_to_the_last_digit() {
        for (start, frames) in [(IN, 3), (IN, 40), (OUT, 2), (OUT, 40)] {
            let mut hand = Hand::default();
            for _ in 0..12 {
                hand.frame(start, 0.016);
            }
            (0..frames).for_each(|_| {
                hand.frame(NOTHING, 0.016);
            });
            let sign = hand.at.signum();
            hand.frame(NEUTRAL, 0.016);
            for _ in 0..80 {
                hand.frame(NOTHING, 0.016);
                assert!(hand.at * sign >= 0.0, "past it: {}", hand.at);
            }
            assert_eq!(hand.at, 0.0);
            assert_eq!(curve(Lens::P1).at(hand.at).lens, Lens::P1);
        }
    }

    #[test]
    fn a_zoom_looks_the_same_at_any_frame_rate() {
        let places = [24.0, 60.0, 144.0, 1000.0].map(|rate: f32| {
            let mut hand = Hand::default();
            for asked in [IN, IN, OUT, IN] {
                hand.frame(asked, 0.0);
                let frames = (0.125 * rate).round() as u32;
                (0..frames).for_each(|_| {
                    hand.frame(NOTHING, 0.125 / frames as f32);
                });
            }
            hand.at
        });
        assert!(places.iter().all(|p| (p - places[0]).abs() < 1e-4), "{places:?}");
    }

    #[test]
    fn steps_follow_the_camera_closely_and_hold_at_their_ends() {
        let mut zoom = Zoom::default();
        for i in (0..=2000).chain((0..=2000).rev()) {
            zoom = zoom.at(-1.6 + i as f32 * 0.0011);
            let apart = (zoom.judged() - zoom.offset()).abs();
            assert!(apart <= STEP * (0.5 + SLACK) + 1e-5, "{zoom:?}");
        }
        assert_eq!(zoom.at(0.0).judged(), 0.0, "judged from the framing itself");
        let edge = STEP * 0.5;
        let mut judged = Vec::new();
        let mut trembling = Zoom::default();
        for i in 0..40 {
            trembling = trembling.at(edge + if i % 2 == 0 { 0.005 } else { -0.005 });
            judged.push(trembling.judged());
        }
        assert!(judged.iter().all(|j| *j == judged[0]), "{judged:?}");
    }
}
