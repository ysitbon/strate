//! Side from which the player looks at the figure, and the controls that change it.
//!
//! [`Azimuth`] is the only place that knows it. It is settled once per frame, before the figure
//! moves, so that the controls, the camera and the visibility of the city agree on it. Everything
//! that turns an angle into another one is a plain function of time and input.

use bevy::input::mouse::AccumulatedMouseMotion;
use bevy::prelude::*;
use bevy::window::PrimaryWindow;

use crate::camera::{ViewMode, choose_mode};
use crate::explorer::Autopilot;
use crate::schedule::Phase;

/// Where the player camera starts, and where it comes back to, in degrees.
pub const ORIGINAL: f32 = 45.0;
/// Turn asked for by one key, in degrees.
pub const NOTCH: f32 = 45.0;
/// Width of the sectors from which masses are judged, in degrees. At their middle, among which are
/// all multiples of 45, the city is judged from exactly where the camera stands.
pub const SECTOR: f32 = 1.5;
/// Share of a sector that the camera goes past its end before the next one counts.
const SLACK: f32 = 0.25;

/// The same angle from 0 included to 360 left out.
pub fn wrapped(degrees: f32) -> f32 {
    let turned = degrees.rem_euclid(360.0);
    // A tiny negative angle rounds up to a whole turn.
    if turned < 360.0 { turned } else { 0.0 }
}

/// Shortest way from one angle to another, from -180 left out to 180 included.
pub fn shortest(from: f32, to: f32) -> f32 {
    let way = wrapped(to - from);
    if way > 180.0 { way - 360.0 } else { way }
}

/// Middle of the sector to judge from at an angle. The former one holds a little past its ends, so
/// a hand that trembles there changes nothing.
fn sector(former: f32, degrees: f32) -> f32 {
    if shortest(former, degrees).abs() <= SECTOR * (0.5 + SLACK) {
        former
    } else {
        wrapped((degrees / SECTOR).round() * SECTOR)
    }
}

/// Side on which the player camera stands, in degrees around the figure. Seen from above, it grows
/// counterclockwise.
#[derive(Resource, Clone, Copy, Debug, PartialEq)]
pub struct Azimuth {
    applied: f32,
    judged: f32,
}

impl Default for Azimuth {
    fn default() -> Self {
        Self::resuming(ORIGINAL, ORIGINAL)
    }
}

impl Azimuth {
    /// The angle and the sector of a view seen earlier.
    pub fn resuming(applied: f32, judged: f32) -> Self {
        Self { applied: wrapped(applied), judged: wrapped(judged) }
    }

    /// Angle of the camera in this frame, even halfway through a turn.
    pub fn degrees(self) -> f32 {
        self.applied
    }

    /// Angle from which it is decided what gives way. It follows the camera sector by sector, less
    /// than two degrees behind.
    pub fn judged(self) -> f32 {
        self.judged
    }

    /// The camera once it stands at another angle.
    pub fn at(self, degrees: f32) -> Self {
        let applied = wrapped(degrees);
        Self { applied, judged: sector(self.judged, applied) }
    }
}

/// How the controls turn the view.
#[derive(Resource, Clone, Copy, Debug, PartialEq)]
pub struct TurnSettings {
    /// Degrees per pixel of mouse movement.
    pub sensitivity: f32,
    /// Seconds that a turn asked for with a key takes. Zero turns at once.
    pub duration: f32,
}

impl Default for TurnSettings {
    fn default() -> Self {
        Self { sensitivity: 0.25, duration: 0.35 }
    }
}

/// A turn asked for with a key, from the moment it was asked for.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Turn {
    from: f32,
    /// Where it ends, kept apart from the way there: sums would drift by a few digits.
    to: f32,
    /// Way to go. It may be longer than half a circle after several presses.
    way: f32,
    /// Speed at the start, in degrees per second, in the direction of the way.
    speed: f32,
    elapsed: f32,
    duration: f32,
}

impl Turn {
    /// Starts at the speed at which the view already turns. A view that turns the other way, or
    /// too fast to stop in time, loses speed, so it never goes away from the end or past it.
    fn new([from, to]: [f32; 2], way: f32, speed: f32, duration: f32) -> Self {
        let most = if duration > 0.0 { 3.0 * way / duration } else { 0.0 };
        let speed = speed.clamp(most.min(0.0), most.max(0.0));
        Self { from, to, way, speed, elapsed: 0.0, duration }
    }

    fn is_over(&self) -> bool {
        self.elapsed >= self.duration
    }

