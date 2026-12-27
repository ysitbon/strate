//! Convex solids cut by planes, for questions that need an exact answer.
//!
//! A cut leaves a convex solid. The lowest point of one, measured from any plane, is one of its
//! corners. What hangs over a region is therefore found without looking at sample points, and
//! nothing is too thin to be seen.

use glam::{Vec3, Vec3Swizzles};

use crate::geometry::{ConvexPolygon, OrientedBox, perp};

/// Points closer than this to a plane lie on it, in meters.
const FLUSH: f32 = 1e-5;

/// A half-space: the points where `normal.dot(p) >= offset`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Plane {
    pub normal: Vec3,
    pub offset: f32,
}

impl Plane {
    #[must_use]
    pub fn height(self, p: Vec3) -> f32 {
        self.normal.dot(p) - self.offset
    }

    /// The same plane, moved by `distance` along its normal.
    #[must_use]
    pub fn raised(self, distance: f32) -> Self {
        Self { offset: self.offset + distance, ..self }
    }

    /// The other side.
    #[must_use]
    pub fn flipped(self) -> Self {
        Self { normal: -self.normal, offset: -self.offset }
    }
}

/// A convex solid, given by the outline of each of its faces.
#[derive(Clone, Debug)]
pub struct ConvexSolid {
    faces: Vec<Vec<Vec3>>,
}

impl From<&OrientedBox> for ConvexSolid {
    fn from(shape: &OrientedBox) -> Self {
        let corners = shape.corners();
        let faces =
            [[0, 2, 6, 4], [1, 3, 7, 5], [0, 1, 5, 4], [2, 3, 7, 6], [0, 1, 3, 2], [4, 5, 7, 6]];
        Self { faces: faces.map(|f: [usize; 4]| f.map(|i| corners[i]).to_vec()).to_vec() }
    }
}

impl ConvexSolid {
    /// Corners. The ones shared by several faces come several times.
    pub fn points(&self) -> impl Iterator<Item = Vec3> + '_ {
        self.faces.iter().flatten().copied()
    }

    /// Keeps what lies in the half-space. Returns `None` when nothing does.
    #[must_use]
    pub fn clip(self, plane: Plane) -> Option<Self> {
        let heights = self.points().map(|p| plane.height(p));
        let (low, high) = heights.fold((f32::MAX, f32::MIN), |(a, b), h| (a.min(h), b.max(h)));
        if high <= FLUSH {
            return None;
        }
        if low >= -FLUSH {
            return Some(self);
        }
        let mut faces = Vec::with_capacity(self.faces.len() + 1);
        let mut rim: Vec<Vec3> = Vec::new();
        for face in &self.faces {
            let mut kept = Vec::with_capacity(face.len() + 1);
            for (i, &a) in face.iter().enumerate() {
                let b = face[(i + 1) % face.len()];
                let (ha, hb) = (plane.height(a), plane.height(b));
                if ha >= 0.0 {
                    kept.push(a);
                }
                if ha == 0.0 {
                    rim.push(a);
                }
                if (ha > 0.0 && hb < 0.0) || (ha < 0.0 && hb > 0.0) {
                    let cut = a.lerp(b, ha / (ha - hb));
                    kept.push(cut);
                    rim.push(cut);
                }
            }
            if kept.len() >= 3 {
                faces.push(kept);
            }
        }
        faces.extend(cap(rim, plane.normal));
        Some(Self { faces })
    }

    /// Keeps what lies over or under a region of the plan.
    #[must_use]
    pub fn within(self, region: &ConvexPolygon) -> Option<Self> {
        region.edges().try_fold(self, |solid, (a, b)| {
            let n = perp((b - a).normalize());
            solid.clip(Plane { normal: Vec3::new(n.x, 0.0, n.y), offset: n.dot(a) })
        })
    }

    /// Outline in plan.
    #[must_use]
    pub fn plan(&self) -> Option<ConvexPolygon> {
        ConvexPolygon::hull(self.points().map(|p| p.xz()).collect())
    }
}

