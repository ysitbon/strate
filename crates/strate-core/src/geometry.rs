//! Convex plan polygons and oriented boxes.
//!
//! A polygon measures an area, and every operation on one drops what has next to none. What is in
//! the way of something is a question for an [`Outline`].

use glam::{Quat, Vec2, Vec3, Vec3Swizzles};

use crate::outline::Outline;

/// Rotates a plan vector by +90° (from +X toward +Z).
#[must_use]
pub fn perp(v: Vec2) -> Vec2 {
    Vec2::new(-v.y, v.x)
}

/// Closest point to `p` on the segment, with its parameter in `0..=1`.
#[must_use]
pub fn closest_on_segment(p: Vec2, a: Vec2, b: Vec2) -> (Vec2, f32) {
    let ab = b - a;
    let length_squared = ab.length_squared();
    if length_squared <= f32::EPSILON {
        return (a, 0.0);
    }
    let t = ((p - a).dot(ab) / length_squared).clamp(0.0, 1.0);
    (a + ab * t, t)
}

/// A convex polygon in plan, wound so that the interior lies on the `perp` side of each edge.
#[derive(Clone, Debug, PartialEq)]
pub struct ConvexPolygon {
    points: Vec<Vec2>,
}

impl ConvexPolygon {
    /// Accepts either winding. Returns `None` for degenerate or non-convex outlines.
    #[must_use]
    pub fn new(mut points: Vec<Vec2>) -> Option<Self> {
        if points.len() < 3 || points.iter().any(|p| !p.is_finite()) {
            return None;
        }
        let area = signed_area(&points);
        if area.abs() < 1e-4 {
            return None;
        }
        if area < 0.0 {
            points.reverse();
        }
        let n = points.len();
        let convex = (0..n).all(|i| {
            let (a, b, c) = (points[i], points[(i + 1) % n], points[(i + 2) % n]);
            (b - a).perp_dot(c - b) >= -1e-4
        });
        convex.then_some(Self { points })
    }

    #[must_use]
    pub fn rect(min: Vec2, max: Vec2) -> Self {
        let (min, max) = (min.min(max), min.max(max));
        Self { points: vec![min, Vec2::new(max.x, min.y), max, Vec2::new(min.x, max.y)] }
    }

    /// Convex hull of a point cloud, without the corners that rounding alone makes. Returns `None`
    /// when it covers less than 1 mm², as collinear points do.
    #[must_use]
    pub fn hull(points: Vec<Vec2>) -> Option<Self> {
        let bounds = points.iter().fold((Vec2::MAX, Vec2::MIN), |(a, b), &p| (a.min(p), b.max(p)));
        let far = bounds.0.abs().max(bounds.1.abs()).max_element();
        Self::hull_within(points, rounding(far, (bounds.1 - bounds.0).length() * 0.5))
    }

    /// The same, for points known to be off by at most `error`.
    fn hull_within(points: Vec<Vec2>, error: f32) -> Option<Self> {
        let hull = without_noise(hull_corners(points), error);
        (hull.len() >= 3 && signed_area(&hull) > 1e-6).then_some(Self { points: hull })
    }

    #[must_use]
    pub fn points(&self) -> &[Vec2] {
        &self.points
    }

