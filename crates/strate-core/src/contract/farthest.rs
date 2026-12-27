//! How far a region strays from the closest of several outlines.
//!
//! The distance to one convex outline is a convex function, so over a triangle it is greatest at
//! a corner. The distance to the closest of several is not: it also peaks between them, on an
//! edge or inside the region. Moving the edges of an outline outward does not find these peaks
//! either, because the result reaches farther than intended at every corner.
//!
//! Each triangle therefore gets an upper bound. It is dropped once the bound shows that it holds
//! nothing of interest, and halved otherwise. Points are only evaluated where the answer is still
//! open, and nothing is ever dropped without a proof.

use glam::Vec2;

use crate::geometry::ConvexPolygon;

/// Largest error of a distance found here, in meters.
pub(super) const PRECISION: f32 = 1e-4;

type Triangle = [Vec2; 3];

/// Greatest distance from a point of the region to the closest outline. The region is convex and
/// given by its corners in order. It may be as thin as a line.
///
/// The result belongs to an actual point, so it is never too large. It falls short of the
/// greatest distance by [`PRECISION`] at most, unless that distance is `enough` or less: then the
/// result is only known not to exceed it. Infinite without outlines.
pub(super) fn farthest(region: &[Vec2], outlines: &[&ConvexPolygon], enough: f32) -> f32 {
    if outlines.is_empty() {
        return f32::INFINITY;
    }
    let distance = |p: Vec2| outlines.iter().map(|o| o.distance(p)).fold(f32::MAX, f32::min);
    let mut found = region.iter().map(|p| distance(*p)).fold(0.0, f32::max);
    let mut open: Vec<Triangle> = match *region {
        [] | [_] => vec![],
        [a, b] => vec![[a, b, b]],
        [first, ref rest @ ..] => rest.windows(2).map(|w| [first, w[0], w[1]]).collect(),
    };
    while let Some(triangle) = open.pop() {
        if bound(&triangle, outlines) <= enough.max(found + PRECISION) {
            continue;
        }
        let [a, b, c] = longest_first(triangle);
        let middle = a.midpoint(b);
        // A distance changes no faster than the point moves. The corners, already evaluated,
        // therefore speak for a triangle this small, or for one too small for its coordinates.
        if a.distance(b) <= PRECISION || middle == a || middle == b {
            continue;
        }
        found = found.max(distance(middle));
        open.extend([[a, middle, c], [middle, b, c]]);
    }
    found
}

/// A distance that no point of the triangle exceeds.
///
/// The smaller of two numbers is at most their mean, and the mean of two convex functions is
/// convex. Between two parallel walls the mean is constant, so the bound is exact along the
/// whole line halfway between them, where bounds from one outline would leave everything open.
fn bound(triangle: &Triangle, outlines: &[&ConvexPolygon]) -> f32 {
    let distances: Vec<[f32; 3]> =
        outlines.iter().map(|o| triangle.map(|p| o.distance(p))).collect();
    let mut least = f32::INFINITY;
    for (i, a) in distances.iter().enumerate() {
        // The first partner is the outline itself.
        for b in &distances[i..] {
            let mean = (0..3).map(|k| (a[k] + b[k]) * 0.5).fold(0.0, f32::max);
            least = least.min(mean);
        }
    }
    least
}

/// The same corners, turned so that the longest side comes first.
fn longest_first([a, b, c]: Triangle) -> Triangle {
    let turns = [[a, b, c], [b, c, a], [c, a, b]];
    let length = |t: &Triangle| t[0].distance_squared(t[1]);
    turns.into_iter().max_by(|s, t| length(s).total_cmp(&length(t))).unwrap_or([a, b, c])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn turned_rect(center: Vec2, half: Vec2, angle: f32) -> ConvexPolygon {
        let turn = Vec2::from_angle(angle);
        let corners = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)];
        let place = |(x, z)| center + turn.rotate(Vec2::new(x, z) * half);
        ConvexPolygon::new(corners.map(place).to_vec()).unwrap()
    }

    /// Compares the answer with a dense search, for outlines in many positions.
    #[test]
    fn no_sample_is_ever_farther_than_the_answer() {
        const SPACING: f32 = 0.02;
        for case in 0..60 {
            let t = case as f32;
            let outlines: Vec<ConvexPolygon> = (0..2 + case % 4)
                .map(|i| {
                    let away = Vec2::from_angle(i as f32 * 1.7 + t * 0.61) * (2.0 + t * 0.03);
                    turned_rect(away, Vec2::new(0.8 + t * 0.01, 0.5), t * 0.37 + i as f32)
                })
                .collect();
            let outlines: Vec<&ConvexPolygon> = outlines.iter().collect();
            let region = turned_rect(Vec2::ZERO, Vec2::new(1.8, 0.4 + t * 0.03), t * 0.23);
            let corners = region.points();
            let found = farthest(corners, &outlines, 0.0);
            let near = |p: &Vec2| outlines.iter().map(|o| o.distance(*p)).fold(f32::MAX, f32::min);
            let sampled = region.grid(SPACING).iter().map(near).fold(0.0, f32::max);
            assert!(found >= sampled - PRECISION, "case {case}: {found} < {sampled}");
            // Close to the farthest point there is a sample, unless it sits in a sharp corner.
            assert!(found <= sampled + SPACING * 1.5, "case {case}: {found} > {sampled}");
            // What is of no interest changes the effort, never the verdict.
            assert!(farthest(corners, &outlines, found + 0.01) <= found + PRECISION);
            assert!((farthest(corners, &outlines, found - 0.01) - found).abs() <= PRECISION);
        }
    }

    #[test]
    fn a_long_gap_between_parallel_walls_is_settled_along_its_whole_length() {
        let wall = |x| ConvexPolygon::rect(Vec2::new(x, -50.0), Vec2::new(x + 1.0, 50.0));
        let walls = [wall(-1.0), wall(2.0)];
        let gap = ConvexPolygon::rect(Vec2::new(0.0, -50.0), Vec2::new(2.0, 50.0));
        let found = farthest(gap.points(), &[&walls[0], &walls[1]], 0.0);
        assert!((found - 1.0).abs() <= PRECISION, "{found}");
        assert_eq!(farthest(gap.points(), &[], 0.0), f32::INFINITY);
        // A region without any width peaks between the walls all the same.
        let across = [Vec2::ZERO, Vec2::new(2.0, 0.3)];
        let found = farthest(&across, &[&walls[0], &walls[1]], 0.0);
        assert!((found - 1.0).abs() <= PRECISION, "{found}");
    }
}
