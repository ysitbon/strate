//! What carries a street that rests on the ground: the made ground under it, and its curbs.
//!
//! A street of any outline gets a plate that stays inside that outline. Its bounding box would
//! stand over whatever lies beside and lower, where nobody could see it.

use glam::{Vec2, Vec3, Vec3Swizzles};
use strate_core::geometry::{ConvexPolygon, OrientedBox, perp};
use strate_core::structure::{Era, Part, Role};
use strate_core::surface::{Surface, WalkMap};

use crate::site::{is_aligned, main_axis, plate};
use crate::ways::Way;

/// Longest piece of ground under one level.
const PIECE: f32 = 1.5;
/// How far the ground stays below the lowest point of the paving over it. Less than the
/// thickness of a plate, so that the plate rests in it.
const COVER: f32 = 0.25;
const CURB: f32 = 0.3;

/// Plate, ground, and curbs of one street, down to `bottom`.
pub fn under(map: &WalkMap, surface: &Surface, way: &Way, bottom: f32) -> Vec<Part> {
    let mut out = vec![inner_plate(surface, way.thickness)];
    let mut push = |kind: &str, i: usize, role: Role, shape: OrientedBox| {
        let name = format!("{kind}/{}/{i}", surface.name);
        out.push(Part::new(name, "ground", Era(0), role, shape));
    };
    for (i, (center, size, top)) in pieces(surface).into_iter().enumerate() {
        let along = main_axis(surface);
        let yaw = -along.y.atan2(along.x);
        let shape = OrientedBox::upright(center, size, bottom, top, yaw);
        push("bed", i, Role::Foundation, shape);
    }
    // The ground stops short of a slanted edge. A curb follows it, and carries the parapet.
    let inside = surface.boundary.center();
    for (i, barrier) in map.barriers(surface.id).iter().enumerate() {
        let [a, b] = barrier.ends;
        if a.distance(b) < 0.3 {
            continue;
        }
        let side = perp((b - a).xz().normalize());
        let side = if side.dot(inside - a.xz()) < 0.0 { -side } else { side };
        let shift = Vec3::new(side.x, 0.0, side.y) * CURB * 0.5 - Vec3::Y * 0.25;
        push("curb", i, Role::Beam, OrientedBox::beam(a + shift, b + shift, CURB, 0.4));
    }
    out
}

/// The plate of a street, no wider than the street itself.
fn inner_plate(surface: &Surface, thickness: f32) -> Part {
    let mut part = plate(surface, thickness);
    if surface.is_flat() && is_aligned(surface) && surface.boundary.points().len() == 4 {
        return part;
    }
    let along = main_axis(surface);
    let (center, size) = surface.boundary.inscribed_rect(along).expect("an axis has a length");
    let end = along * size.x * 0.5;
    let (a, b) = (surface.at(center - end), surface.at(center + end));
    let mut shape = OrientedBox::beam(a, b, size.y, thickness);
    shape.center -= shape.axes()[1] * thickness * 0.5;
    part.shape = shape;
    part
}

/// Rectangles of ground inside a surface, each with its center, size, and top.
fn pieces(surface: &Surface) -> Vec<(Vec2, Vec2, f32)> {
    let axis = main_axis(surface);
    let offsets = surface.boundary.points().iter().map(|p| axis.dot(*p));
    let (start, end) = offsets.fold((f32::MAX, f32::MIN), |(a, b), v| (a.min(v), b.max(v)));
    let whole = surface.is_flat() && is_aligned(surface);
    let count = if whole { 1 } else { ((end - start) / PIECE).ceil() as u32 };
    let piece = |i: u32| {
        let at = |i: u32| start + (end - start) * i as f32 / count as f32;
        let slice = surface.boundary.clip(axis, at(i))?.clip(-axis, -at(i + 1))?;
        let (center, size) = slice.inscribed_rect(axis)?;
        (size.min_element() > 0.05).then(|| (center, size, lowest(surface, &slice) - COVER))
    };
    (0..count).filter_map(piece).collect()
}

fn lowest(surface: &Surface, piece: &ConvexPolygon) -> f32 {
    piece.points().iter().map(|&p| surface.height_at(p)).fold(f32::MAX, f32::min)
}