    /// The angle now. Exactly the end once the time is up, whatever the frames were.
    fn angle(&self) -> f32 {
        if self.is_over() { self.to } else { wrapped(self.from + self.done()) }
    }

    fn speed(&self) -> f32 {
        if self.is_over() {
            return 0.0;
        }
        let t = self.elapsed / self.duration;
        self.way * 6.0 * t * (1.0 - t) / self.duration + self.speed * (1.0 - t) * (1.0 - 3.0 * t)
    }

    /// Way gone so far, before the end.
    fn done(&self) -> f32 {
        let t = self.elapsed / self.duration;
        let eased = self.way * t * t * (3.0 - 2.0 * t);
        eased + self.speed * self.duration * t * (1.0 - t) * (1.0 - t)
    }

    fn left(&self) -> f32 {
        if self.is_over() { 0.0 } else { self.way - self.done() }
    }
}

/// What the hands do to the view.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
struct Turning {
    turn: Option<Turn>,
    /// Whether the mouse holds the view. A press that began elsewhere does not count.
    held: bool,
}

/// What the player asks for in one frame.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Asked {
    /// Mouse movement to the right, in pixels.
    drag: f32,
    /// Eighths of a turn, counterclockwise.
    notches: f32,
    original: bool,
}

impl Turning {
    /// The angle after a frame. The mouse takes over from a turn under way, and a key from the
    /// mouse.
    fn step(&mut self, degrees: f32, asked: Asked, settings: &TurnSettings, seconds: f32) -> f32 {
        let mut now = degrees;
        if let Some(turn) = &mut self.turn {
            turn.elapsed += seconds;
            now = turn.angle();
        }
        if asked.drag != 0.0 {
            self.turn = None;
            now = wrapped(now - asked.drag * settings.sensitivity);
        }
        if asked.notches != 0.0 || asked.original {
            let under_way = |turn: Turn| (turn.to, turn.left(), turn.speed());
            let (to, left, speed) = self.turn.map_or((now, 0.0, 0.0), under_way);
            let by = asked.notches * NOTCH;
            let (to, way) = if asked.original {
                (ORIGINAL, shortest(now, ORIGINAL))
            } else {
                (wrapped(to + by), left + by)
            };
            self.turn = Some(Turn::new([now, to], way, speed, settings.duration.max(0.0)));
        }
        if let Some(turn) = self.turn.filter(|turn| turn.is_over() || turn.way == 0.0) {
            self.turn = None;
            now = turn.to;
        }
        now
    }
}

pub fn plugin(app: &mut App) {
    app.init_resource::<Azimuth>()
        .init_resource::<TurnSettings>()
        .init_resource::<Turning>()
        .add_systems(
            Update,
            (let_go, turn)
                .chain()
                .after(choose_mode)
                .run_if(not(resource_exists::<Autopilot>))
                .in_set(Phase::Steer),
        );
}

/// A button released over another window is never reported. It would stay down for good.
pub fn let_go(
    window: Query<&Window, (With<PrimaryWindow>, Changed<Window>)>,
    mut buttons: ResMut<ButtonInput<MouseButton>>,
) {
    if window.iter().any(|window| !window.focused) {
        buttons.release_all();
    }
}

/// Turns the view. A turn under way goes on during an inspection, which ignores new ones.
fn turn(
    time: Res<Time>,
    mode: Res<ViewMode>,
    keys: Res<ButtonInput<KeyCode>>,
    buttons: Res<ButtonInput<MouseButton>>,
    motion: Res<AccumulatedMouseMotion>,
    settings: Res<TurnSettings>,
    mut turning: ResMut<Turning>,
    mut azimuth: ResMut<Azimuth>,
) {
    if keys.just_pressed(KeyCode::Backspace) {
        *turning = Turning::default();
        azimuth.set_if_neq(Azimuth::default());
        return;
    }
    let mut asked = Asked::default();
    let playing = *mode == ViewMode::Player;
    let held = playing && buttons.pressed(MouseButton::Right);
    if playing {
        // What the mouse did in the frame of the press was partly done before it.
        asked.drag = if turning.held && held { motion.delta.x } else { 0.0 };
        let pressed = |key| f32::from(keys.just_pressed(key));
        asked.notches = pressed(KeyCode::KeyJ) - pressed(KeyCode::KeyL);
        asked.original = keys.just_pressed(KeyCode::KeyK);
    }
    turning.held = held && (turning.held || buttons.just_pressed(MouseButton::Right));
    let next = turning.step(azimuth.degrees(), asked, &settings, time.delta_secs());
    let next = azimuth.at(next);
    azimuth.set_if_neq(next);
}