    pub fn edges(&self) -> impl Iterator<Item = (Vec2, Vec2)> + '_ {
        let n = self.points.len();
        (0..n).map(move |i| (self.points[i], self.points[(i + 1) % n]))
    }

    #[must_use]
    pub fn area(&self) -> f32 {
        signed_area(&self.points)
    }

    #[must_use]
    pub fn center(&self) -> Vec2 {
        self.points.iter().sum::<Vec2>() / self.points.len() as f32
    }

    #[must_use]
    pub fn bounds(&self) -> (Vec2, Vec2) {
        self.points.iter().fold((Vec2::MAX, Vec2::MIN), |(lo, hi), &p| (lo.min(p), hi.max(p)))
    }

    /// Signed distance to the closest edge line. Positive inside.
    #[must_use]
    pub fn inside_distance(&self, p: Vec2) -> f32 {
        self.edges().map(|(a, b)| perp((b - a).normalize()).dot(p - a)).fold(f32::MAX, f32::min)
    }

    #[must_use]
    pub fn contains(&self, p: Vec2, tolerance: f32) -> bool {
        self.inside_distance(p) >= -tolerance
    }

    /// Points of a square grid anchored to the origin that lie inside the polygon.
    #[must_use]
    pub fn grid(&self, spacing: f32) -> Vec<Vec2> {
        let (min, max) = self.bounds();
        let (from, to) = ((min / spacing).ceil().as_ivec2(), (max / spacing).floor().as_ivec2());
        let rows = (from.y..=to.y).flat_map(|z| (from.x..=to.x).map(move |x| (x, z)));
        rows.map(|(x, z)| Vec2::new(x as f32, z as f32) * spacing)
            .filter(|p| self.contains(*p, 0.0))
            .collect()
    }

    /// Distance from a point to the polygon. Zero inside.
    #[must_use]
    pub fn distance(&self, p: Vec2) -> f32 {
        if self.contains(p, 0.0) {
            return 0.0;
        }
        let edges = self.edges().map(|(a, b)| closest_on_segment(p, a, b).0.distance(p));
        edges.fold(f32::MAX, f32::min)
    }

    /// Distance between two polygons. Zero when they overlap.
    #[must_use]
    pub fn gap(&self, other: &Self) -> f32 {
        if self.intersection(other).is_some() {
            return 0.0;
        }
        let from =
            |a: &Self, b: &Self| a.points.iter().map(|p| b.distance(*p)).fold(f32::MAX, f32::min);
        from(self, other).min(from(other, self))
    }

    /// Keeps the side where `normal · p >= offset`. Returns `None` when less than 0.1 cm² is left,
    /// even if a solid is there.
    #[must_use]
    pub fn clip(&self, normal: Vec2, offset: f32) -> Option<Self> {
        let out = cut(&self.points, |p| normal.dot(p) - offset);
        (out.len() >= 3 && signed_area(&out) > 1e-5).then_some(Self { points: out })
    }

    #[must_use]
    pub fn intersection(&self, other: &Self) -> Option<Self> {
        let mut out = self.clone();
        for (a, b) in other.edges() {
            let n = perp((b - a).normalize());
            out = out.clip(n, n.dot(a))?;
        }
        Some(out)
    }

    /// What is left once `hole` is taken out, as convex pieces that do not overlap.
    #[must_use]
    pub fn without(&self, hole: &Self) -> Vec<Self> {
        if self.intersection(hole).is_none() {
            return vec![self.clone()];
        }
        let mut rest = self.clone();
        let mut out = Vec::new();
        for (a, b) in hole.edges() {
            let n = perp((b - a).normalize());
            let offset = n.dot(a);
            out.extend(rest.clip(-n, -offset));
            match rest.clip(n, offset) {
                Some(inside) => rest = inside,
                None => break,
            }
        }
        out
    }

    /// A large rectangle inside the polygon with two sides along `axis`, as its center and its
    /// size along `axis` and across it. It is not always the largest one.
    ///
    /// Both sizes are finite and positive. No corner leaves the polygon by more than the rounding
    /// of its own position, so a box built on it never stands over what lies beside.
    ///
    /// Returns `None` when `axis` has no direction, or when the polygon is so thin that rounding
    /// hides its inside.
    #[must_use]
    pub fn inscribed_rect(&self, axis: Vec2) -> Option<(Vec2, Vec2)> {
        let along = axis.try_normalize()?;
        let side = perp(along);
        // Measured from a corner, along `axis` and across it. From the origin, a small polygon far
        // away would drown in rounding.
        let origin = self.points[0];
        let local = |p: &Vec2| Vec2::new(along.dot(*p - origin), side.dot(*p - origin));
        let points: Vec<Vec2> = self.points.iter().map(local).collect();
        let limits: Vec<(Vec2, f32)> = edges_of(&points)
            .filter_map(|(a, b)| {
                let inward = perp((b - a).try_normalize()?);
                Some((inward, inward.dot(a)))
            })
            .collect();
        let far = points.iter().map(|p| p.abs().max_element()).fold(0.0, f32::max);
        let slack = rounding(far, far);
        // Every candidate is checked, however it was found.
        let fits = |&(center, size): &(Vec2, Vec2)| {
            let inside = |&(inward, offset): &(Vec2, f32)| {
                inward.dot(center) - offset >= inward.abs().dot(size) * 0.5 - slack
            };
            size.is_finite() && size.min_element() > slack && limits.iter().all(inside)
        };
        let found = rects_between_slices(&points).chain(rect_around_middle(&points, &limits));
        let (center, size) = found
            .filter(fits)
            .max_by(|a, b| a.1.element_product().total_cmp(&b.1.element_product()))?;
        Some((origin + along * center.x + side * center.y, size))
    }

    /// Moves every edge outward by `distance`, or inward when it is negative. Returns `None`
    /// when nothing remains.
    ///
    /// Sharp corners are cut back, so that no point of the result lies farther than
    /// `distance * 2.0.sqrt()` from the original. They still reach farther than `distance`, so a
    /// result cannot decide whether something is that close.
    #[must_use]
    pub fn offset(&self, distance: f32) -> Option<Self> {
        let (min, max) = self.bounds();
        let room = Vec2::splat(distance.max(0.0) * 2.0 + 0.1);
        let mut out = Self::rect(min - room, max + room);
        for (a, b) in self.edges() {
            let n = perp((b - a).normalize());
            out = out.clip(n, n.dot(a) - distance)?;
        }
        let n = self.points.len();
        for i in 0..n {
            let (a, b, c) = (self.points[i], self.points[(i + 1) % n], self.points[(i + 2) % n]);
            let (before, after) = (perp((b - a).normalize()), perp((c - b).normalize()));
            if distance > 0.0 && before.dot(after) < -1e-3 {
                let middle = (before + after).normalize();
                out = out.clip(middle, middle.dot(b) - distance)?;
            }
        }
        Some(out)
    }
}

fn edges_of(points: &[Vec2]) -> impl Iterator<Item = (Vec2, Vec2)> + '_ {
    points.iter().enumerate().map(|(i, &a)| (a, points[(i + 1) % points.len()]))
}

/// Lowest and highest `y` of a convex outline at one `x`. Returns `None` beside it.
fn extent_across(points: &[Vec2], x: f32) -> Option<(f32, f32)> {
    let crossed = edges_of(points).filter_map(|(a, b)| {
        let (from, to) = (a.x - x, b.x - x);
        // A corner on the line counts, and so do both ends of an edge that lies on it.
        if from == 0.0 {
            return Some(a.y);
        }
        (from * to < 0.0).then_some(a.y + (b.y - a.y) * (from / (from - to)))
    });
    let (low, high) = crossed.fold((f32::MAX, f32::MIN), |(l, h), y| (l.min(y), h.max(y)));
    (low <= high).then_some((low, high))
}

/// Rectangles between any two of the slices across `x`, at every sixteenth of the length. A strip
/// that leans may have none: its slices then have nothing in common.
fn rects_between_slices(points: &[Vec2]) -> impl Iterator<Item = (Vec2, Vec2)> {
    const PARTS: usize = 16;
    /// Keeps both ends clear of an edge that lies across `x` up to rounding, in meters.
    const HAIR: f32 = 1e-3;
    let ends = points.iter().fold((f32::MAX, f32::MIN), |(a, b), p| (a.min(p.x), b.max(p.x)));
    let hair = HAIR.min((ends.1 - ends.0) / 64.0);
    let (start, end) = (ends.0 + hair, ends.1 - hair);
    let slices: Vec<(f32, (f32, f32))> = (0..=PARTS)
        .filter_map(|i| {
            let x = start + (end - start) * i as f32 / PARTS as f32;
            Some((x, extent_across(points, x)?))
        })
        .collect();
    // Between two slices, a convex polygon covers at least what both have in common.
    (0..slices.len()).flat_map(move |i| {
        let (from, near) = slices[i];
        let rect = move |&(to, far): &(f32, (f32, f32))| {
            let (low, high) = (near.0.max(far.0), near.1.min(far.1));
            (Vec2::new(from + to, low + high) * 0.5, Vec2::new(to - from, high - low))
        };
        slices[i + 1..].iter().map(rect).collect::<Vec<_>>()
    })
}

