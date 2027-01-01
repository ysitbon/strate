//! Collects building parts, then assembles them with the walkways.
//!
//! Walking space is reserved before anything is built. Masses are carved around it, and
//! small trim that would intrude is left out.

use glam::{Vec2, Vec3};
use strate_core::geometry::{Bounds, OrientedBox, perp};
use strate_core::id::{SurfaceId, stable_hash};
use strate_core::structure::{Era, Part, Role, Structure};
use strate_core::surface::{Surface, WalkMap};

use crate::ways::{Edging, Ways};
use crate::{ground, rails};

/// Room left beside a walkway for its edging.
const SIDE_MARGIN: f32 = 0.32;
/// Height kept free above a walkway, more than the tested headroom.
const HEADROOM: f32 = 3.2;
/// Fragments thinner than this are dropped instead of leaving slivers.
const SLIVER: f32 = 0.25;

/// A value in `0..1` that depends only on its key, never on the order of the calls.
pub fn vary(key: &str) -> f32 {
    // The upper bits of the hash are the best mixed.
    let mixed = stable_hash(key).wrapping_mul(0x9e37_79b9_7f4a_7c15);
    (mixed >> 40) as f32 / (1_u64 << 24) as f32
}

/// A door, a window, or an arcade that is closed: a recess in a wall.
#[derive(Clone, Copy)]
pub struct Opening {
    /// Middle, along the wall.
    pub at: f32,
    pub width: f32,
    /// Sill and head.
    pub y: Span,
    pub depth: f32,
}

pub const fn opening(at: f32, width: f32, y: Span, depth: f32) -> Opening {
    Opening { at, width, y, depth }
}

/// Accumulates parts under a current owner and era.
#[derive(Default)]
pub struct Site {
    pub parts: Vec<Part>,
    voids: Vec<Bounds>,
    /// The same without any margin, for walls and slabs that touch a walkway.
    clear: Vec<Bounds>,
    group: String,
    era: u8,
}

pub type Span = [f32; 2];

impl Site {
    /// Reserves the space above every walkway.
    pub fn reserving(ways: &Ways) -> Self {
        let surfaces = &ways.plan.surfaces;
        let clear = surfaces.iter().zip(&ways.ways).flat_map(|(surface, way)| {
            slices(surface, 0.4).into_iter().map(|(min, max, low, high)| Bounds {
                min: Vec3::new(min.x, low - way.thickness, min.y),
                max: Vec3::new(max.x, high + way.clear, max.y),
            })
        });
        Self {
            voids: surfaces.iter().flat_map(voids).collect(),
            clear: clear.collect(),
            ..Self::default()
        }
    }

    /// Following parts belong to `group` and were built in `era`.
    pub fn owner(&mut self, group: &str, era: u8) -> &mut Self {
        self.group = group.into();
        self.era = era;
        self
    }

    /// Following parts keep their owner but date from `era`.
    pub fn era(&mut self, era: u8) -> &mut Self {
        self.era = era;
        self
    }

    pub fn shape(&mut self, name: &str, role: Role, shape: OrientedBox) -> &mut Self {
        let name = format!("{}/{name}", self.group);
        self.parts.push(Part::new(name, &self.group, Era(self.era), role, shape));
        self
    }

    /// An exact axis-aligned box.
    pub fn fill(&mut self, name: &str, role: Role, x: Span, z: Span, y: Span) -> &mut Self {
        self.shape(name, role, OrientedBox::from_bounds(bounds(x, z, y)))
    }

    /// An exact upright box given by its plan center, plan size, base, and top.
    pub fn block(
        &mut self,
        name: &str,
        role: Role,
        center: (f32, f32),
        size: (f32, f32),
        y: (f32, f32),
    ) -> &mut Self {
        let span = |c: f32, s: f32| [c - s * 0.5, c + s * 0.5];
        self.fill(name, role, span(center.0, size.0), span(center.1, size.1), [y.0, y.1])
    }

