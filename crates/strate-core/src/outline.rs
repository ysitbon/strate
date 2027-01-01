//! Plan outline of a solid, for questions about what is in the way.
//!
//! A [`ConvexPolygon`] has an area, and refuses a shape without one. A post of a few millimeters
//! has next to none, and still stops a body. An outline has no least size: it is missing only
//! where there is no solid.

use glam::Vec2;

use crate::geometry::{ConvexPolygon, closest_on_segment, cut, perp};

/// What reaches past a line by this much or less only touches it, in meters. It tells contact
/// from rounding, and says nothing about the size of a shape.
pub const CONTACT: f32 = 1e-4;

/// Corners of a convex shape in plan, in the order of a [`ConvexPolygon`]. The shape may be as
/// thin as a line, or a single point.
#[derive(Clone, Debug, PartialEq)]
pub struct Outline(Corners);

/// Most solids are upright boxes, and a moving body looks at many of them.
#[derive(Clone, Debug, PartialEq)]
enum Corners {
    Box([Vec2; 4]),
    Hull(Vec<Vec2>),
}

impl Outline {
    pub(crate) fn of_box(corners: [Vec2; 4]) -> Self {
        Self(Corners::Box(corners))
    }

    /// Returns `None` without any corner.
    pub(crate) fn of_hull(corners: Vec<Vec2>) -> Option<Self> {
        (!corners.is_empty()).then_some(Self(Corners::Hull(corners)))
    }

    #[must_use]
    pub fn points(&self) -> &[Vec2] {
        match &self.0 {
            Corners::Box(corners) => corners,
            Corners::Hull(corners) => corners,
        }
    }

    fn edges(&self) -> impl Iterator<Item = (Vec2, Vec2)> + '_ {
        let points = self.points();
        points.iter().enumerate().map(|(i, a)| (*a, points[(i + 1) % points.len()]))
    }

    /// Keeps the side of a line that `normal` points to. Returns `None` when the shape only
    /// touches that side.
    #[must_use]
    pub fn clip(self, normal: Vec2, on_line: Vec2) -> Option<Self> {
        let (low, high) = self.span(normal, on_line);
        if high <= CONTACT {
            return None;
        }
        if low >= 0.0 {
            return Some(self);
        }
        Self::of_hull(cut(self.points(), |p| normal.dot(p - on_line)))
    }

    /// Keeps what lies in a region. Returns `None` when the shape only touches it.
    #[must_use]
    pub fn within(self, region: &ConvexPolygon) -> Option<Self> {
        region.edges().try_fold(self, |rest, (a, b)| rest.clip(perp((b - a).normalize()), a))
    }

    /// First and last position along an axis, measured from a point.
    #[must_use]
    pub fn span(&self, axis: Vec2, from: Vec2) -> (f32, f32) {
        let along = self.points().iter().map(|p| axis.dot(*p - from));
        along.fold((f32::MAX, f32::MIN), |(low, high), v| (low.min(v), high.max(v)))
    }

    /// Displacement that moves a disk clear of the shape, or `None` if it already is.
    #[must_use]
    pub fn push_out(&self, p: Vec2, radius: f32) -> Option<Vec2> {
        let mut nearest = (f32::MAX, Vec2::ZERO);
        // The closest way out from inside. A point has no sides, and any direction will do.
        let mut exit = (f32::INFINITY, Vec2::NEG_X);
        for (a, b) in self.edges() {
            let (q, _) = closest_on_segment(p, a, b);
            let distance = p.distance(q);
            if distance < nearest.0 {
                nearest = (distance, p - q);
            }
            let Some(along) = (b - a).try_normalize() else { continue };
            let depth = perp(along).dot(p - a);
            if depth < exit.0 {
                exit = (depth, perp(along));
            }
        }
        let (distance, away) = nearest;
        // Closer than this to a side, rounding decides the direction of `away`.
        if distance <= 1e-6 || (exit.0 > 0.0 && exit.0.is_finite()) {
            return Some(-exit.1 * (exit.0.clamp(0.0, distance) + radius));
        }
        (distance < radius).then(|| away / distance * (radius - distance))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::OrientedBox;

    fn square(size: f32) -> Outline {
        let shape = OrientedBox::upright(Vec2::ZERO, Vec2::splat(size), 0.0, 1.0, 0.0);
        shape.outline_between(0.2, 0.8).unwrap()
    }

    #[test]
    fn push_out_leaves_a_disk_tangent() {
        let square = square(1.0);
        for start in [Vec2::new(-0.6, 0.0), Vec2::new(-0.4, 0.0), Vec2::new(0.6, 0.6)] {
            let p = start + square.push_out(start, 0.35).unwrap();
            assert!(square.push_out(p, 0.349).is_none(), "{start} -> {p}");
        }
        assert!(square.push_out(Vec2::new(-1.5, 0.0), 0.35).is_none());
    }

    #[test]
    fn a_shape_of_any_size_pushes_a_disk_by_the_same_rule() {
        for size in [1e-3, 1e-4, 0.0] {
            let post = square(size);
            for start in [Vec2::new(0.1, 0.0), Vec2::new(-0.02, 0.2), Vec2::ZERO] {
                let p = start + post.push_out(start, 0.35).unwrap();
                assert!((p.length() - 0.35).abs() <= size + 1e-6, "{size}: {start} -> {p}");
            }
            assert!(post.push_out(Vec2::new(0.352, 0.0), 0.35).is_none());
        }
        let line = Outline::of_hull(vec![Vec2::NEG_X, Vec2::X]).unwrap();
        assert!(line.push_out(Vec2::X * 1.4, 0.35).is_none(), "beyond its end, not inside");
        let push = line.push_out(Vec2::X * 1.3, 0.35).unwrap();
        assert!(push.distance(Vec2::X * 0.05) < 1e-6, "{push}");
        // A point on a corner, on a side, and on a line without any width.
        for (shape, p) in [(square(1.0), Vec2::splat(0.5)), (square(1.0), Vec2::X * 0.5)]
            .into_iter()
            .chain([(line, Vec2::new(0.3, 0.0))])
        {
            let push = shape.push_out(p, 0.35).unwrap();
            assert!((push.length() - 0.35).abs() < 1e-6, "{p}: {push}");
        }
    }

    #[test]
    fn a_cut_keeps_what_is_thin_and_drops_what_touches() {
        // Any size on the right side of the line stays whole.
        for size in [1.0, 1e-3, 1e-4, 0.0] {
            let away = Vec2::new(-1.0, 0.0);
            assert_eq!(square(size).clip(Vec2::X, away), Some(square(size)));
            assert_eq!(square(size).clip(Vec2::NEG_X, away), None);
        }
        // What is left of a large shape may be a sliver. Its area means nothing.
        let sliver = |depth: f32| square(1.0).clip(Vec2::X, Vec2::new(0.5 - depth, 0.0));
        let (low, high) = sliver(2e-4).unwrap().span(Vec2::X, Vec2::ZERO);
        assert!((high - low - 2e-4).abs() < 1e-6);
        assert_eq!(sliver(5e-5), None, "contact");
        // Cut on every side, a corner is still there.
        let corner = ConvexPolygon::rect(Vec2::splat(0.499), Vec2::splat(2.0));
        assert!(square(1.0).within(&corner).is_some());
        assert!(
            ConvexPolygon::rect(Vec2::splat(-0.5), Vec2::splat(0.5))
                .intersection(&corner)
                .is_none()
        );
    }
}