/// A rectangle around the middle of a convex outline, whose edges keep the side where
/// `inward · p >= offset`. There is one wherever the middle lies inside.
fn rect_around_middle(points: &[Vec2], limits: &[(Vec2, f32)]) -> Option<(Vec2, Vec2)> {
    let middle = points.iter().sum::<Vec2>() / points.len() as f32;
    let room = |&(inward, offset): &(Vec2, f32)| inward.dot(middle) - offset;
    let reach = points.iter().map(|p| (*p - middle).abs()).fold(Vec2::ZERO, Vec2::max);
    // Each edge proposes the proportions of the largest rectangle that it alone would allow. They
    // are then scaled until every edge agrees.
    let scaled = limits.iter().filter_map(|limit| {
        let half = (Vec2::splat(room(limit) * 0.5) / limit.0.abs()).min(reach);
        let scale = limits.iter().map(|other| room(other) / other.0.abs().dot(half));
        let half = half * scale.fold(f32::MAX, f32::min);
        (half.is_finite() && half.min_element() > 0.0).then_some((middle, half * 2.0))
    });
    scaled.max_by(|a, b| a.1.element_product().total_cmp(&b.1.element_product()))
}

/// Corners of a convex shape where `beyond` is not negative, and points where its edges cross zero.
/// `beyond` has to be the distance to a line. What is left may have any size.
pub(crate) fn cut(points: &[Vec2], beyond: impl Fn(Vec2) -> f32) -> Vec<Vec2> {
    let mut out = Vec::with_capacity(points.len() + 1);
    for (i, &a) in points.iter().enumerate() {
        let b = points[(i + 1) % points.len()];
        let (da, db) = (beyond(a), beyond(b));
        if da >= 0.0 {
            out.push(a);
        }
        if (da > 0.0 && db < 0.0) || (da < 0.0 && db > 0.0) {
            out.push(a + (b - a) * (da / (da - db)));
        }
    }
    out
}

/// Corners of a convex hull in order. Points on one line leave its two ends.
///
/// Only the side to which a corner turns counts here, never how far. Points that are aligned up to
/// rounding are sorted by what rounding left, so they may run back and forth along their line. The
/// far end of that line then turns by next to nothing, and is still a corner.
fn hull_corners(mut points: Vec<Vec2>) -> Vec<Vec2> {
    // Both zeros are the same place, and `total_cmp` puts one before the other. Adding zero makes
    // them positive, and leaves any other number as it is.
    points.iter_mut().for_each(|p| *p += Vec2::ZERO);
    points.sort_by(|a, b| a.x.total_cmp(&b.x).then(a.y.total_cmp(&b.y)));
    let mut hull: Vec<Vec2> = Vec::with_capacity(points.len() + 1);
    for pass in 0..2 {
        let floor = hull.len();
        for &p in &points {
            while hull.len() >= floor + 2 {
                let (a, b) = (hull[hull.len() - 2], hull[hull.len() - 1]);
                if (b - a).perp_dot(p - b) > 0.0 {
                    break;
                }
                hull.pop();
            }
            hull.push(p);
        }
        hull.pop();
        if pass == 0 {
            points.reverse();
        }
    }
    hull
}

/// How far the corner of a box may lie from where it belongs in plan, when its center is at most
/// `far` from the origin along an axis, and its corners `size` from its center.
///
/// Turning a corner costs at most a few steps of an `f32` of its distance to the center, and moving
/// or cutting it one or two of its position. This bounds both, and compares to no dimension of a
/// scene.
fn rounding(far: f32, size: f32) -> f32 {
    f32::EPSILON * (2.0 * far + 8.0 * size)
}

/// Leaves out the corners of a hull that lie within `error` of the side that remains without them.
///
/// The distance is taken to the side and not to its line, so the end of a side always stays. Two
/// corners that should be one would leave an edge between them in any direction, and
/// [`offset`](ConvexPolygon::offset) would cut the corner back along it.
fn without_noise(hull: Vec<Vec2>, error: f32) -> Vec<Vec2> {
    // The first corner may be noise too. The round that counts starts from one that stays.
    let Some(&start) = corners_that_count(&hull, 0, error).get(1) else { return Vec::new() };
    let mut kept = corners_that_count(&hull, start, error);
    if kept.len() == hull.len() {
        return hull;
    }
    kept.sort_unstable();
    kept.into_iter().map(|i| hull[i]).collect()
}

/// Indices of the corner at `start`, and of those farther than `error` from the side between the
/// corners kept before and after them.
fn corners_that_count(hull: &[Vec2], start: usize, error: f32) -> Vec<usize> {
    let corner = |step: usize| hull[(start + step) % hull.len()];
    let mut out = Vec::with_capacity(hull.len());
    let mut last = 0;
    for step in 0..hull.len() {
        let (from, to) = (corner(last), corner(step + 1));
        // Measured from one end, so that distances do not drown in the position.
        let off =
            |p: Vec2| closest_on_segment(p - from, Vec2::ZERO, to - from).0.distance(p - from);
        if step == 0 || (last + 1..=step).any(|between| off(corner(between)) > error) {
            out.push((start + step) % hull.len());
            last = step;
        }
    }
    out
}