    /// A mass carved around every reserved walkway.
    pub fn mass(&mut self, name: &str, role: Role, x: Span, z: Span, y: Span) -> &mut Self {
        let mut pieces = vec![OrientedBox::from_bounds(bounds(x, z, y))];
        for void in &self.voids {
            pieces = pieces
                .into_iter()
                .flat_map(|piece| match piece.subtract(void) {
                    Some(rest) => rest.into_iter().map(|(_, shape)| shape).collect(),
                    None => vec![piece],
                })
                .collect();
        }
        pieces.retain(|p| p.half.min_element() * 2.0 >= SLIVER.min((y[1] - y[0]) * 0.99));
        let whole = pieces.len() == 1;
        for (i, piece) in pieces.into_iter().enumerate() {
            let name = if whole { name.to_owned() } else { format!("{name}/{i}") };
            self.shape(&name, role, piece);
        }
        self
    }

    /// Keeps a volume free of everything carved from now on.
    pub fn keep_open(&mut self, x: Span, z: Span, y: Span) -> &mut Self {
        self.clear.push(bounds(x, z, y));
        self
    }

    /// A wall or a slab with an exact opening wherever a walkway passes. What remains of a wall
    /// over a door is a lintel.
    pub fn carve(&mut self, name: &str, role: Role, x: Span, z: Span, y: Span) -> &mut Self {
        let own = bounds(x, z, y);
        let mut pieces = vec![OrientedBox::from_bounds(own)];
        for void in self.clear.iter().filter(|void| own.overlaps(void, 1e-3)) {
            pieces = pieces
                .into_iter()
                .flat_map(|piece| match piece.subtract(void) {
                    Some(rest) => rest.into_iter().map(|(_, shape)| shape).collect(),
                    None => vec![piece],
                })
                .collect();
        }
        pieces.retain(|p| p.half.min_element() > 0.02);
        let whole = pieces.len() == 1;
        for (i, piece) in pieces.into_iter().enumerate() {
            let name = if whole { name.to_owned() } else { format!("{name}/{i}") };
            let raised = piece.bounds().min.y > y[0] + 0.05;
            let role = if raised && role == Role::Wall { Role::Beam } else { role };
            self.shape(&name, role, piece);
        }
        self
    }

    /// Adds a part of any orientation unless it would intrude into a walkway.
    pub fn detail(&mut self, name: &str, role: Role, shape: OrientedBox) -> &mut Self {
        let own = shape.bounds();
        let intrudes = self.voids.iter().any(|void| {
            own.overlaps(void, 0.0) && shape.separation(&OrientedBox::from_bounds(*void)) < -1e-3
        });
        if !intrudes {
            self.shape(name, role, shape);
        }
        self
    }

    /// An axis-aligned [`Self::detail`].
    pub fn trim(&mut self, name: &str, role: Role, x: Span, z: Span, y: Span) -> &mut Self {
        self.detail(name, role, OrientedBox::from_bounds(bounds(x, z, y)))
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
        self.shape(name, role, OrientedBox::beam(a.into(), b.into(), width, depth))
    }

    /// A wall like [`Site::flank`], with openings that are blind and go into it. Nothing reaches out
    /// over the street. Openings come in the order of the walk.
    pub fn front(
        &mut self,
        name: &str,
        role: Role,
        (a, b): ([f32; 2], [f32; 2]),
        thickness: f32,
        y: Span,
        openings: &[Opening],
    ) -> &mut Self {
        let (from, to) = (Vec2::from(a), Vec2::from(b));
        let (length, way) = (from.distance(to), (to - from).normalize());
        let inward = -perp(way) * thickness.signum();
        let at = |along: f32, deep: f32| (from + way * along + inward * deep).to_array();
        let mut start = 0.0;
        for (i, o) in openings.iter().enumerate() {
            let ends = [o.at - o.width * 0.5, o.at + o.width * 0.5];
            assert!(ends[0] > start && ends[1] < length, "`{name}`: opening {i} is out of place");
            let across = (at(ends[0], 0.0), at(ends[1], 0.0));
            let deep = (at(ends[0], o.depth), at(ends[1], o.depth));
            let lip = o.depth.copysign(thickness);
            self.flank(&format!("{name}/pier/{i}"), role, (at(start, 0.0), across.0), thickness, y)
                .flank(&format!("{name}/back/{i}"), role, deep, thickness - lip, [y[0], o.y[1]])
                .flank(&format!("{name}/head/{i}"), role, across, thickness, [o.y[1], y[1]]);
            if o.y[0] > y[0] {
                self.flank(&format!("{name}/sill/{i}"), role, across, lip, [y[0], o.y[0]]);
            }
            start = ends[1];
        }
        self.flank(&format!("{name}/pier/end"), role, (at(start, 0.0), b), thickness, y)
    }