/// The face left by a cut: its corners, in order around their middle.
fn cap(mut rim: Vec<Vec3>, normal: Vec3) -> Option<Vec<Vec3>> {
    let middle = rim.iter().sum::<Vec3>() / rim.len().max(1) as f32;
    let u = normal.normalize().any_orthonormal_vector();
    let v = normal.normalize().cross(u);
    let angle = |p: &Vec3| (v.dot(*p - middle)).atan2(u.dot(*p - middle));
    rim.sort_by(|a, b| angle(a).total_cmp(&angle(b)));
    rim.dedup_by(|a, b| a.distance_squared(*b) < FLUSH * FLUSH);
    (rim.len() >= 3).then_some(rim)
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::{Quat, Vec2};

    const UP: Plane = Plane { normal: Vec3::Y, offset: 0.0 };

    fn block(center: Vec3, size: Vec3, rotation: Quat) -> ConvexSolid {
        ConvexSolid::from(&OrientedBox { center, half: size * 0.5, rotation })
    }

    fn lowest(solid: &ConvexSolid) -> f32 {
        solid.points().map(|p| p.y).fold(f32::INFINITY, f32::min)
    }

    #[test]
    fn a_cut_closes_the_solid_it_opens() {
        let whole = block(Vec3::ZERO, Vec3::splat(4.0), Quat::IDENTITY);
        // A shaft of 1 × 1 m through the middle meets no edge of the cube.
        let core = ConvexPolygon::rect(Vec2::splat(-0.5), Vec2::splat(0.5));
        let core = whole.within(&core).unwrap();
        assert_eq!(lowest(&core), -2.0);
        // Nothing but the caps is left between these two planes.
        let slice = core.clip(UP.raised(0.25)).unwrap().clip(UP.raised(0.5).flipped()).unwrap();
        assert!((lowest(&slice) - 0.25).abs() < 1e-5);
        assert!((slice.plan().unwrap().area() - 1.0).abs() < 1e-4);
        assert!(slice.clip(UP.raised(0.6)).is_none());
    }

    #[test]
    fn the_lowest_point_over_a_region_is_a_corner_of_the_cut() {
        // Leans at 45°: its underside passes through y = x - 0.5 * sqrt(2).
        let rod = OrientedBox::beam(Vec3::ZERO, Vec3::new(4.0, 4.0, 0.0), 1.0, 1.0);
        let region = ConvexPolygon::rect(Vec2::new(2.0, -0.1), Vec2::new(2.2, 0.1));
        let over = ConvexSolid::from(&rod).within(&region).unwrap();
        assert!((lowest(&over) - (2.0 - 0.5_f32.sqrt())).abs() < 1e-4, "{}", lowest(&over));
    }

    /// Compares the exact answer with a dense search, for many directions.
    #[test]
    fn no_sample_is_ever_lower_than_the_exact_answer() {
        let region = ConvexPolygon::rect(Vec2::new(-1.0, -0.6), Vec2::new(0.7, 1.1));
        for i in 0..60 {
            let i = i as f32;
            let turn = Quat::from_euler(glam::EulerRot::YXZ, i * 0.7, i * 0.43, i * 1.1);
            let size = Vec3::new(0.2 + i * 0.05, 0.1 + i * 0.01, 1.5);
            let shape = OrientedBox { center: Vec3::Y * 3.0, half: size * 0.5, rotation: turn };
            let over = ConvexSolid::from(&shape).within(&region);
            let exact = over.map_or(f32::INFINITY, |s| lowest(&s));
            let samples = region.grid(0.02);
            let sampled = samples.iter().filter_map(|p| shape.span_over(*p)).map(|s| s.0);
            let sampled = sampled.fold(f32::INFINITY, f32::min);
            assert!(exact <= sampled + 1e-4, "case {i}: {exact} > {sampled}");
            assert!(sampled - exact < 0.2 || sampled.is_infinite(), "case {i}: too cautious");
        }
    }
}
