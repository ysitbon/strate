//! What carries a street that rests on the ground: the made ground under it, and its curbs.
//!
//! The plate and the ground of a street stay inside its outline in plan, down to their lowest
//! corners. Their bounding box, or the underside of a sloping plate, would stand in whatever lies
//! beside and lower, where nobody could see it. Two streets that meet share a line, and nothing
//! of one plate enters the other.
//!
//! Curbs are the only parts meant to reach out. Each follows an edge from inside, and its square
//! ends run into the floor that the street joins, or just past the next curb at a sharp corner.
//! They stay under the paving.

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

/// The plate of a street. Its whole solid stays inside the outline of the street in plan, within
/// the millimeter that [`is_aligned`] tolerates.
///
/// The underside of a sloping plate lies uphill of its top. The top stops short of the uphill end
/// by as much, and the ground under both streets carries the joint. What people see and walk on is
/// the surface itself, which goes on to the end.
fn inner_plate(surface: &Surface, thickness: f32) -> Part {
    let mut part = plate(surface, thickness);
    if surface.is_flat() && is_aligned(surface) && surface.boundary.points().len() == 4 {
        return part;
    }
    let uphill = main_axis(surface);
    let (center, size) = surface
        .boundary
        .inscribed_rect(uphill)
        .unwrap_or_else(|| panic!("street `{}` is too thin for a plate", surface.name));
    let grade = surface.gradient().length();
    let sine = grade / (1.0 + grade * grade).sqrt();
    // A street shorter than that gets a thinner plate, whose top covers half of it.
    let lean = (thickness * sine).min(size.x * 0.5);
    let thickness = if sine > 0.0 { lean / sine } else { thickness };
    let end = uphill * size.x * 0.5;
    let (a, b) = (surface.at(center - end), surface.at(center + end - uphill * lean));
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

#[cfg(test)]
mod tests {
    use super::*;

    /// Rounding, and the margin of [`is_aligned`].
    const EXACT: f32 = 1e-3;

    /// How far the whole solid leaves the outline of its street in plan, bottom corners included.
    fn overhang(surface: &Surface, shape: &OrientedBox) -> f32 {
        let out = shape.corners().map(|c| -surface.boundary.inside_distance(c.xz()));
        out.into_iter().fold(f32::MIN, f32::max)
    }

    /// A street over `plan`, which rises by `grade` toward `uphill`, turned around the origin.
    fn street(plan: &[[f32; 2]], uphill: f32, grade: f32, turn: f32) -> Surface {
        let gradient = Vec2::from_angle(uphill) * grade;
        let corners: Vec<Vec3> = plan
            .iter()
            .map(|p| {
                let (p, turned) = (Vec2::from(*p), Vec2::from_angle(turn).rotate((*p).into()));
                Vec3::new(turned.x, gradient.dot(p), turned.y)
            })
            .collect();
        Surface::sloped("street", &corners).unwrap()
    }

    const PLANS: [&[[f32; 2]]; 5] = [
        // The narrow stretch of the lane.
        &[[0.0, 0.0], [9.2, 0.0], [9.2, 2.75], [0.0, 2.75]],
        // The half of a turn, a trapezoid that narrows, and a stretch that leans.
        &[[0.0, 0.0], [4.0, 0.0], [5.0, 6.5]],
        &[[0.0, 0.0], [6.0, 0.4], [6.0, 2.6], [0.0, 3.4]],
        &[[0.0, 0.0], [5.0, 0.0], [9.0, 4.0], [4.0, 4.0]],
        // Shorter than its plate is thick.
        &[[0.0, 0.0], [0.4, 0.0], [0.4, 3.0], [0.0, 3.0]],
    ];

    #[test]
    fn no_corner_of_a_plate_leaves_its_street() {
        for plan in PLANS {
            for grade in [0.0, 0.01, 0.06, 0.125, 0.14, 0.64, 1.5] {
                for uphill in 0..8 {
                    for turn in 0..8 {
                        let (uphill, turn) = (uphill as f32 * 0.785, turn as f32 * 0.43);
                        let surface = street(plan, uphill, grade, turn);
                        let shape = inner_plate(&surface, 0.5).shape;
                        let label = format!("{plan:?} at {grade} toward {uphill}, turned {turn}");
                        let out = overhang(&surface, &shape);
                        assert!(out <= EXACT, "{out} m out: {label}");
                        assert!(shape.half.min_element() > 0.0, "{:?}: {label}", shape.half);
                        // The corners of its top lie on the paving.
                        for corner in [2, 3, 6, 7].map(|i| shape.corners()[i]) {
                            let over = corner.y - surface.height_at(corner.xz());
                            assert!(over.abs() < EXACT, "{over} m over the paving: {label}");
                        }
                    }
                }
            }
        }
    }

    /// The margin left uphill is what the slope needs, and nothing is lost elsewhere.
    #[test]
    fn a_plate_gives_up_only_what_its_underside_needs() {
        let surface = street(PLANS[0], 0.0, 0.125, 0.0);
        let shape = inner_plate(&surface, 0.5).shape;
        let corners = shape.corners();
        let reach = |on: [usize; 4]| {
            let along = on.map(|i| corners[i].x);
            (along.into_iter().fold(f32::MAX, f32::min), along.into_iter().fold(f32::MIN, f32::max))
        };
        let (top, bottom) = (reach([2, 3, 6, 7]), reach([0, 1, 4, 5]));
        assert!(top.0 < 2e-3 && bottom.1 > 9.2 - 2e-3, "{top:?} {bottom:?}");
        // Half a meter of plate at 12.5 %.
        assert!((bottom.1 - top.1 - 0.062).abs() < 1e-3, "{top:?} {bottom:?}");
        assert!((shape.half.y - 0.25).abs() < 1e-6, "as thick as asked");
    }

    #[test]
    fn no_corner_of_the_ground_leaves_its_street() {
        for plan in PLANS {
            for grade in [0.0, 0.125, 0.64] {
                for turn in 0..8 {
                    let surface = street(plan, 0.9, grade, turn as f32 * 0.43);
                    for (center, size, top) in pieces(&surface) {
                        let along = main_axis(&surface);
                        let yaw = -along.y.atan2(along.x);
                        let bed = OrientedBox::upright(center, size, top - 5.0, top, yaw);
                        assert!(overhang(&surface, &bed) <= EXACT, "{plan:?} at {grade}");
                        let paving = bed.corners().map(|c| surface.height_at(c.xz()));
                        assert!(paving.iter().all(|y| top <= y - COVER + EXACT));
                    }
                }
            }
        }
    }
}