    /// An upright wall whose face runs from `a` to `b`. It stands on the left of that line for
    /// someone who walks it, or on the right when `thickness` is negative.
    pub fn flank(
        &mut self,
        name: &str,
        role: Role,
        (a, b): ([f32; 2], [f32; 2]),
        thickness: f32,
        y: Span,
    ) -> &mut Self {
        let (a, b) = (Vec2::from(a), Vec2::from(b));
        let along = (b - a).normalize();
        // North is toward negative `z`, so the left of a walker is a turn of -90 degrees.
        let center = a.midpoint(b) - perp(along) * thickness * 0.5;
        let size = Vec2::new(a.distance(b), thickness.abs());
        let yaw = -along.y.atan2(along.x);
        self.shape(name, role, OrientedBox::upright(center, size, y[0], y[1], yaw))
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
        self.shape(name, role, OrientedBox::upright(center, size, foot.y, top, yaw))
    }

    /// A twelve-sided drum made of crossing panels.
    pub fn drum(
        &mut self,
        name: &str,
        role: Role,
        center: (f32, f32),
        radius: f32,
        y: Span,
    ) -> &mut Self {
        for i in 0..6_u8 {
            let yaw = f32::from(i) * std::f32::consts::FRAC_PI_6;
            let size = Vec2::new(radius * 1.93, radius * 0.518);
            let shape = OrientedBox::upright(center.into(), size, y[0], y[1], yaw);
            self.detail(&format!("{name}/{i}"), role, shape);
        }
        self
    }

    /// Pilasters and string courses on the two sides that the player camera sees.
    /// `x` and `z` are the spans of the wall behind them.
    pub fn facade(
        &mut self,
        name: &str,
        x: Span,
        z: Span,
        y: Span,
        bay: f32,
        storey: f32,
    ) -> &mut Self {
        const DEPTH: f32 = 0.28;
        let faces =
            [("east", [x[1], x[1] + DEPTH], z, true), ("south", x, [z[1], z[1] + DEPTH], false)];
        for (face, fx, fz, along_z) in faces {
            let span = if along_z { fz } else { fx };
            let bays = ((span[1] - span[0]) / bay).round().max(1.0);
            for i in 0..=bays as u32 {
                let c = (span[0] + (span[1] - span[0]) * i as f32 / bays)
                    .clamp(span[0] + 0.2, span[1] - 0.2);
                let own = [c - 0.2, c + 0.2];
                let (px, pz) = if along_z { (fx, own) } else { (own, fz) };
                self.mass(&format!("{name}/{face}/pilaster/{i}"), Role::Trim, px, pz, y);
            }
            let storeys = ((y[1] - y[0]) / storey).floor() as u32;
            for i in 1..=storeys {
                let top = y[0] + storey * i as f32;
                // Courses sit slightly proud of the pilasters.
                let (px, pz) =
                    if along_z { ([fx[0], fx[1] + 0.12], fz) } else { (fx, [fz[0], fz[1] + 0.12]) };
                let course = [top - 0.36, top];
                self.mass(&format!("{name}/{face}/course/{i}"), Role::Trim, px, pz, course);
            }
        }
        self
    }

    /// Builds the walk map, then adds plates and edging derived from it.
    /// Parts of owners accepted by `prune` are dropped when carving left them unsupported.
    pub fn assemble(mut self, ways: &Ways, prune: impl Fn(&str) -> bool) -> (WalkMap, Structure) {
        let map = ways.plan.clone().build().unwrap_or_else(|e| panic!("walkways: {e}"));
        for way in &ways.ways {
            let surface = map.surface_named(&way.name).expect("declared above");
            match way.ground {
                Some(bottom) => self.parts.extend(ground::under(&map, surface, way, bottom)),
                None => self.parts.push(plate(surface, way.thickness)),
            }
        }
        let raise = |parts: &[Part]| {
            Structure::new(parts.iter().cloned())
                .unwrap_or_else(|name| panic!("part `{name}` is declared twice"))
        };
        let mut bare = raise(&self.parts);
        let floating = bare.unsupported();
        if !floating.is_empty() {
            self.parts.retain(|p| !prune(&p.name) || floating.binary_search(&p.id).is_err());
            bare = raise(&self.parts);
        }
        for way in ways.ways.iter().filter(|w| w.edging != Edging::None) {
            let id = SurfaceId::from_name(&way.name);
            self.parts.extend(rails::along(&map, &bare, id, way.edging));
        }
        (map, raise(&self.parts))
    }
}

