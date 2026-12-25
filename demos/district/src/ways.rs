//! Authoring helpers for landings and the strips that join them.

use glam::{Vec2, Vec3};
use strate_core::geometry::ConvexPolygon;
use strate_core::surface::{Surface, WalkPlan};

/// What closes the open sides of a walkway where no wall already does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Edging {
    /// Slender posts and rails.
    Rail,
    /// A solid waist-high wall.
    Parapet,
    /// Built separately, for example by a truss or an interior wall.
    None,
}

pub struct Way {
    pub name: String,
    pub edging: Edging,
    /// Thickness of the plate under the surface.
    pub thickness: f32,
}

#[derive(Default)]
pub struct Ways {
    pub plan: WalkPlan,
    pub ways: Vec<Way>,
}

impl Ways {
    pub fn surface(&mut self, surface: Surface, edging: Edging, thickness: f32) {
        self.ways.push(Way {
            name: surface.name.clone(),
            edging,
            thickness,
        });
        self.plan.add(surface);
    }

    pub fn floor(&mut self, name: &str, outline: ConvexPolygon, level: f32, edging: Edging) {
        self.surface(Surface::flat(name, outline, level), edging, 0.5);
    }

    /// A strip between two landings, linked at both ends. `a` and `b` are its end centers.
    pub fn strip(
        &mut self,
        name: &str,
        (from, to): (&str, &str),
        a: impl Into<Vec3>,
        b: impl Into<Vec3>,
        width: f32,
        edging: Edging,
    ) {
        self.surface(Surface::ramp(name, a.into(), b.into(), width), edging, 0.5);
        self.plan.link(from, name);
        self.plan.link(name, to);
    }
}

/// Square plan outline around a center.
pub fn square(x: f32, z: f32, size: f32) -> ConvexPolygon {
    rect(x, z, size, size)
}

pub fn rect(x: f32, z: f32, width: f32, depth: f32) -> ConvexPolygon {
    let half = Vec2::new(width, depth) * 0.5;
    let center = Vec2::new(x, z);
    ConvexPolygon::rect(center - half, center + half)
}

/// Cuts one corner of a square plaza so that a strip can leave along its diagonal.
/// The new edge has the given width and faces `direction`.
pub fn chamfer(outline: &ConvexPolygon, direction: Vec2, width: f32) -> ConvexPolygon {
    let outward = direction.normalize();
    let corner = outline
        .points()
        .iter()
        .map(|p| outward.dot(*p))
        .fold(f32::MIN, f32::max);
    outline
        .clip(-outward, -(corner - width * 0.5))
        .expect("the chamfer is smaller than the plaza")
}

/// Steps in a flight, from the rise alone. Shared by the mesh and the tests.
#[must_use]
pub fn step_count(rise: f32) -> u32 {
    (rise.abs() / 0.18 - 1e-3).ceil().max(1.0) as u32
}