/// Angle of a turntable after a share of its way, for scripts.
pub fn swept(from: f32, by: f32, share: f32) -> f32 {
    wrapped(from + by * share.clamp(0.0, 1.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    const LEFT: Asked = Asked { drag: 0.0, notches: 1.0, original: false };
    const RIGHT: Asked = Asked { drag: 0.0, notches: -1.0, original: false };
    const BACK: Asked = Asked { drag: 0.0, notches: 0.0, original: true };
    const NOTHING: Asked = Asked { drag: 0.0, notches: 0.0, original: false };

    /// A hand on the controls, frame by frame.
    struct Hand {
        turning: Turning,
        settings: TurnSettings,
        at: f32,
        /// Way turned since the start, whole turns included.
        way: f32,
    }

    impl Hand {
        fn at(degrees: f32) -> Self {
            let (turning, settings) = (Turning::default(), TurnSettings::default());
            Self { turning, settings, at: degrees, way: 0.0 }
        }

        fn frame(&mut self, asked: Asked, seconds: f32) -> f32 {
            let next = self.turning.step(self.at, asked, &self.settings, seconds);
            let by = shortest(self.at, next);
            (self.at, self.way) = (next, self.way + by);
            by
        }

        fn wait(&mut self, frames: usize, seconds: f32) {
            for _ in 0..frames {
                self.frame(NOTHING, seconds);
            }
        }

        /// Lets the view settle, with frames that never last as long as one another.
        fn settle(&mut self) {
            for i in 0..200_u32 {
                self.frame(NOTHING, 0.004 + (i * 7 % 13) as f32 * 0.002);
            }
            assert_eq!(self.turning.turn, None);
        }
    }

    #[test]
    fn angles_wrap_and_the_shortest_way_crosses_zero() {
        for (from, to, way) in [
            (350.0, 10.0, 20.0),
            (10.0, 350.0, -20.0),
            (45.0, 225.0, 180.0),
            (225.0, 45.0, 180.0),
            (0.0, 0.0, 0.0),
            (359.75, 0.0, 0.25),
        ] {
            assert_eq!(shortest(from, to), way, "{from} to {to}");
        }
        assert_eq!([wrapped(360.0), wrapped(-45.0), wrapped(765.0)], [0.0, 315.0, 45.0]);
        assert_eq!(wrapped(-1e-9), 0.0, "never a whole turn");
    }

    #[test]
    fn eight_notches_go_through_every_diagonal_and_end_at_the_very_same_angle() {
        for (key, sign) in [(LEFT, 1.0), (RIGHT, -1.0)] {
            let mut hand = Hand::at(ORIGINAL);
            for k in 1..=8 {
                hand.frame(key, 0.016);
                hand.settle();
                assert_eq!(hand.at, wrapped(ORIGINAL + sign * NOTCH * k as f32));
            }
            assert_eq!(hand.at, ORIGINAL);
            assert!((hand.way - sign * 360.0).abs() < 1e-3, "{}", hand.way);
        }
    }

    #[test]
    fn presses_add_up_and_opposite_ones_cancel_out() {
        let mut hand = Hand::at(300.0);
        for _ in 0..3 {
            hand.frame(LEFT, 0.02);
            hand.frame(NOTHING, 0.05);
        }
        hand.settle();
        assert_eq!(hand.at, 75.0);
        assert!((hand.way - 135.0).abs() < 1e-3, "through zero, once");
        // Caught anywhere on the way, a reversal ends where the turn began.
        for frames in 0..25 {
            let mut hand = Hand::at(ORIGINAL);
            hand.frame(LEFT, 0.016);
            hand.wait(frames, 0.016);
            hand.frame(RIGHT, 0.016);
            hand.settle();
            assert_eq!(hand.at, ORIGINAL, "after {frames} frames");
        }
    }

    /// Neither a reversal nor the way back goes the wrong way first, or past the end.
    #[test]
    fn a_turn_heads_for_its_end_at_once_and_never_passes_it() {
        for frames in 1..22 {
            for (then, end) in [(RIGHT, 45.0), (LEFT, 135.0), (BACK, 45.0)] {
                let mut hand = Hand::at(ORIGINAL);
                hand.frame(LEFT, 0.016);
                hand.wait(frames, 0.016);
                hand.frame(then, 0.016);
                let sign = shortest(hand.at, end).signum();
                for _ in 0..30 {
                    let by = hand.frame(NOTHING, 0.016);
                    assert!(by * sign >= -1e-4, "{then:?} after {frames} frames: {by}");
                    assert!(shortest(hand.at, end) * sign >= -1e-4, "past the end: {}", hand.at);
                }
                assert_eq!(hand.at, end);
            }
        }
    }

    /// A second press in the same direction carries on: the view neither stops nor jumps.
    #[test]
    fn a_second_press_keeps_the_pace() {
        let mut hand = Hand::at(ORIGINAL);
        hand.frame(LEFT, 0.0);
        let mut last = 0.0;
        for i in 0..200 {
            let by = hand.frame(if i == 40 { LEFT } else { NOTHING }, 0.004);
            assert!((by - last).abs() < 0.15, "frame {i}: {last} then {by}");
            last = by;
        }
        assert_eq!(hand.at, 135.0);
    }

    #[test]
    fn the_way_back_is_the_shortest_one() {
        for (from, way) in
            [(90.0, -45.0), (0.0, 45.0), (224.0, -179.0), (226.0, 179.0), (45.0, 0.0)]
        {
            let mut hand = Hand::at(from);
            hand.frame(BACK, 0.016);
            hand.settle();
            assert_eq!(hand.at, ORIGINAL, "from {from}");
            assert!((hand.way - way).abs() < 1e-3, "from {from}: {}", hand.way);
        }
    }

    #[test]
    fn a_turn_looks_the_same_at_any_frame_rate() {
        let angles = [24.0, 60.0, 144.0, 1000.0].map(|rate| {
            let mut hand = Hand::at(10.0);
            hand.frame(RIGHT, 0.0);
            let frames = (0.2_f32 * rate).round() as usize;
            hand.wait(frames, 0.2 / frames as f32);
            hand.at
        });
        assert!(angles.iter().all(|a| (a - angles[0]).abs() < 1e-3), "{angles:?}");
        // One frame longer than the whole turn, then none at all.
        let mut hand = Hand::at(10.0);
        hand.frame(RIGHT, 0.0);
        assert_eq!((hand.frame(NOTHING, 5.0), hand.at), (-45.0, 325.0));
        hand.settings.duration = 0.0;
        hand.frame(LEFT, 0.016);
        assert_eq!(hand.at, 10.0, "at once");
    }

    #[test]
    fn the_mouse_answers_at_once_and_takes_over_from_a_key() {
        let mut hand = Hand::at(1.0);
        let drag = |drag: f32| Asked { drag, ..NOTHING };
        assert_eq!(hand.frame(drag(8.0), 0.016), -2.0);
        assert_eq!(hand.at, 359.0);
        assert_eq!(hand.frame(NOTHING, 0.016), 0.0, "nothing goes on after the hand");
        hand.frame(LEFT, 0.016);
        hand.frame(NOTHING, 0.1);
        let before = hand.at;
        hand.frame(drag(-4.0), 0.0);
        assert!((shortest(before, hand.at) - 1.0).abs() < 1e-3);
        hand.settle();
        assert!((shortest(before, hand.at) - 1.0).abs() < 1e-3, "the turn is forgotten");
    }

    /// Every multiple of 45 degrees is judged from exactly where the camera stands. Elsewhere, a
    /// hand that trembles changes nothing.
    #[test]
    fn sectors_follow_the_camera_closely_and_hold_at_their_ends() {
        let mut azimuth = Azimuth::default();
        for sign in [1.0, -1.0] {
            for k in 1..=3600 {
                azimuth = azimuth.at(ORIGINAL + sign * 0.1 * k as f32);
                let apart = shortest(azimuth.judged(), azimuth.degrees()).abs();
                assert!(apart <= SECTOR * (0.5 + SLACK) + 1e-3, "{azimuth:?}");
                assert_eq!(azimuth.judged() % SECTOR, 0.0);
                if k % 450 == 0 {
                    let diagonal = azimuth.at((azimuth.degrees() / NOTCH).round() * NOTCH);
                    assert_eq!(diagonal.judged(), diagonal.degrees());
                }
            }
        }
        let edge = 45.0 + SECTOR * 0.5;
        let mut trembling = Azimuth::default();
        let mut judged = Vec::new();
        for i in 0..40 {
            trembling = trembling.at(edge + if i % 2 == 0 { 0.3 } else { -0.3 });
            judged.push(trembling.judged());
        }
        assert!(judged.iter().all(|j| *j == judged[0]), "{judged:?}");
    }
}
