//! Collects building parts, then assembles them with the walkways.

use glam::{Vec2, Vec3};
use strate_core::geometry::{Bounds, OrientedBox};
use strate_core::id::SurfaceId;
use strate_core::structure::{Era, Part, Role, Structure};
use strate_core::surface::{Surface, WalkMap};

use crate::rails;
use crate::ways::{Edging, Ways};

/// Accumulates parts under a current owner and era.
#[derive(Default)]
pub struct Site {
    pub parts: Vec<Part>,
    group: String,
    era: u8,
}

impl Site {
    /// Following parts belong to `group` and were built in `era`.
    pub fn owner(&mut self, group: &str, era: u8) -> &mut Self {
        self.group = group.into();
        self.era = era;
        self
    }

    pub fn shape(&mut self, name: &str, role: Role, shape: OrientedBox) -> &mut Self {
        let name = format!("{}/{name}", self.group);
        self.parts
            .push(Part::new(name, &self.group, Era(self.era), role, shape));
        self
    }

    /// An upright box given by its plan center, plan size, base, and top.
    pub fn block(
        &mut self,
        name: &str,
        role: Role,
        (x, z): (f32, f32),
        (width, depth): (f32, f32),
        (base, top): (f32, f32),
    ) -> &mut Self {
        let bounds = Bounds::new(
            Vec3::new(x - width * 0.5, base, z - depth * 0.5),
            Vec3::new(x + width * 0.5, top, z + depth * 0.5),
        );
        self.shape(name, role, OrientedBox::from_bounds(bounds))
    }

    /// A bar between two points with a horizontal width and a depth across its axis.
    pub fn beam(
        &mut self,
        name: &str,
        role: Role,
        a: impl Into<Vec3>,
        b: impl Into<Vec3>,
        (width, depth): (f32, f32),
    ) -> &mut Self {
        self.shape(
            name,
            role,
            OrientedBox::beam(a.into(), b.into(), width, depth),
        )
    }

    /// A vertical post standing on `foot`, turned to face `along`.
    pub fn post(
        &mut self,
        name: &str,
        role: Role,
        foot: Vec3,
        top: f32,
        (width, depth): (f32, f32),
        along: Vec2,
    ) -> &mut Self {
        let yaw = -along.y.atan2(along.x);
        let center = Vec2::new(foot.x, foot.z);
        let size = Vec2::new(width, depth);
        self.shape(
            name,
            role,
            OrientedBox::upright(center, size, foot.y, top, yaw),
        )
    }

    /// Builds the walk map, then adds plates and edging derived from it.
    pub fn assemble(mut self, ways: Ways) -> (WalkMap, Structure) {
        let map = ways
            .plan
            .build()
            .unwrap_or_else(|e| panic!("walkways: {e}"));
        for way in &ways.ways {
            let surface = map.surface_named(&way.name).expect("declared above");
            self.parts.push(plate(surface, way.thickness));
        }
        let bare = Structure::new(self.parts.iter().cloned())
            .unwrap_or_else(|name| panic!("part `{name}` is declared twice"));
        for way in ways.ways.iter().filter(|w| w.edging != Edging::None) {
            let id = SurfaceId::from_name(&way.name);
            self.parts.extend(rails::along(&map, &bare, id, way.edging));
        }
        let structure = Structure::new(self.parts)
            .unwrap_or_else(|name| panic!("part `{name}` is declared twice"));
        (map, structure)
    }
}

/// The solid plate under a surface. Its top face is the surface itself.
///
/// Chamfered outlines use their bounding rectangle, which is accurate enough for contacts.
/// Visible geometry comes from the surface outline.
fn plate(surface: &Surface, thickness: f32) -> Part {
    let shape = if surface.is_flat() {
        let (min, max) = surface.boundary.bounds();
        let y = surface.center().y;
        OrientedBox::from_bounds(Bounds::new(
            Vec3::new(min.x, y - thickness, min.y),
            Vec3::new(max.x, y, max.y),
        ))
    } else {
        let uphill = surface.gradient().normalize();
        let side = Vec2::new(-uphill.y, uphill.x);
        let points = surface.boundary.points();
        let extent = |axis: Vec2| {
            let offsets = points.iter().map(|p| axis.dot(*p));
            offsets.fold((f32::MAX, f32::MIN), |(a, b), v| (a.min(v), b.max(v)))
        };
        let ((start, end), (left, right)) = (extent(uphill), extent(side));
        let middle = side * (left + right) * 0.5;
        let (a, b) = (
            surface.at(uphill * start + middle),
            surface.at(uphill * end + middle),
        );
        let mut shape = OrientedBox::beam(a, b, right - left, thickness);
        shape.center -= shape.axes()[1] * thickness * 0.5;
        shape
    };
    let mut part = Part::new(
        format!("plate/{}", surface.name),
        "walkways",
        Era(0),
        Role::Deck,
        shape,
    );
    part.surface = Some(surface.id);
    part
}