/// Measured from the first point. From the origin, the area of a small polygon far away would
/// drown in rounding.
fn signed_area(points: &[Vec2]) -> f32 {
    let Some((&first, rest)) = points.split_first() else { return 0.0 };
    rest.windows(2).map(|w| (w[0] - first).perp_dot(w[1] - first)).sum::<f32>() * 0.5
}

/// Axis-aligned bounds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bounds {
    pub min: Vec3,
    pub max: Vec3,
}

impl Bounds {
    #[must_use]
    pub fn new(a: Vec3, b: Vec3) -> Self {
        Self { min: a.min(b), max: a.max(b) }
    }

    /// True when both bounds overlap by more than `margin` on every axis.
    /// A negative margin also accepts bounds separated by up to that distance.
    #[must_use]
    pub fn overlaps(&self, other: &Self, margin: f32) -> bool {
        (self.max.min(other.max) - self.min.max(other.min)).min_element() > margin
    }
}

/// A solid box in any orientation.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OrientedBox {
    pub center: Vec3,
    pub half: Vec3,
    pub rotation: Quat,
}

impl OrientedBox {
    #[must_use]
    pub fn from_bounds(bounds: Bounds) -> Self {
        Self {
            center: (bounds.min + bounds.max) * 0.5,
            half: (bounds.max - bounds.min) * 0.5,
            rotation: Quat::IDENTITY,
        }
    }

    /// A vertical box between two elevations, turned by `yaw` radians around its center.
    #[must_use]
    pub fn upright(center: Vec2, size: Vec2, base: f32, top: f32, yaw: f32) -> Self {
        Self {
            center: Vec3::new(center.x, (base + top) * 0.5, center.y),
            half: Vec3::new(size.x, top - base, size.y) * 0.5,
            rotation: if yaw == 0.0 { Quat::IDENTITY } else { Quat::from_rotation_y(yaw) },
        }
    }

    /// A bar whose axis runs from `a` to `b`. `width` is horizontal, `depth` is the other side.
    #[must_use]
    pub fn beam(a: Vec3, b: Vec3, width: f32, depth: f32) -> Self {
        let axis = b - a;
        let x = axis.normalize();
        let side =
            if x.xz().length_squared() < 1e-6 { Vec3::Z } else { x.cross(Vec3::Y).normalize() };
        let up = side.cross(x);
        Self {
            center: (a + b) * 0.5,
            half: Vec3::new(axis.length(), depth, width) * 0.5,
            rotation: Quat::from_mat3(&glam::Mat3::from_cols(x, up, side)),
        }
    }

    #[must_use]
    pub fn axes(&self) -> [Vec3; 3] {
        [self.rotation * Vec3::X, self.rotation * Vec3::Y, self.rotation * Vec3::Z]
    }

    /// Whether the box leans by less than 1.4 mm per meter. Close enough to draw it, and not to tell
    /// which part of it lies between two elevations, nor how large that part is.
    #[must_use]
    pub fn is_upright(&self) -> bool {
        (self.rotation * Vec3::Y).y > 0.999_999
    }

    /// Whether every face is level or plumb, so that the box has the same outline at any height.
    ///
    /// This is exact. However little a box leans, heights vary along its faces by that much times
    /// their length, which may be more than its thickness. Those boxes have to be cut.
    fn turns_about_vertical(&self) -> bool {
        self.rotation.x == 0.0 && self.rotation.z == 0.0
    }

    #[must_use]
    pub fn is_axis_aligned(&self) -> bool {
        self.rotation == Quat::IDENTITY
    }

    #[must_use]
    pub fn bounds(&self) -> Bounds {
        let [x, y, z] = self.axes();
        let extent = x.abs() * self.half.x + y.abs() * self.half.y + z.abs() * self.half.z;
        Bounds { min: self.center - extent, max: self.center + extent }
    }

    /// Corner `i` uses bits 0, 1, and 2 to select the positive X, Y, and Z sides.
    #[must_use]
    pub fn corners(&self) -> [Vec3; 8] {
        std::array::from_fn(|i| {
            let side = |bit: usize| if i >> bit & 1 == 1 { 1.0 } else { -1.0 };
            self.center + self.rotation * (self.half * Vec3::new(side(0), side(1), side(2)))
        })
    }

    /// Gap between two boxes along their best separating axis. Zero or negative when they touch.
    #[must_use]
    pub fn separation(&self, other: &Self) -> f32 {
        let (a, b) = (self.axes(), other.axes());
        let offset = other.center - self.center;
        let reach = |axes: &[Vec3; 3], half: Vec3, l: Vec3| {
            axes[0].dot(l).abs() * half.x
                + axes[1].dot(l).abs() * half.y
                + axes[2].dot(l).abs() * half.z
        };
        let gap =
            |l: Vec3| offset.dot(l).abs() - reach(&a, self.half, l) - reach(&b, other.half, l);
        let mut widest = f32::MIN;
        for axis in a.iter().chain(&b) {
            widest = widest.max(gap(*axis));
        }
        for u in &a {
            for v in &b {
                let cross = u.cross(*v);
                if cross.length_squared() > 1e-6 {
                    widest = widest.max(gap(cross.normalize()));
                }
            }
        }
        widest
    }

    /// Lowest and highest elevations of the box over a plan position.
    #[must_use]
    pub fn span_over(&self, p: Vec2) -> Option<(f32, f32)> {
        let inverse = self.rotation.inverse();
        let start = inverse * (Vec3::new(p.x, 0.0, p.y) - self.center);
        let up = inverse * Vec3::Y;
        let (mut low, mut high) = (f32::MIN, f32::MAX);
        for i in 0..3 {
            if up[i].abs() < 1e-6 {
                if start[i].abs() > self.half[i] {
                    return None;
                }
                continue;
            }
            let t0 = (-self.half[i] - start[i]) / up[i];
            let t1 = (self.half[i] - start[i]) / up[i];
            low = low.max(t0.min(t1));
            high = high.min(t0.max(t1));
        }
        (low < high).then_some((low, high))
    }

