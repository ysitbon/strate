//! Free height above a floor, down to the lowest solid of any kind.

use glam::{Vec2, Vec3Swizzles};

use crate::contract::cover::{lowest_over, parts_over, remove};
use crate::geometry::{ConvexPolygon, perp};
use crate::structure::Structure;
use crate::surface::{Surface, WalkMap};

/// Higher than anything built.
pub(super) const SKY: f32 = 1e5;

/// Lowest free height over a surface, measured from the walking line. Zero when something
/// rises from the floor.
///
/// Exact for any solid and any slope. Only a strip of width `edging` along the closed edges is
/// left out, for the rails and jambs that stand there. Open portals have no such strip.
#[must_use]
pub fn headroom(
    structure: &Structure,
    map: &WalkMap,
    surface: &Surface,
    step: f32,
    edging: f32,
) -> f32 {
    let mut pieces = vec![surface.boundary.clone()];
    for barrier in map.barriers(surface.id) {
        let [a, b] = barrier.ends.map(|e| e.xz());
        remove(&mut pieces, &strip(a, b, surface.boundary.center(), edging));
    }
    let floor = surface.plane();
    let low = surface.elevation_range().0;
    let near: Vec<_> = parts_over(structure, &surface.boundary, (low + step, SKY)).collect();
    let mut lowest = f32::INFINITY;
    for part in near {
        for piece in &pieces {
            if let Some(found) = lowest_over(&part.shape, piece, floor, step) {
                lowest = lowest.min(found);
            }
        }
    }
    if lowest <= step + 1e-3 { 0.0 } else { lowest }
}

/// The band of a given width along one edge, on the side of `inside`.
fn strip(a: Vec2, b: Vec2, inside: Vec2, width: f32) -> ConvexPolygon {
    let normal = perp((b - a).normalize());
    let normal = if normal.dot(inside - a) < 0.0 { -normal } else { normal };
    let outward = normal * -0.01;
    let inward = normal * width;
    ConvexPolygon::new(vec![a + outward, b + outward, b + inward, a + inward])
        .expect("a barrier has a length")
}
