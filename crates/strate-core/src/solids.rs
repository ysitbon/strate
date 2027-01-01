//! Plan grid over solid boxes, used for local collision and contact queries.

use std::collections::HashMap;

use glam::Vec2;

use crate::geometry::{Bounds, OrientedBox};
use crate::id::PartId;

const CELL: f32 = 4.0;

#[derive(Clone, Copy, Debug)]
pub struct Solid {
    pub part: PartId,
    pub shape: OrientedBox,
    pub bounds: Bounds,
}

/// Buckets solids by plan cell. Queries only visit cells near the request.
///
/// Buckets are ordered by identity, so an edited index answers like a rebuilt one.
#[derive(Clone, Debug, Default)]
pub struct SolidIndex {
    cells: HashMap<(i32, i32), Vec<Solid>>,
}

fn cells(bounds: &Bounds, margin: f32) -> impl Iterator<Item = (i32, i32)> + use<> {
    let cell = |v: f32| (v / CELL).floor() as i32;
    let (x0, x1) = (cell(bounds.min.x - margin), cell(bounds.max.x + margin));
    let (z0, z1) = (cell(bounds.min.z - margin), cell(bounds.max.z + margin));
    (x0..=x1).flat_map(move |x| (z0..=z1).map(move |z| (x, z)))
}

impl SolidIndex {
    pub fn insert(&mut self, part: PartId, shape: OrientedBox) {
        let bounds = shape.bounds();
        for key in cells(&bounds, 0.0) {
            let bucket = self.cells.entry(key).or_default();
            let at = bucket.partition_point(|s| s.part < part);
            bucket.insert(at, Solid { part, shape, bounds });
        }
    }

    pub fn remove(&mut self, part: PartId, shape: &OrientedBox) {
        for key in cells(&shape.bounds(), 0.0) {
            if let Some(bucket) = self.cells.get_mut(&key) {
                bucket.retain(|s| s.part != part);
            }
        }
    }

    /// Visits solids whose bounds come within `margin` of the request.
    /// A solid spanning several cells may be visited more than once.
    pub fn for_each_near(&self, bounds: &Bounds, margin: f32, mut visit: impl FnMut(&Solid)) {
        for key in cells(bounds, margin) {
            for solid in self.cells.get(&key).into_iter().flatten() {
                if solid.bounds.overlaps(bounds, -margin) {
                    visit(solid);
                }
            }
        }
    }

    /// Parts near the request, sorted and without duplicates.
    #[must_use]
    pub fn parts_near(&self, bounds: &Bounds, margin: f32) -> Vec<PartId> {
        let mut out = Vec::new();
        self.for_each_near(bounds, margin, |s| out.push(s.part));
        out.sort_unstable();
        out.dedup();
        out
    }

    /// Whether a vertical body standing at `p` between two elevations overlaps a solid, however
    /// thin.
    #[must_use]
    pub fn blocks_body(&self, p: Vec2, radius: f32, low: f32, high: f32) -> bool {
        let request = Bounds {
            min: glam::Vec3::new(p.x - radius, low, p.y - radius),
            max: glam::Vec3::new(p.x + radius, high, p.y + radius),
        };
        let mut blocked = false;
        self.for_each_near(&request, 0.0, |solid| {
            let outline = || solid.shape.outline_between(low, high);
            blocked = blocked || outline().is_some_and(|o| o.push_out(p, radius).is_some());
        });
        blocked
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_edited_index_visits_solids_like_a_rebuilt_one() {
        let shape = |x: f32| OrientedBox::upright(Vec2::new(x, 0.0), Vec2::ONE, 0.0, 1.0, 0.0);
        let parts = ["a", "b", "c", "d"].map(PartId::from_name);
        let build = |order: &[usize]| {
            let mut index = SolidIndex::default();
            for &i in order {
                index.insert(parts[i], shape(i as f32 * 0.2));
            }
            index
        };
        let visits = |index: &SolidIndex| {
            let mut out = Vec::new();
            index.for_each_near(&shape(0.0).bounds(), 0.0, |s| out.push(s.part));
            out
        };
        let mut edited = build(&[3, 1, 0, 2]);
        edited.remove(parts[1], &shape(0.2));
        edited.insert(parts[1], shape(0.2));
        assert_eq!(visits(&edited), visits(&build(&[0, 1, 2, 3])));
    }

    #[test]
    fn a_body_is_blocked_by_a_post_of_any_size_at_its_height() {
        for size in [1e-3, 5e-3, 0.011, 0.3] {
            let mut index = SolidIndex::default();
            let post = OrientedBox::upright(Vec2::ZERO, Vec2::splat(size), 0.0, 1.0, 0.3);
            index.insert(PartId::from_name("post"), post);
            let blocks = |x: f32, low: f32| index.blocks_body(Vec2::new(x, 0.0), 0.35, low, 2.0);
            assert_eq!([blocks(0.34, 0.4), blocks(0.36 + size, 0.4)], [true, false], "{size}");
            assert_eq!([blocks(0.0, 0.999), blocks(0.0, 1.0)], [true, false], "{size}");
        }
    }
}
