//! Volumes with vertical sides over a convex outline: the room above a floor, level or sloped.

use glam::{Vec2, Vec3, Vec3Swizzles};

use crate::geometry::{ConvexPolygon, OrientedBox, perp};

/// Shortest passage through a prism that counts, as a share of the distance looked over.
const GRAZE: f32 = 1e-5;

/// A volume between a plane and the same plane raised by a height.
#[derive(Clone, Debug, PartialEq)]
pub struct Prism {
    outline: ConvexPolygon,
    /// Slope of the base along X and Z.
    pub slope: Vec2,
    /// Elevation of the base at the origin of the plan.
    pub level: f32,
    pub height: f32,
    /// Direction in plan, then an offset. What stands inside, where their sum is positive, hides
    /// the rest of the volume like something outside. No point does by default.
    pub front: Vec3,
    /// Height above the base up to which a solid that touches the outline stays. It keeps the
    /// foot of a near wall, so that a room still reads as enclosed.
    pub foot: f32,
}

/// A solid this close to the outline touches it, in meters.
pub const TOUCH: f32 = 0.5;

impl Prism {
    #[must_use]
    pub fn new(outline: ConvexPolygon, slope: Vec2, level: f32, height: f32) -> Self {
        Self { outline, slope, level, height, front: Vec3::NEG_Z, foot: 0.0 }
    }

    /// Also counts what stands inside, more than `margin` from `center` toward the eye.
    pub fn face(&mut self, eye: Vec3, center: Vec3, margin: f32) {
        let toward = (eye - center).xz().normalize_or_zero();
        self.front = toward.extend(-toward.dot(center.xz()) - margin);
    }

    #[must_use]
    pub fn outline(&self) -> &ConvexPolygon {
        &self.outline
    }

    /// Elevation of the base at a plan position.
    #[must_use]
    pub fn base_at(&self, p: Vec2) -> f32 {
        self.slope.dot(p) + self.level
    }

    /// Inward normal of each side, and the offset that makes a point inside positive.
    pub fn sides(&self) -> impl Iterator<Item = (Vec2, f32)> + '_ {
        self.outline.edges().map(|(a, b)| {
            let inward = perp((b - a).normalize_or_zero());
            (inward, -inward.dot(a))
        })
    }

    /// The same volume with a share of its height.
    #[must_use]
    pub fn raised(&self, share: f32) -> Self {
        Self { height: self.height * share, ..self.clone() }
    }

    #[must_use]
    pub fn contains(&self, p: Vec3) -> bool {
        let above = p.y - self.base_at(p.xz());
        self.outline.contains(p.xz(), 0.0) && (0.0..=self.height).contains(&above)
    }

    /// Where the line from `from` through `through` enters and leaves the prism. Zero stands
    /// for the first point and one for the second. The line goes on beyond both.
    #[must_use]
    pub fn crossing(&self, from: Vec3, through: Vec3) -> Option<(f32, f32)> {
        let step = through - from;
        let above = from.y - self.base_at(from.xz());
        let climb = step.y - self.slope.dot(step.xz());
        let sides = self
            .sides()
            .map(|(inward, offset)| (inward.dot(from.xz()) + offset, inward.dot(step.xz())));
        let (mut enter, mut leave) = (f32::MIN, f32::MAX);
        for (depth, gain) in sides.chain([(above, climb), (self.height - above, -climb)]) {
            if gain.abs() < 1e-9 {
                if depth < 0.0 {
                    return None;
                }
            } else if gain > 0.0 {
                enter = enter.max(-depth / gain);
            } else {
                leave = leave.min(-depth / gain);
            }
        }
        (enter + GRAZE < leave).then_some((enter, leave))
    }

    /// Whether a point of a solid stands between the eye and the prism, outside of it or in
    /// front, and is not the foot of a wall around it.
    #[must_use]
    pub fn is_hidden_by(&self, eye: Vec3, point: Vec3, solid: &OrientedBox) -> bool {
        let front = self.front.xy().dot(point.xz()) + self.front.z > 0.0;
        let Some((enter, leave)) = self.crossing(eye, point) else { return false };
        if enter <= 1.0 && !(front && leave > 1.0) {
            return false;
        }
        // The answer is the same for every point of the solid on one line of sight, so that no
        // cut ever shows the inside of a wall.
        let at = eye + (point - eye) * enter;
        let is_low = at.y - self.base_at(at.xz()) < self.foot;
        !(is_low && solid.distance(at) < TOUCH)
    }

    /// Corners of the base, then those of the top.
    pub fn corners(&self) -> impl Iterator<Item = Vec3> + '_ {
        let base = |up: f32| {
            let points = self.outline.points().iter();
            points.map(move |p| Vec3::new(p.x, self.base_at(*p) + up, p.y))
        };
        base(0.0).chain(base(self.height))
    }

    /// What the prism covers seen from a point, to find quickly what may stand before it.
    #[must_use]
    pub fn sight_cone(&self, eye: Vec3) -> SightCone {
        let corners: Vec<Vec3> = self.corners().map(|p| p - eye).collect();
        let toward = corners.iter().sum::<Vec3>().normalize_or_zero();
        let across = toward.cross(Vec3::Y).normalize_or_zero();
        let mut cone = SightCone {
            eye,
            axes: [across, across.cross(toward), toward],
            low: Vec2::MIN,
            high: Vec2::MAX,
            far: corners.iter().map(|p| toward.dot(*p)).fold(f32::MIN, f32::max),
        };
        (cone.low, cone.high) = cone.screen(corners.iter().copied());
        cone
    }
}

