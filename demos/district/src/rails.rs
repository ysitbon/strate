//! Edging derived from the barriers that actually stop the explorer.

use glam::{Vec2, Vec3, Vec3Swizzles};
use strate_core::geometry::{OrientedBox, perp};
use strate_core::id::SurfaceId;
use strate_core::structure::{Era, Part, Role, Structure};
use strate_core::surface::WalkMap;

use crate::ways::Edging;

/// Longest run between two posts.
const BAY: f32 = 2.2;
const HEIGHT: f32 = 1.0;

/// Edging parts for one surface. Skips edges already closed by a wall or shared with
/// another floor that carries the edging itself.
pub fn along(map: &WalkMap, structure: &Structure, id: SurfaceId, edging: Edging) -> Vec<Part> {
    let surface = map
        .surface(id)
        .expect("edging belongs to a declared surface");
    let center = surface.boundary.center();
    let mut out = Vec::new();
    for (i, barrier) in map.barriers(id).iter().enumerate() {
        let [a, b] = barrier.ends;
        let length = a.xz().distance(b.xz());
        if length < 0.3 {
            continue;
        }
        let mut outward = perp((b - a).xz() / length);
        if outward.dot(center - a.xz()) > 0.0 {
            outward = -outward;
        }
        let bays = (length / BAY).ceil();
        for bay in 0..bays as u32 {
            let from = a.lerp(b, bay as f32 / bays);
            let to = a.lerp(b, (bay + 1) as f32 / bays);
            if closed_already(map, structure, id, (from + to) * 0.5, outward) {
                continue;
            }
            let mut push = |piece: &str, role: Role, shape: OrientedBox| {
                let name = format!("edging/{}/{i}/{bay}/{piece}", surface.name);
                out.push(Part::new(name, "walkways", Era(0), role, shape));
            };
            match edging {
                Edging::Rail => {
                    let shift = Vec3::new(outward.x, 0.0, outward.y) * 0.06;
                    let (from, to) = (from + shift, to + shift);
                    for (piece, foot) in [("post", from), ("end", to)] {
                        if piece == "end" && bay + 1 < bays as u32 {
                            continue;
                        }
                        push(
                            piece,
                            Role::Trim,
                            OrientedBox::beam(
                                foot - Vec3::Y * 0.35,
                                foot + Vec3::Y * HEIGHT,
                                0.12,
                                0.12,
                            ),
                        );
                    }
                    for (piece, height) in [("top", HEIGHT), ("middle", 0.5)] {
                        let lift = Vec3::Y * height;
                        push(
                            piece,
                            Role::Trim,
                            OrientedBox::beam(from + lift, to + lift, 0.1, 0.1),
                        );
                    }
                }
                Edging::Parapet => {
                    let shift = Vec3::new(outward.x, 0.0, outward.y) * 0.15;
                    let middle = Vec3::Y * (HEIGHT - 0.5) * 0.5;
                    let (from, to) = (from + shift + middle, to + shift + middle);
                    push(
                        "wall",
                        Role::Trim,
                        OrientedBox::beam(from, to, 0.3, HEIGHT + 0.5),
                    );
                }
                Edging::None => {}
            }
        }
    }
    out
}

fn closed_already(
    map: &WalkMap,
    structure: &Structure,
    id: SurfaceId,
    middle: Vec3,
    outward: Vec2,
) -> bool {
    let outside = middle.xz() + outward * 0.3;
    let walled = structure
        .solids()
        .blocks_body(outside, 0.1, middle.y + 0.45, middle.y + 1.0);
    let shared = map.surfaces().iter().any(|other| {
        other.id < id
            && other.boundary.contains(outside, 0.0)
            && (other.height_at(outside) - middle.y).abs() < 0.3
    });
    walled || shared
}
