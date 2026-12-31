//! Takes a mass from one fixed state to another, without moving anything on screen.
//!
//! A mass is whole, cut at a plane, or gone. Between two of these states, what they share stays
//! solid and the band in between disappears in place, or comes back. The decision only names
//! the state to reach. How the band looks on its way is up to the shader, see [`Pattern`].

use bevy::math::Vec3Swizzles;
use bevy::prelude::*;

use crate::region::{Ease, Timing};

/// Two cuts closer than this are the same one, in meters. Joints shift them by less.
const SAME: f32 = 0.05;
/// The same for slopes.
const SAME_SLOPE: f32 = 1e-3;

/// Look of the band on its way.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Pattern {
    /// An even grain over the whole band. It reads as a fade and adds no edge of its own.
    #[default]
    Grain,
    /// Clear-cut patches that stay in place in the world.
    Patches,
    /// The same patches, with a border of grain.
    Frayed,
}

impl Pattern {
    pub const ALL: [Self; 3] = [Self::Grain, Self::Patches, Self::Frayed];

    pub fn name(self) -> &'static str {
        match self {
            Self::Grain => "grain",
            Self::Patches => "patches",
            Self::Frayed => "frayed",
        }
    }

    pub fn named(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|pattern| pattern.name() == name)
    }

    /// Share of the transition that one point takes to disappear. Shared with the shader.
    pub fn softness(self) -> f32 {
        match self {
            Self::Grain => 1.0,
            Self::Patches => 0.0,
            Self::Frayed => 0.25,
        }
    }
}

/// What is left of a mass at rest.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Stand {
    #[default]
    Whole,
    /// Nothing above this plane: slope along X and Z, then elevation at the origin.
    Cut(Vec3),
    Gone,
}

impl Stand {
    /// The plane under which it is drawn.
    pub fn plane(self) -> Vec3 {
        match self {
            Self::Whole => Vec3::Z * f32::MAX,
            Self::Cut(plane) => plane,
            Self::Gone => Vec3::Z * f32::MIN,
        }
    }

    fn level(self, at: Vec2) -> f32 {
        level(self.plane(), at)
    }

    fn is_near(self, other: Self, at: Vec2) -> bool {
        match (self, other) {
            (Self::Cut(a), Self::Cut(b)) => {
                a.xy().distance(b.xy()) < SAME_SLOPE && (level(a, at) - level(b, at)).abs() < SAME
            }
            _ => self == other,
        }
    }
}

/// Elevation of a plane.
pub fn level(plane: Vec3, at: Vec2) -> f32 {
    plane.xy().dot(at) + plane.z
}

/// Where a mass stands between two states.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Passage {
    low: Stand,
    high: Stand,
    /// How much of what lies between them is gone.
    band: Ease,
}

impl Passage {
    pub fn resting(stand: Stand) -> Self {
        Self { low: stand, high: stand, band: Ease::default() }
    }

    /// The state it is in, or nothing on the way.
    pub fn rest(&self) -> Option<Stand> {
        (self.low == self.high).then_some(self.low)
    }

    /// Whether nothing of what lies above its lower state has come back yet.
    pub fn is_left(&self) -> bool {
        self.rest().map_or(self.band.is_open(), |rest| rest != Stand::Whole)
    }

    pub fn planes(&self) -> [Vec3; 2] {
        [self.low.plane(), self.high.plane()]
    }

    /// Share of the band already gone.
    pub fn gone(&self) -> f32 {
        self.band.weight()
    }

