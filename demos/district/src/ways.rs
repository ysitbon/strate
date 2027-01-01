//! Authoring helpers for landings and the strips that join them.

use glam::{Vec2, Vec3};
use strate_core::geometry::ConvexPolygon;
use strate_core::surface::{Surface, WalkPlan};

use crate::site::Span;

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
    /// Height that [`crate::site::Site::carve`] keeps free above it.
    pub clear: f32,
    /// Lowest point of the ground under it. `None` when something else has to carry it.
    pub ground: Option<f32>,
}

/// Height kept free above a walkway unless it asks for something else.
const CLEAR: f32 = 2.7;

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
            clear: CLEAR,
            ground: None,
        });
        self.plan.add(surface);
    }

    pub fn floor(&mut self, name: &str, outline: ConvexPolygon, level: f32, edging: Edging) {
        self.surface(Surface::flat(name, outline, level), edging, 0.5);
    }

    /// A rectangular floor given by its spans. The result can still be adjusted.
    pub fn plate(&mut self, name: &str, x: Span, z: Span, y: f32, edging: Edging) -> &mut Way {
        let outline = ConvexPolygon::rect(Vec2::new(x[0], z[0]), Vec2::new(x[1], z[1]));
        self.surface(Surface::flat(name, outline, y), edging, 0.5);
        self.ways.last_mut().expect("just added")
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
    let corner = outline.points().iter().map(|p| outward.dot(*p)).fold(f32::MIN, f32::max);
    outline.clip(-outward, -(corner - width * 0.5)).expect("the chamfer is smaller than the plaza")
}

/// How a sloped walkway is drawn as steps. Movement follows the slope itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Steps {
    pub risers: u32,
    pub treads: u32,
}

impl Steps {
    /// As many treads as risers, centered on the slope.
    #[must_use]
    pub fn centered(rise: f32) -> Self {
        let risers = (rise.abs() / 0.18 - 1e-3).ceil().max(1.0) as u32;
        Self { risers, treads: risers }
    }

    /// A built stair: the last riser ends on the landing, so there is one tread less.
    #[must_use]
    pub fn built(rise: f32, riser: f32) -> Self {
        let risers = (rise.abs() / riser - 1e-3).ceil().max(2.0) as u32;
        Self { risers, treads: risers - 1 }
    }

    /// Elevation of a tread, as a share of the whole rise.
    #[must_use]
    pub fn level(self, tread: u32) -> f32 {
        let first = if self.treads == self.risers { 0.5 } else { 1.0 };
        (tread as f32 + first) / self.risers as f32
    }
}