    /// Whether the segment meets the box after growing it by `inflate` on every side.
    #[must_use]
    pub fn meets_segment(&self, from: Vec3, to: Vec3, inflate: f32) -> bool {
        self.crossing(from, to, inflate).is_some()
    }

    /// The shares of a segment between which it runs through the box, grown the same way.
    #[must_use]
    pub fn crossing(&self, from: Vec3, to: Vec3, inflate: f32) -> Option<[f32; 2]> {
        let inverse = self.rotation.inverse();
        let start = inverse * (from - self.center);
        let delta = inverse * (to - from);
        let half = self.half + Vec3::splat(inflate);
        let (mut enter, mut exit) = (0.0_f32, 1.0_f32);
        for i in 0..3 {
            if delta[i].abs() < 1e-7 {
                if start[i].abs() > half[i] {
                    return None;
                }
                continue;
            }
            let t0 = (-half[i] - start[i]) / delta[i];
            let t1 = (half[i] - start[i]) / delta[i];
            enter = enter.max(t0.min(t1));
            exit = exit.min(t0.max(t1));
            if enter > exit {
                return None;
            }
        }
        Some([enter, exit])
    }

    /// Area in plan of the part of the box lying between two elevations. A box that leans is cut,
    /// however little: over 10 m, a lean of 1 mm per meter decides which half is at a given height.
    ///
    /// Returns `None` for an area under 1 cm², or 1 mm² when the box leans, so the absence of a
    /// footprint does not mean that nothing is there. Ask [`outline_between`](Self::outline_between)
    /// for that.
    #[must_use]
    pub fn footprint_between(&self, low: f32, high: f32) -> Option<ConvexPolygon> {
        let bounds = self.bounds();
        if bounds.max.y <= low || bounds.min.y >= high {
            return None;
        }
        if self.turns_about_vertical() {
            let corners = self.corners();
            let [a, b, c, d] = [0, 1, 5, 4].map(|i: usize| corners[i].xz());
            return ConvexPolygon::new(vec![a, b, c, d]);
        }
        let far = self.center.xz().abs().max_element();
        ConvexPolygon::hull_within(
            self.points_between(low, high),
            rounding(far, self.half.length()),
        )
    }

    /// Outline in plan of the part of the box lying between two elevations, however thin. Returns
    /// `None` only when no part of it is there. Touching either elevation does not count.
    #[must_use]
    pub fn outline_between(&self, low: f32, high: f32) -> Option<Outline> {
        let bounds = self.bounds();
        if bounds.max.y <= low || bounds.min.y >= high {
            return None;
        }
        if self.turns_about_vertical() {
            let corners = self.corners();
            return Some(Outline::of_box([0, 1, 5, 4].map(|i: usize| corners[i].xz())));
        }
        Outline::of_hull(hull_corners(self.points_between(low, high)))
    }

    /// Corners between two elevations, and points where edges cross either one.
    fn points_between(&self, low: f32, high: f32) -> Vec<Vec2> {
        let corners = self.corners();
        let mut points = Vec::with_capacity(32);
        points.extend(corners.iter().filter(|c| c.y >= low && c.y <= high).map(|c| c.xz()));
        for i in 0..8_usize {
            for bit in 0..3 {
                let j = i | 1 << bit;
                if j == i {
                    continue;
                }
                let (a, b) = (corners[i], corners[j]);
                for level in [low, high] {
                    if (a.y - level) * (b.y - level) < 0.0 {
                        points.push(a.lerp(b, (level - a.y) / (b.y - a.y)).xz());
                    }
                }
            }
        }
        points
    }

    #[must_use]
    pub fn footprint(&self) -> Option<ConvexPolygon> {
        self.footprint_between(f32::MIN, f32::MAX)
    }

