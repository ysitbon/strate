use glam::{Quat, Vec2, Vec3};
use strate_core::geometry::{Bounds, ConvexPolygon, OrientedBox};
use strate_core::structure::{Era, Part, Role};

pub fn rect(x: [f32; 2], z: [f32; 2]) -> ConvexPolygon {
    ConvexPolygon::rect(Vec2::new(x[0], z[0]), Vec2::new(x[1], z[1]))
}

/// An axis-aligned part of the building `house`.
pub fn part(name: &str, role: Role, x: [f32; 2], z: [f32; 2], y: [f32; 2]) -> Part {
    let bounds = Bounds::new(Vec3::new(x[0], y[0], z[0]), Vec3::new(x[1], y[1], z[1]));
    Part::new(name, "house", Era(0), role, OrientedBox::from_bounds(bounds))
}

/// A part of any size and orientation around its center.
pub fn turned(name: &str, role: Role, center: Vec3, size: Vec3, rotation: Quat) -> Part {
    Part::new(name, "house", Era(0), role, OrientedBox { center, half: size * 0.5, rotation })
}
