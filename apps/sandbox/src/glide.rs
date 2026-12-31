//! A value that heads for its goal at a pace of its own.
//!
//! The way there is the exact solution of a critically damped spring, so it does not depend on how
//! a duration is cut into frames. It starts smoothly, answers a new goal without a jump, never
//! goes past it, and ends on it to the last digit.

/// Durations of the spring after which one twentieth of the way is left.
const NEARLY: f32 = 4.744;

/// Where a value stands and how fast it moves.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Glide {
    pub at: f32,
    speed: f32,
}

impl Glide {
    pub fn resting(at: f32) -> Self {
        Self { at, speed: 0.0 }
    }

    /// Goes on from a value and a speed seen earlier.
    pub fn resuming([at, speed]: [f32; 2]) -> Self {
        Self { at, speed }
    }

    pub fn state(&self) -> [f32; 2] {
        [self.at, self.speed]
    }

    /// Goes on toward a goal. After `duration`, about 95 % of the way is done. Closer than `near`,
    /// the value is there.
    pub fn toward(&mut self, goal: f32, duration: f32, near: f32, seconds: f32) {
        if duration <= 0.0 {
            *self = Self::resting(goal);
            return;
        }
        let pace = NEARLY / duration;
        let left = goal - self.at;
        // Whatever goes the other way, or too fast to stop in time, loses its speed at once.
        let most = pace * left;
        let speed = self.speed.clamp(most.min(0.0), most.max(0.0));
        let fall = (-pace * seconds).exp();
        let slack = pace * left - speed;
        let left = (left + slack * seconds) * fall;
        self.speed = (speed + pace * slack * seconds) * fall;
        self.at = goal - left;
        if left.abs() < near {
            *self = Self::resting(goal);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NEAR: f32 = 1e-4;

    #[test]
    fn it_ends_on_its_goal_and_never_passes_it() {
        for (from, goal) in [(0.0, 1.0), (1.0, 0.0), (-2.0, 0.3)] {
            let mut glide = Glide::resting(from);
            let mut left = f32::abs(goal - from);
            for i in 0..200_u32 {
                glide.toward(goal, 0.3, NEAR, 0.002 + (i * 7 % 13) as f32 * 0.002);
                let now = (goal - glide.at) * (goal - from).signum();
                assert!((0.0..=left).contains(&now), "{from} to {goal}: {now} after {left}");
                left = now;
            }
            assert_eq!(glide, Glide::resting(goal));
        }
    }

    #[test]
    fn it_is_in_the_same_place_at_any_frame_rate() {
        let places = [24.0, 60.0, 144.0, 1000.0].map(|rate| {
            let mut glide = Glide::default();
            for goal in [1.0, 1.5, -0.4] {
                let frames = (0.125_f32 * rate).round() as u32;
                for _ in 0..frames {
                    glide.toward(goal, 0.3, NEAR, 0.125 / frames as f32);
                }
            }
            glide.at
        });
        assert!(places.iter().all(|p| (p - places[0]).abs() < 1e-4), "{places:?}");
    }

    #[test]
    fn a_goal_behind_it_is_headed_for_at_once() {
        for frames in 1..30 {
            let mut glide = Glide::default();
            (0..frames).for_each(|_| glide.toward(1.0, 0.3, NEAR, 0.01));
            for goal in [glide.at - 0.2, 0.0] {
                let mut other = glide;
                let mut last = other.at;
                for _ in 0..200 {
                    other.toward(goal, 0.3, NEAR, 0.01);
                    assert!((goal..=last).contains(&other.at), "{frames}: {last} to {}", other.at);
                    last = other.at;
                }
                assert_eq!(other.at, goal);
            }
        }
    }
}