    /// Splits an axis-aligned box at the faces of `region` and drops what lies inside.
    /// Each remaining fragment keeps a stable label. Returns `None` when nothing is removed.
    #[must_use]
    pub fn subtract(&self, region: &Bounds) -> Option<Vec<(&'static str, Self)>> {
        debug_assert!(self.is_axis_aligned(), "cuts are expressed in box axes");
        let whole = self.bounds();
        if !whole.overlaps(region, 1e-3) {
            return None;
        }
        let mut rest = whole;
        let mut out = Vec::with_capacity(6);
        // Horizontal cuts first, so the piece above an opening still spans both jambs.
        for (axis, below, above) in
            [(1, "below", "above"), (0, "west", "east"), (2, "north", "south")]
        {
            if region.min[axis] > rest.min[axis] + 1e-3 {
                let mut piece = rest;
                piece.max[axis] = region.min[axis];
                rest.min[axis] = region.min[axis];
                out.push((below, Self::from_bounds(piece)));
            }
            if region.max[axis] < rest.max[axis] - 1e-3 {
                let mut piece = rest;
                piece.min[axis] = region.max[axis];
                rest.max[axis] = region.max[axis];
                out.push((above, Self::from_bounds(piece)));
            }
        }
        Some(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cube(center: Vec3) -> OrientedBox {
        OrientedBox { center, half: Vec3::splat(0.5), rotation: Quat::IDENTITY }
    }

    #[test]
    fn an_inscribed_rectangle_never_leaves_its_polygon() {
        let outlines = [
            vec![Vec2::ZERO, Vec2::new(6.0, 0.0), Vec2::new(6.0, 4.0), Vec2::new(0.0, 4.0)],
            vec![Vec2::ZERO, Vec2::new(8.0, 1.0), Vec2::new(3.0, 6.0)],
            vec![Vec2::new(-4.0, 0.0), Vec2::ZERO, Vec2::new(-1.0, 9.0), Vec2::new(-3.0, 8.0)],
        ];
        for outline in outlines {
            let polygon = ConvexPolygon::new(outline).unwrap();
            for turn in 0..16 {
                let axis = Vec2::from_angle(turn as f32 * 0.4);
                let (center, size) = polygon.inscribed_rect(axis).unwrap();
                let (along, side) = (axis * size.x * 0.5, perp(axis) * size.y * 0.5);
                let corners = [along + side, along - side, side - along, -along - side];
                assert!(corners.iter().all(|c| polygon.contains(center + *c, 1e-3)));
                // Half of a triangle is the most that a rectangle takes of it, along its best axis.
                assert!(size.element_product() > 0.2 * polygon.area(), "{turn}: {size}");
            }
            assert!(polygon.inscribed_rect(Vec2::ZERO).is_none());
        }
        let hall = ConvexPolygon::rect(Vec2::ZERO, Vec2::new(6.0, 4.0));
        let (center, size) = hall.inscribed_rect(Vec2::X).unwrap();
        assert!(center.distance(Vec2::new(3.0, 2.0)) < 1e-2);
        assert!((size - Vec2::new(6.0, 4.0)).length() < 1e-2);
    }

    /// Checks everything that [`ConvexPolygon::inscribed_rect`] promises, and returns the size.
    fn checked_rect(polygon: &ConvexPolygon, axis: Vec2) -> Vec2 {
        let found = polygon.inscribed_rect(axis);
        let (center, size) = found.unwrap_or_else(|| panic!("nothing along {axis} in {polygon:?}"));
        assert!(center.is_finite() && size.is_finite(), "{center} {size} in {polygon:?}");
        assert!(size.min_element() > 0.0, "{size} along {axis} in {polygon:?}");
        let along = axis.normalize();
        let (ahead, aside) = (along * size.x * 0.5, perp(along) * size.y * 0.5);
        let (min, max) = polygon.bounds();
        let far = min.abs().max(max.abs()).max_element();
        for corner in [ahead + aside, ahead - aside, aside - ahead, -ahead - aside] {
            let out = -polygon.inside_distance(center + corner);
            assert!(out <= rounding(far, min.distance(max)), "{out} m out of {polygon:?}");
        }
        size
    }

    /// The same outline turned and moved, far enough for rounding to count.
    fn placed(outline: &[[f32; 2]], turn: f32, at: Vec2) -> ConvexPolygon {
        let points = outline.iter().map(|p| at + Vec2::from_angle(turn).rotate(Vec2::from(*p)));
        ConvexPolygon::new(points.collect()).unwrap()
    }

    /// No two of its sixteenths have a place across the axis in common.
    const SLANTED_STRIP: [[f32; 2]; 4] = [[0.0, 0.0], [16.0, 16.0], [16.0, 16.5], [0.0, 0.5]];

    #[test]
    fn a_slanted_strip_holds_a_rectangle() {
        let strip = placed(&SLANTED_STRIP, 0.0, Vec2::ZERO);
        let size = checked_rect(&strip, Vec2::X);
        // The best one is 25 cm on each side.
        assert!(size.element_product() > 0.5 * 0.0625, "{size}");
    }

    #[test]
    fn any_convex_polygon_holds_a_rectangle_along_any_axis() {
        let outlines: [&[[f32; 2]]; 9] = [
            &SLANTED_STRIP,
            // Narrow: a band, a needle, and a strip thinner than the margin kept at both ends.
            &[[0.0, 0.0], [40.0, 0.0], [40.0, 0.02], [0.0, 0.02]],
            &[[0.0, 0.0], [30.0, 0.0], [30.0, 0.04]],
            &[[0.0, 0.0], [1.0, 0.0], [1.0, 0.000_5], [0.0, 0.000_5]],
            // Skewed.
            &[[0.0, 0.0], [6.0, 0.0], [14.0, 3.0], [8.0, 3.0]],
            &[[0.0, 0.0], [9.0, 0.1], [9.2, 0.4], [2.0, 5.0], [0.1, 0.5]],
            // Small: 12 mm on each side, and a triangle of 2 cm.
            &[[0.0, 0.0], [0.012, 0.0], [0.012, 0.012], [0.0, 0.012]],
            &[[0.0, 0.0], [0.02, 0.0], [0.01, 0.02]],
            // With a corner that does not turn.
            &[[0.0, 0.0], [2.0, 0.0], [4.0, 0.0], [4.0, 3.0], [0.0, 3.0]],
        ];
        for outline in outlines {
            for turn in 0..24 {
                let polygon = placed(outline, turn as f32 * 0.27, Vec2::ZERO);
                for axis in 0..48 {
                    checked_rect(&polygon, Vec2::from_angle(axis as f32 * 0.131) * 3.0);
                }
                // The one direction in which a strip is longest, and the one across it.
                for (a, b) in polygon.edges() {
                    checked_rect(&polygon, b - a);
                    checked_rect(&polygon, perp(b - a));
                }
            }
        }
        // Where an `f32` holds only 0.06 mm.
        for outline in [&SLANTED_STRIP[..], outlines[4], outlines[5]] {
            for turn in 0..24 {
                let polygon = placed(outline, turn as f32 * 0.27, Vec2::new(900.0, -700.0));
                (0..48).for_each(|axis| {
                    checked_rect(&polygon, Vec2::from_angle(axis as f32 * 0.131));
                });
            }
        }
    }

    /// A slice at a corner has nothing that crosses it there but the corner itself.
    #[test]
    fn a_slice_through_corners_sees_the_whole_width() {
        // Widest at the eighth of sixteen slices, where its two corners are.
        let diamond = placed(&[[0.0, 0.0], [8.0, -4.0], [16.0, 0.0], [8.0, 4.0]], 0.0, Vec2::ZERO);
        let local: Vec<Vec2> = diamond.points().to_vec();
        assert_eq!(extent_across(&local, 8.0), Some((-4.0, 4.0)));
        assert_eq!(extent_across(&local, 0.0), Some((0.0, 0.0)), "an end that is a corner");
        assert_eq!(extent_across(&local, 16.5), None);
        // One corner on the slice, and an edge across it on the other side.
        let kite = [[0.0, 0.0], [8.0, -4.0], [16.0, 1.0], [0.0, 1.0]].map(Vec2::from);
        assert_eq!(extent_across(&kite, 8.0), Some((-4.0, 1.0)));
        // An end that is an edge.
        let hall = [[0.0, 0.0], [4.0, 0.0], [4.0, 3.0], [0.0, 3.0]].map(Vec2::from);
        for end in [0.0, 4.0] {
            assert_eq!(extent_across(&hall, end), Some((0.0, 3.0)));
        }
        assert!(checked_rect(&diamond, Vec2::X).element_product() > 30.0, "32 m² is the most");
    }

    #[test]
    fn no_rectangle_without_a_direction_or_an_inside() {
        let hall = ConvexPolygon::rect(Vec2::ZERO, Vec2::new(6.0, 4.0));
        for axis in [Vec2::ZERO, Vec2::NAN, Vec2::new(f32::INFINITY, 1.0)] {
            assert_eq!(hall.inscribed_rect(axis), None, "{axis}");
        }
        // 0.1 mm over 1.4 km. What is inside cannot be told from rounding.
        let thread = [[0.0, 0.0], [1e3, 1e3], [1e3, 1_000.000_2], [0.0, 0.000_2]];
        assert_eq!(placed(&thread, 0.0, Vec2::ZERO).inscribed_rect(Vec2::X), None);
    }

    #[test]
    fn a_line_enters_and_leaves_a_turned_box() {
        let wall = OrientedBox {
            half: Vec3::new(2.0, 1.0, 0.5),
            rotation: Quat::from_rotation_y(std::f32::consts::FRAC_PI_2),
            ..cube(Vec3::new(5.0, 0.0, 0.0))
        };
        let line = |y: f32| [Vec3::new(0.0, y, 0.0), Vec3::new(10.0, y, 0.0)];
        let through = |y: f32, inflate: f32| {
            let [from, to] = line(y);
            wall.crossing(from, to, inflate)
        };
        let close = |found: Option<[f32; 2]>, [a, b]: [f32; 2]| {
            found.is_some_and(|[enter, exit]| (enter - a).abs() < 1e-5 && (exit - b).abs() < 1e-5)
        };
        assert!(close(through(0.0, 0.0), [0.45, 0.55]));
        assert!(close(through(1.2, 0.5), [0.4, 0.6]));
        assert_eq!(through(1.2, 0.0), None);
        // A line that starts inside is in from its start.
        assert!(close(wall.crossing(wall.center, line(0.0)[1], 0.0), [0.0, 0.1]));
    }

    #[test]
    fn rotated_boxes_can_share_bounds_without_touching() {
        let a = OrientedBox {
            half: Vec3::new(3.0, 0.2, 0.2),
            rotation: Quat::from_rotation_y(std::f32::consts::FRAC_PI_4),
            ..cube(Vec3::ZERO)
        };
        let b = OrientedBox { center: Vec3::new(1.5, 0.0, 1.5), ..a };
        assert!(a.bounds().overlaps(&b.bounds(), 0.0));
        assert!(a.separation(&b) > 1.0);
        assert!(a.separation(&cube(Vec3::ZERO)) < 0.0);
    }

    #[test]
    fn a_leaning_box_is_measured_over_each_point() {
        let flight = OrientedBox::beam(Vec3::ZERO, Vec3::new(4.0, 3.0, 0.0), 2.0, 0.4);
        let (low, high) = flight.span_over(Vec2::new(2.0, 0.5)).unwrap();
        assert!((low + high - 3.0).abs() < 1e-4 && (high - low - 0.5).abs() < 1e-4, "{low} {high}");
        assert_eq!(flight.span_over(Vec2::new(2.0, 1.5)), None);
        let (low, high) = cube(Vec3::Y).span_over(Vec2::ZERO).unwrap();
        assert!((low - 0.5).abs() < 1e-6 && (high - 1.5).abs() < 1e-6);
    }

    #[test]
    fn subtraction_preserves_volume_around_an_opening() {
        let wall = OrientedBox::from_bounds(Bounds::new(Vec3::ZERO, Vec3::new(6.0, 4.0, 1.0)));
        let door = Bounds::new(Vec3::new(2.0, 0.0, -1.0), Vec3::new(4.0, 3.0, 2.0));
        let pieces = wall.subtract(&door).unwrap();
        let labels: Vec<_> = pieces.iter().map(|(label, _)| *label).collect();
        assert_eq!(labels, ["above", "west", "east"]);
        let volume: f32 = pieces.iter().map(|(_, b)| 8.0 * b.half.element_product()).sum();
        assert!((volume - (24.0 - 6.0)).abs() < 1e-4);
        assert!(wall.subtract(&Bounds::new(Vec3::splat(9.0), Vec3::splat(10.0))).is_none());
    }

    #[test]
    fn a_tilted_beam_only_blocks_the_height_it_occupies() {
        let beam = OrientedBox::beam(Vec3::ZERO, Vec3::new(10.0, 10.0, 0.0), 0.4, 0.4);
        let low = beam.footprint_between(0.0, 2.0).unwrap().bounds();
        assert!(low.1.x < 2.5, "the slice must not cover the whole beam: {low:?}");
        assert!(beam.footprint_between(12.0, 14.0).is_none());
    }

    #[test]
    fn a_hole_leaves_pieces_that_add_up() {
        // Far from the origin, where rounding is at its worst.
        let at = Vec2::new(900.0, -700.0);
        let floor = ConvexPolygon::rect(at, at + Vec2::splat(6.0));
        let turned = [(3.0, 1.0), (5.0, 3.0), (3.0, 5.0), (1.0, 3.0)];
        let hole = ConvexPolygon::new(turned.map(|(x, z)| at + Vec2::new(x, z)).to_vec()).unwrap();
        let pieces = floor.without(&hole);
        let area: f32 = pieces.iter().map(ConvexPolygon::area).sum();
        assert!((area - 28.0).abs() < 1e-2, "{area}");
        assert!(pieces.iter().all(|p| p.intersection(&hole).is_none_or(|s| s.area() < 1e-2)));
        let away = ConvexPolygon::rect(at + Vec2::splat(7.0), at + Vec2::splat(8.0));
        assert_eq!(floor.without(&away).len(), 1, "not cut for nothing");
        assert!(hole.without(&floor).is_empty());
    }

    #[test]
    fn a_hull_keeps_the_ends_of_a_side_and_no_corner_of_rounding() {
        let step = f32::EPSILON;
        // The left side as rounding leaves it: its far end is second from the left.
        let side = [Vec2::new(-step, 0.5), Vec2::ZERO, Vec2::new(step, 1.0)];
        // The opposite corner twice, one step apart.
        let corner = [Vec2::new(1.0, 1.0 - step), Vec2::new(1.0 - step, 1.0)];
        let points: Vec<Vec2> = side.into_iter().chain(corner).chain([Vec2::X]).collect();
        for first in 0..points.len() {
            let mut points = points.clone();
            points.rotate_left(first);
            let hull = ConvexPolygon::hull(points).unwrap();
            assert!((hull.area() - 1.0).abs() < 1e-6 && hull.points().len() == 4, "{hull:?}");
            let grown = hull.offset(0.01).unwrap();
            assert!(grown.contains(Vec2::splat(1.01), 1e-5), "the corner is cut back: {grown:?}");
        }
        // What deviates by more than rounding is a corner, however little it turns.
        let bent = vec![Vec2::ZERO, Vec2::X, Vec2::ONE, Vec2::new(0.5, 1.00001), Vec2::Y];
        assert_eq!(ConvexPolygon::hull(bent).unwrap().points().len(), 5);
        assert_eq!(ConvexPolygon::hull(vec![Vec2::ZERO, Vec2::ONE, Vec2::splat(0.3)]), None);
        assert_eq!(ConvexPolygon::hull(vec![]), None);
    }

    /// A rectangle of 1 by 2 m against both axes, with a point in the middle of its left side.
    const AGAINST_AXES: [Vec2; 5] = [
        Vec2::new(-0.0, 1.0),
        Vec2::new(0.0, 0.0),
        Vec2::new(0.0, 2.0),
        Vec2::new(1.0, 0.0),
        Vec2::new(1.0, 2.0),
    ];

    #[test]
    fn a_hull_reads_both_zeros_as_the_same_place() {
        let hull = ConvexPolygon::hull(AGAINST_AXES.to_vec()).unwrap();
        assert_eq!((hull.points().len(), hull.area()), (4, 2.0), "{hull:?}");
    }

    /// Every order of the points.
    fn orders(points: &[Vec2]) -> Vec<Vec<Vec2>> {
        let Some((&first, rest)) = points.split_first() else { return vec![vec![]] };
        let insert = |order: Vec<Vec2>| {
            (0..=order.len()).map(move |at| [&order[..at], &[first], &order[at..]].concat())
        };
        orders(rest).into_iter().flat_map(insert).collect()
    }

    #[test]
    fn the_signs_of_zeros_and_the_order_of_points_change_no_hull() {
        let bits = |points: &[Vec2]| -> Vec<[u32; 2]> {
            points.iter().map(|p| p.to_array().map(f32::to_bits)).collect()
        };
        let orders = orders(&AGAINST_AXES);
        assert_eq!(orders.len(), 120);
        // Along either axis, and on either side of both.
        for (swapped, x, y) in (0..8).map(|i| (i & 1 != 0, i & 2 != 0, i & 4 != 0)) {
            let side = Vec2::new(if x { -1.0 } else { 1.0 }, if y { -1.0 } else { 1.0 });
            let place = |p: Vec2| if swapped { Vec2::new(p.y, p.x) * side } else { p * side };
            let mut expected = None;
            // Each bit makes one of the five zeros negative.
            for signs in 0..32_u32 {
                let mut zeros = 0..;
                let signed = AGAINST_AXES.map(|p| {
                    Vec2::from(place(p).to_array().map(|v| {
                        let negative = v == 0.0 && signs >> zeros.next().unwrap() & 1 == 1;
                        if v != 0.0 {
                            v
                        } else if negative {
                            -0.0
                        } else {
                            0.0
                        }
                    }))
                });
                for order in &orders {
                    let points: Vec<Vec2> = order
                        .iter()
                        .map(|p| signed[AGAINST_AXES.iter().position(|q| q == p).unwrap()])
                        .collect();
                    // The corners of an outline, and those of an area.
                    let corners = hull_corners(points.clone());
                    let hull = ConvexPolygon::hull(points.clone()).unwrap();
                    assert_eq!((hull.points().len(), hull.area()), (4, 2.0), "{points:?}");
                    assert_eq!(bits(&corners), bits(hull.points()), "{points:?}");
                    let first = expected.get_or_insert_with(|| bits(&corners));
                    assert_eq!(*first, bits(&corners), "{points:?}");
                }
            }
        }
    }

    #[test]
    fn an_offset_moves_edges_without_growing_spikes() {
        let square = ConvexPolygon::rect(Vec2::ZERO, Vec2::splat(2.0));
        assert!((square.offset(0.5).unwrap().area() - 9.0).abs() < 1e-4);
        assert!((square.offset(-0.5).unwrap().area() - 1.0).abs() < 1e-4);
        assert!(square.offset(-1.1).is_none());
        // A plain miter would send the sharp corner ten times farther.
        let blade = vec![Vec2::ZERO, Vec2::new(10.0, -1.0), Vec2::new(10.0, 1.0)];
        let blade = ConvexPolygon::new(blade).unwrap();
        let grown = blade.offset(0.1).unwrap();
        assert!(blade.points().iter().all(|p| grown.contains(*p, -0.09)));
        assert!(grown.points().iter().all(|p| blade.distance(*p) < 0.1415), "{grown:?}");
    }
}
