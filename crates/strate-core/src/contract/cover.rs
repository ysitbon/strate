//! Exact cover of plan regions, shared by the checks that must not miss anything thin.
//!
//! Coordinates come from sums of `f32`, so faces meant to touch may overlap or part by a hair.
//! Regions shrink and covers grow by half of [`JOINT_TOLERANCE`] each. A seam or a contact
//! narrower than the tolerance therefore disappears, and anything wider is kept, whatever its
//! area. No other threshold is needed.

use glam::Vec3;

use crate::convex::{ConvexSolid, Plane};
use crate::geometry::{Bounds, ConvexPolygon, OrientedBox};
use crate::structure::{Part, Structure};
use crate::tolerance::JOINT_TOLERANCE;

const HALF: f32 = JOINT_TOLERANCE * 0.5;

/// Takes a hole out of every piece.
pub(super) fn remove(pieces: &mut Vec<ConvexPolygon>, hole: &ConvexPolygon) {
    if pieces.iter().any(|p| p.intersection(hole).is_some()) {
        *pieces = pieces.iter().flat_map(|p| p.without(hole)).collect();
    }
}

/// The region without the hair along its edges.
pub(super) fn core(region: &ConvexPolygon) -> Option<ConvexPolygon> {
    region.offset(-HALF)
}

/// Takes covers out of pieces of a [`core`], and closes the seams between them.
pub(super) fn cover(
    pieces: &mut Vec<ConvexPolygon>,
    covers: impl IntoIterator<Item = ConvexPolygon>,
) {
    for grown in covers.into_iter().filter_map(|c| c.offset(HALF)) {
        remove(pieces, &grown);
    }
}

/// What two regions have in common, unless it is only a joint. Most pairs stand far apart, and
/// their bounds settle that without building anything.
pub(super) fn shared(a: &ConvexPolygon, b: &ConvexPolygon) -> Option<ConvexPolygon> {
    let ((a_min, a_max), (b_min, b_max)) = (a.bounds(), b.bounds());
    if (a_max.min(b_max) - a_min.max(b_min)).min_element() <= 0.0 {
        return None;
    }
    core(a)?.intersection(&core(b)?)?;
    a.intersection(b)
}

/// Everything between consecutive levels, however thin. A solid exists at any thickness, so a
/// question about one must not leave anything out.
pub(super) fn intervals(mut levels: Vec<f32>, (low, high): (f32, f32)) -> Vec<(f32, f32)> {
    levels.retain(|y| *y > low && *y < high);
    levels.extend([low, high]);
    levels.sort_by(f32::total_cmp);
    levels.windows(2).map(|w| (w[0], w[1])).filter(|(a, b)| a < b).collect()
}

/// The same without joints, for volumes that are meant to touch.
pub(super) fn stretches(levels: Vec<f32>, range: (f32, f32)) -> Vec<(f32, f32)> {
    let mut out = intervals(levels, range);
    out.retain(|(low, high)| high - low > JOINT_TOLERANCE);
    out
}

/// Parts whose bounds reach a region between two elevations, in stable identity order.
pub(super) fn parts_over<'a>(
    structure: &'a Structure,
    region: &ConvexPolygon,
    (low, high): (f32, f32),
) -> impl Iterator<Item = &'a Part> + use<'a> {
    let (min, max) = region.bounds();
    let request = Bounds { min: Vec3::new(min.x, low, min.y), max: Vec3::new(max.x, high, max.y) };
    structure.solids().parts_near(&request, 0.0).into_iter().filter_map(|id| structure.part(id))
}

/// Lowest point of a solid over a region, measured from a floor. What stays below `step` does
/// not count, and `None` means that nothing rises above it.
///
/// A solid that passes through the height of the step is as low as the step.
pub(super) fn lowest_over(
    shape: &OrientedBox,
    region: &ConvexPolygon,
    floor: Plane,
    step: f32,
) -> Option<f32> {
    let over = ConvexSolid::from(shape).within(region)?.clip(floor.raised(step))?;
    let heights = over.points().map(|p| floor.height(p));
    let (low, high) = heights.fold((f32::MAX, f32::MIN), |(a, b), h| (a.min(h), b.max(h)));
    // Less than a millimeter above the step is rounding.
    (high > step + 1e-3).then_some(low)
}