/// The part of a view that a volume takes up: a rectangle, down to the far end of the volume.
#[derive(Clone, Copy, Debug)]
pub struct SightCone {
    eye: Vec3,
    /// Right, up, and forward.
    axes: [Vec3; 3],
    low: Vec2,
    high: Vec2,
    far: f32,
}

/// Points nearer than this to the plane of the eye have no place on a screen, in meters.
const NEAR: f32 = 0.1;

impl SightCone {
    fn screen(&self, points: impl Iterator<Item = Vec3>) -> (Vec2, Vec2) {
        let [across, up, toward] = self.axes;
        let seen = points.map(|p| Vec2::new(across.dot(p), up.dot(p)) / toward.dot(p).max(NEAR));
        seen.fold((Vec2::MAX, Vec2::MIN), |(low, high), p| (low.min(p), high.max(p)))
    }

    /// Whether a box may stand between the eye and the volume. It never misses one that does,
    /// as long as the box is in front of the eye. That stays true while the eye, the volume, or
    /// the box moves by less than `slack` meters.
    #[must_use]
    pub fn may_meet(&self, solid: &OrientedBox, slack: f32) -> bool {
        let center = solid.center - self.eye;
        let depth = self.axes[2].dot(center);
        let radius = solid.half.length();
        if depth - radius > self.far + slack || depth + radius < NEAR {
            return false;
        }
        let around = 2.0 * slack / (depth - radius).max(1.0);
        // Most boxes are far to one side. The sphere around one tells it without its corners.
        if depth - radius > NEAR {
            let at = Vec2::new(self.axes[0].dot(center), self.axes[1].dot(center));
            let reach = |edge: Vec2| (edge * (depth - radius), edge * (depth + radius));
            let (a, b) = reach(self.high + around);
            let (c, d) = reach(self.low - around);
            if (at - radius).cmpgt(a.max(b)).any() || (at + radius).cmplt(c.min(d)).any() {
                return false;
            }
        }
        let corners = solid.corners().map(|p| p - self.eye);
        let (low, high) = self.screen(corners.into_iter());
        low.cmple(self.high + around).all() && (self.low - around).cmple(high).all()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::Bounds;

    fn room() -> Prism {
        let outline = ConvexPolygon::rect(Vec2::ZERO, Vec2::new(4.0, 6.0));
        Prism::new(outline, Vec2::ZERO, 1.0, 3.0)
    }

    fn speck(at: Vec3) -> OrientedBox {
        OrientedBox::from_bounds(Bounds::new(at - 0.05, at + 0.05))
    }

    /// Seen over a wall, the floor shows. The wall keeps its foot only where it stands.
    #[test]
    fn only_a_wall_around_the_place_keeps_its_foot() {
        let mut room = room();
        room.foot = 0.8;
        let eye = Vec3::new(20.0, 17.0, 3.0);
        // The line to a point of the floor just inside the near side.
        let toward = Vec3::new(3.8, 1.2, 3.0);
        let at = |x: f32| eye.lerp(toward, (eye.x - x) / (eye.x - toward.x));
        let wall = |x: f32| {
            OrientedBox::from_bounds(Bounds::new(
                Vec3::new(x, 0.0, 0.0),
                Vec3::new(x + 0.3, 30.0, 6.0),
            ))
        };
        assert!(!room.is_hidden_by(eye, at(4.3), &wall(4.0)), "the foot of the wall itself");
        assert!(room.is_hidden_by(eye, at(12.3), &wall(12.0)), "a building across the street");
        let higher = eye.lerp(Vec3::new(2.0, 1.0, 3.0), 0.87);
        assert!(room.is_hidden_by(eye, higher, &wall(4.0)), "the wall above its foot");
    }

    #[test]
    fn a_line_enters_and_leaves_through_the_right_faces() {
        let (enter, leave) =
            room().crossing(Vec3::new(-4.0, 2.0, 3.0), Vec3::new(0.0, 2.0, 3.0)).unwrap();
        assert!((enter - 1.0).abs() < 1e-5 && (leave - 2.0).abs() < 1e-5);
        assert_eq!(room().crossing(Vec3::new(-4.0, 5.0, 3.0), Vec3::new(0.0, 5.0, 3.0)), None);
    }

    #[test]
    fn only_what_stands_before_the_volume_hides_it() {
        let eye = Vec3::new(20.0, 20.0, 20.0);
        let along = |t: f32| eye.lerp(Vec3::new(2.0, 1.5, 3.0), t);
        assert!(room().is_hidden_by(eye, along(0.5), &speck(along(0.5))));
        assert!(!room().is_hidden_by(eye, along(1.0), &speck(along(1.0))), "inside");
        assert!(!room().is_hidden_by(eye, along(1.3), &speck(along(1.3))), "behind");
        assert!(
            !room().is_hidden_by(eye, Vec3::new(20.0, 1.0, 3.0), &speck(Vec3::new(20.0, 1.0, 3.0))),
            "beside"
        );
    }

    #[test]
    fn a_sloped_volume_follows_its_floor() {
        let outline = ConvexPolygon::rect(Vec2::ZERO, Vec2::new(10.0, 2.0));
        let stair = Prism::new(outline, Vec2::new(0.5, 0.0), 0.0, 2.0);
        assert!(
            stair.contains(Vec3::new(8.0, 5.0, 1.0)) && !stair.contains(Vec3::new(8.0, 3.0, 1.0))
        );
        assert!(!stair.contains(Vec3::new(1.0, 3.0, 1.0)));
    }

    #[test]
    fn the_coarse_test_never_misses_a_box_in_front() {
        let (eye, room) = (Vec3::new(24.0, 26.0, 22.0), room());
        let mut hidden = 0;
        for i in 0..4000_u32 {
            let coordinate =
                |k: u32| (i.wrapping_mul(2_654_435_761 + 40_503 * k) >> 8) as f32 / 16_777_216.0;
            let center = Vec3::new(coordinate(1), coordinate(2), coordinate(3)) * 28.0 - 3.0;
            let solid = OrientedBox::from_bounds(Bounds::new(center - 0.6, center + 0.6));
            if solid.corners().iter().any(|p| room.is_hidden_by(eye, *p, &solid)) {
                hidden += 1;
                assert!(room.sight_cone(eye).may_meet(&solid, 0.0), "{center}");
            }
        }
        assert!(hidden > 50, "{hidden}");
    }
}