    /// Goes on toward a state. Turning back takes the same way in reverse. A third state waits
    /// until the nearest of both ends is reached, so that no more than one band is ever open.
    /// `at` is the place in plan where planes are compared.
    pub fn advance(&mut self, target: Stand, at: Vec2, timing: &Timing, seconds: f32) {
        if let Some(rest) = self.rest() {
            if rest.is_near(target, at) {
                *self = Self::resting(target);
                return;
            }
            *self = if target.level(at) < rest.level(at) {
                Self { low: target, high: rest, band: Ease::default() }
            } else {
                Self { low: rest, high: target, band: Ease::OPEN }
            };
        }
        let down = if target.is_near(self.low, at) {
            self.low = target;
            true
        } else if target.is_near(self.high, at) {
            self.high = target;
            false
        } else {
            target.level(at) < self.high.level(at)
        };
        self.band.advance(down, timing, seconds);
        if down && self.band.is_open() {
            *self = Self::resting(self.low);
        } else if !down && self.band.is_closed() {
            *self = Self::resting(self.high);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TIMING: Timing = Timing { fade_out: 0.25, fade_in: 0.25, return_delay: 0.1 };
    const LOW: Stand = Stand::Cut(Vec3::new(0.0, 0.0, 0.8));

    fn go(passage: &mut Passage, target: Stand, seconds: f32) {
        for _ in 0..(seconds * 100.0).round() as usize {
            passage.advance(target, Vec2::ZERO, &TIMING, 0.01);
        }
    }

    /// What will be needed out of the way again waits without end, and then no longer than it has.
    #[test]
    fn a_wait_can_be_drawn_out() {
        let mut wall = Passage::resting(Stand::Gone);
        let drawn_out = Timing { return_delay: f32::INFINITY, ..TIMING };
        for _ in 0..300 {
            assert!(wall.is_left());
            wall.advance(Stand::Whole, Vec2::ZERO, &drawn_out, 0.01);
        }
        go(&mut wall, Stand::Whole, 0.01);
        assert!(!wall.is_left() && wall.gone() < 1.0);
        go(&mut wall, Stand::Whole, 0.25);
        assert_eq!((wall.rest(), wall.is_left()), (Some(Stand::Whole), false));
    }

    #[test]
    fn planes_never_move_on_the_way() {
        let mut wall = Passage::default();
        let mut last = 0.0;
        for i in 0..24 {
            go(&mut wall, LOW, 0.01);
            assert_eq!(wall.planes(), [LOW.plane(), Stand::Whole.plane()], "frame {i}");
            assert!(wall.gone() > last);
            last = wall.gone();
        }
        go(&mut wall, LOW, 0.05);
        assert_eq!((wall.rest(), wall.gone()), (Some(LOW), 0.0));
    }

    #[test]
    fn turning_back_takes_the_same_way_from_where_it_stands() {
        let mut wall = Passage::default();
        go(&mut wall, LOW, 0.12);
        let halfway = wall.gone();
        assert!((0.3..0.7).contains(&halfway));
        go(&mut wall, Stand::Whole, 0.01);
        assert_eq!(wall.gone(), halfway, "it waits a moment");
        go(&mut wall, Stand::Whole, 0.12);
        assert!(wall.gone() < halfway && wall.gone() > 0.0);
        go(&mut wall, Stand::Whole, 0.2);
        assert_eq!(wall.rest(), Some(Stand::Whole));
    }

    #[test]
    fn a_third_state_waits_for_the_end_of_the_first_passage() {
        let mut wall = Passage::default();
        go(&mut wall, LOW, 0.1);
        let before = wall.gone();
        go(&mut wall, Stand::Gone, 0.01);
        assert!((wall.gone() - before).abs() < 0.1, "nothing jumps");
        go(&mut wall, Stand::Gone, 0.6);
        assert_eq!(wall.rest(), Some(Stand::Gone));
        // It comes back cut, and was never whole in between.
        for _ in 0..60 {
            go(&mut wall, LOW, 0.01);
            assert!(wall.planes()[1] == LOW.plane() || wall.rest() == Some(Stand::Gone));
        }
        assert_eq!(wall.rest(), Some(LOW));
    }

    #[test]
    fn a_cut_shifted_by_a_joint_is_the_same_cut() {
        let mut wall = Passage::resting(LOW);
        let shifted = Stand::Cut(Vec3::Z * 0.79);
        go(&mut wall, shifted, 0.01);
        assert_eq!(wall.rest(), Some(shifted));
    }
}