fn bounds(x: Span, z: Span, y: Span) -> Bounds {
    Bounds::new(Vec3::new(x[0], y[0], z[0]), Vec3::new(x[1], y[1], z[1]))
}

pub fn is_aligned(surface: &Surface) -> bool {
    surface.boundary.edges().all(|(a, b)| (a.x - b.x).abs() < 1e-3 || (a.y - b.y).abs() < 1e-3)
}

/// Uphill on a slope, otherwise along the longest edge.
pub fn main_axis(surface: &Surface) -> Vec2 {
    if !surface.is_flat() {
        return surface.gradient().normalize();
    }
    let edges = surface.boundary.edges();
    let longest = edges.max_by(|p, q| p.0.distance(p.1).total_cmp(&q.0.distance(q.1)));
    let (a, b) = longest.expect("a polygon has edges");
    (b - a).normalize()
}

fn extent(surface: &Surface, axis: Vec2) -> (f32, f32) {
    let offsets = surface.boundary.points().iter().map(|p| axis.dot(*p));
    offsets.fold((f32::MAX, f32::MIN), |(a, b), v| (a.min(v), b.max(v)))
}

/// Boxes that masses must leave free, from the underside of the plate to the headroom.
fn voids(surface: &Surface) -> Vec<Bounds> {
    let slices = slices(surface, 2.0).into_iter();
    let widen = |(min, max, low, high): Slice| Bounds {
        min: Vec3::new(min.x - SIDE_MARGIN, low - 0.5, min.y - SIDE_MARGIN),
        max: Vec3::new(max.x + SIDE_MARGIN, high + HEADROOM, max.y + SIDE_MARGIN),
    };
    slices.map(widen).collect()
}

/// Plan bounds and elevations of a piece of a surface.
type Slice = (Vec2, Vec2, f32, f32);

/// Cuts slopes and diagonals into short pieces, so that what is carved around them follows
/// them. Any other surface stays whole.
fn slices(surface: &Surface, longest: f32) -> Vec<Slice> {
    let axis = main_axis(surface);
    let (start, end) = extent(surface, axis);
    let whole = surface.is_flat() && (is_aligned(surface) || surface.boundary.points().len() > 4);
    let count = if whole { 1.0 } else { ((end - start) / longest).ceil() };
    (0..count as u32)
        .filter_map(|i| {
            let at = |i: u32| start + (end - start) * i as f32 / count;
            let slice =
                surface.boundary.clip(axis, at(i) - 1e-3)?.clip(-axis, -at(i + 1) - 1e-3)?;
            let (min, max) = slice.bounds();
            let heights = slice.points().iter().map(|&p| surface.height_at(p));
            let (low, high) = heights.fold((f32::MAX, f32::MIN), |(a, b), v| (a.min(v), b.max(v)));
            Some((min, max, low, high))
        })
        .collect()
}

/// The solid plate under a surface. Its top face is the surface itself.
///
/// Chamfered outlines use their bounding rectangle, which is accurate enough for contacts.
/// Visible geometry comes from the surface outline.
///
/// The plate may reach past the outline into the floors that it joins: by the underside of a slope
/// at its uphill end, and by the corners of a slanted outline. [`ground`] makes plates that do not.
pub fn plate(surface: &Surface, thickness: f32) -> Part {
    let points = surface.boundary.points();
    let shape = if surface.is_flat() && (is_aligned(surface) || points.len() > 4) {
        let (min, max) = surface.boundary.bounds();
        let y = surface.center().y;
        OrientedBox::from_bounds(bounds([min.x, max.x], [min.y, max.y], [y - thickness, y]))
    } else {
        let along = main_axis(surface);
        let side = Vec2::new(-along.y, along.x);
        let ((start, end), (left, right)) = (extent(surface, along), extent(surface, side));
        let middle = side * (left + right) * 0.5;
        let (a, b) = (surface.at(along * start + middle), surface.at(along * end + middle));
        let mut shape = OrientedBox::beam(a, b, right - left, thickness);
        shape.center -= shape.axes()[1] * thickness * 0.5;
        shape
    };
    let mut part =
        Part::new(format!("plate/{}", surface.name), "walkways", Era(0), Role::Deck, shape);
    part.surface = Some(surface.id);
    part
}
