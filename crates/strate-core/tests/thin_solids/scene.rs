//! Two rooms joined by a doorway of 1.20 m, in any direction and anywhere.
//!
//! Everything is authored in the frame of the doorway: `x` runs along the threshold from its
//! middle, `z` crosses it from south to north, and the floor is at zero.

use glam::{DQuat, DVec2, DVec3, Quat, Vec2, Vec3, Vec3Swizzles};
use strate_core::contract::{Doorway, clear_opening};
use strate_core::geometry::{Bounds, ConvexPolygon, OrientedBox};
use strate_core::structure::{Era, Part, Role, Structure};
use strate_core::surface::{Footing, Surface, WalkMap, WalkPlan};
use strate_core::walk::{Body, walk};

pub const BODY: Body = Body { radius: 0.35, height: 1.8, step: 0.35 };
pub const WIDTH: f32 = 1.2;
pub const LINTEL: f32 = 2.6;
/// Thickness of the wall, and depth of the doorway.
const WALL: f32 = 0.2;
const ROOM: [f32; 2] = [3.0, 4.0];
/// How far the controller may leave a body inside a solid: it stops correcting below 2 mm.
pub const RESIDUAL: f64 = 2e-3;

/// A solid, and the outline that it has over the height of the body, worked out by hand.
#[derive(Clone, Debug)]
pub struct Blocker {
    pub shape: OrientedBox,
    /// Corners in order. Empty when the body walks over it or passes under it.
    pub print: Vec<DVec2>,
}

pub fn cuboid(x: [f64; 2], z: [f64; 2], y: [f64; 2]) -> Blocker {
    let corner = |i: usize| Vec3::new(x[i] as f32, y[i] as f32, z[i] as f32);
    let hit = y[1] > f64::from(BODY.step) && y[0] < f64::from(BODY.height);
    let print = [(0, 0), (1, 0), (1, 1), (0, 1)].map(|(i, j)| DVec2::new(x[i], z[j]));
    Blocker {
        shape: OrientedBox::from_bounds(Bounds::new(corner(0), corner(1))),
        print: if hit { print.to_vec() } else { vec![] },
    }
}

/// A square post from the floor to the lintel, in the middle of the wall.
pub fn post(x: f64, size: f64) -> Blocker {
    let half = size * 0.5;
    cuboid([x - half, x + half], [-half, half], [0.0, f64::from(LINTEL)])
}

/// A square post whose axis goes from `foot` on the floor to `head` at the lintel, along the wall.
pub fn leaning(foot: f64, head: f64, size: f64) -> Blocker {
    let (height, half) = (f64::from(LINTEL), size * 0.5);
    let shape = OrientedBox::beam(
        Vec3::new(foot as f32, 0.0, 0.0),
        Vec3::new(head as f32, height as f32, 0.0),
        size as f32,
        size as f32,
    );
    // Its sides are parallel to the axis, and cut a level at half a width over the cosine.
    let slope = (head - foot) / height;
    let side = half * slope.hypot(1.0);
    let at = |y: f32| foot + slope * f64::from(y);
    let (low, high) = (at(BODY.step), at(BODY.height));
    let (x0, x1) = (low.min(high) - side, low.max(high) + side);
    let print = [(x0, -half), (x1, -half), (x1, half), (x0, half)];
    Blocker { shape, print: print.map(DVec2::from).to_vec() }
}

/// A crate of one meter turned by 45°, with a corner at `tip` that points south.
pub fn corner(tip: DVec2) -> Blocker {
    let reach = std::f64::consts::FRAC_1_SQRT_2;
    let center = tip + DVec2::new(0.0, reach);
    let around = [(0.0, -reach), (reach, 0.0), (0.0, reach), (-reach, 0.0)];
    let shape =
        OrientedBox::upright(center.as_vec2(), Vec2::ONE, 0.0, 2.0, std::f32::consts::FRAC_PI_4);
    Blocker { shape, print: around.map(|p| center + DVec2::from(p)).to_vec() }
}

/// Where a doorway stands.
#[derive(Clone, Copy, Debug)]
pub struct Place {
    pub yaw: f32,
    pub at: Vec3,
}

/// Directions and positions like those of the two districts, and one far outside.
pub const PLACES: [Place; 9] = [
    Place { yaw: 0.0, at: Vec3::ZERO },
    Place { yaw: 0.0, at: Vec3::new(4.6, 0.0, -12.2) },
    Place { yaw: std::f32::consts::FRAC_PI_2, at: Vec3::new(-11.0, 17.0, -17.6) },
    Place { yaw: 0.3, at: Vec3::new(38.0, -1.7, 3.5) },
    Place { yaw: std::f32::consts::FRAC_PI_4, at: Vec3::new(-37.7, 14.8, -8.6) },
    Place { yaw: 1.234, at: Vec3::new(13.6, 17.0, 9.2) },
    Place { yaw: 2.8, at: Vec3::new(-33.3, 6.0, -33.3) },
    Place { yaw: -2.0, at: Vec3::new(60.1, 12.8, -45.7) },
    Place { yaw: 0.9, at: Vec3::new(900.0, 120.0, -700.0) },
];

impl Place {
    /// What `f32` leaves of a position here, rounded up over a few operations.
    pub fn rounding(&self) -> f32 {
        1e-5 + self.at.abs().max_element() * f32::EPSILON * 4.0
    }

    pub fn turn(&self, direction: Vec3) -> Vec3 {
        Quat::from_rotation_y(self.yaw) * direction
    }

    pub fn place(&self, p: Vec3) -> Vec3 {
        self.turn(p) + self.at
    }

    fn inside(&self, p: Vec3) -> DVec3 {
        DQuat::from_rotation_y(-f64::from(self.yaw)) * (p.as_dvec3() - self.at.as_dvec3())
    }

    pub fn solid(&self, shape: &OrientedBox) -> OrientedBox {
        let turn = Quat::from_rotation_y(self.yaw);
        // Keeps the exact identity, and with it the path of an upright box, where there is none.
        let rotation = if self.yaw == 0.0 { shape.rotation } else { turn * shape.rotation };
        OrientedBox { center: self.place(shape.center), rotation, ..*shape }
    }
}

pub struct World {
    pub map: WalkMap,
    pub structure: Structure,
    pub place: Place,
    /// Outlines of everything that stops the body, in the frame of the doorway.
    prints: Vec<Vec<DVec2>>,
    /// How far rounding may move those outlines.
    slack: f64,
}

impl World {
    pub fn new(blockers: &[Blocker], place: Place) -> Self {
        let mut plan = WalkPlan::default();
        let half = WALL * 0.5;
        for (name, x, z) in [
            ("south", ROOM[0], [-ROOM[1], -half]),
            ("door", WIDTH * 0.5, [-half, half]),
            ("north", ROOM[0], [half, ROOM[1]]),
        ] {
            let corners = [(-x, z[0]), (x, z[0]), (x, z[1]), (-x, z[1])];
            let corners = corners.map(|(x, z)| place.place(Vec3::new(x, 0.0, z)).xz());
            let outline = ConvexPolygon::new(corners.to_vec()).unwrap();
            plan.add(Surface::flat(name, outline, place.at.y));
        }
        plan.link("south", "door");
        plan.link("door", "north");

        let (jamb, end) = (f64::from(WIDTH) * 0.5, f64::from(ROOM[0]));
        let (side, top) = (f64::from(half), f64::from(LINTEL));
        let walls = [
            cuboid([-end, -jamb], [-side, side], [0.0, 3.0]),
            cuboid([jamb, end], [-side, side], [0.0, 3.0]),
            cuboid([-jamb, jamb], [-side, side], [top, 3.0]),
        ];
        let all = walls.iter().chain(blockers);
        let parts = all.clone().enumerate().map(|(i, b)| {
            Part::new(format!("solid/{i}"), "house", Era(0), Role::Trim, place.solid(&b.shape))
        });
        let structure = Structure::new(parts).unwrap();
        let prints = all.filter(|b| !b.print.is_empty()).map(|b| b.print.clone()).collect();
        Self {
            map: plan.build().unwrap(),
            structure,
            place,
            prints,
            slack: f64::from(place.rounding()) * 2.0,
        }
    }

    /// For solids whose outline depends on more than the rounding of a position.
    pub fn allowing(self, slack: f64) -> Self {
        Self { slack: self.slack + slack, ..self }
    }

    /// What S2 finds at both sides of the doorway, for the height of the body.
    pub fn openings(&self) -> [Doorway; 2] {
        ["south", "north"].map(|room| {
            let room = self.map.surface_named(room).unwrap().id;
            let portal = self.map.exits(room).next().unwrap();
            clear_opening(&self.structure, portal, BODY.height, BODY.step)
        })
    }

    pub fn stand(&self, x: f32, z: f32) -> Footing {
        let name = if z < -WALL * 0.5 {
            "south"
        } else if z > WALL * 0.5 {
            "north"
        } else {
            "door"
        };
        let surface = self.map.surface_named(name).unwrap();
        let p = self.place.place(Vec3::new(x, 0.0, z)).xz();
        Footing { surface: surface.id, position: surface.at(p) }
    }

    /// Where a body stands in the frame of the doorway.
    pub fn local(&self, at: Footing) -> DVec2 {
        self.place.inside(at.position).xz()
    }

    /// Distance from the axis of a body to the closest solid that can stop it.
    pub fn room(&self, p: DVec2) -> f64 {
        self.prints.iter().map(|print| distance(print, p)).fold(f64::MAX, f64::min)
    }

    /// Asks for the same displacement again and again. Returns every footing on the way.
    pub fn walk(&self, from: Footing, step: Vec2, calls: usize) -> Vec<Footing> {
        let heading = (Quat::from_rotation_y(self.place.yaw) * Vec3::new(step.x, 0.0, step.y)).xz();
        let mut path = vec![from];
        for _ in 0..calls {
            let at = path[path.len() - 1];
            path.push(walk(&self.map, self.structure.solids(), &BODY, at, heading).footing);
        }
        path
    }

    /// The same, or what was wrong with the first bad step.
    pub fn push(&self, from: Footing, step: Vec2, calls: usize) -> Result<Vec<Footing>, String> {
        let path = self.walk(from, step, calls);
        path.windows(2).try_for_each(|w| self.judge(w[0], w[1], step.length()))?;
        Ok(path)
    }

    fn judge(&self, from: Footing, to: Footing, step: f32) -> Result<(), String> {
        let (was, is) = (self.local(from), self.local(to));
        // Sliding around something round may add to a step, never as much as another step.
        if was.distance(is) > f64::from(step) * 2.0 + RESIDUAL {
            return Err(format!("jumped from {was} to {is}"));
        }
        let room = self.room(is);
        if room < f64::from(BODY.radius) - RESIDUAL - self.slack {
            return Err(format!("{room:.4} m from a solid at {is:.4}"));
        }
        let floor = self.map.surface(to.surface).unwrap();
        if !floor.boundary.contains(to.position.xz(), 0.021) || to.position.y != self.place.at.y {
            return Err(format!("off {} at {is}", floor.name));
        }
        Ok(())
    }
}

/// Numbers that are the same on every run.
pub struct Random(pub u32);

impl Random {
    pub fn between(&mut self, low: f64, high: f64) -> f64 {
        self.0 = self.0.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        low + (high - low) * f64::from(self.0 >> 8) / 16_777_216.0
    }
}

/// Distance from a point to a convex outline. Zero inside.
pub fn distance(outline: &[DVec2], p: DVec2) -> f64 {
    let edges = (0..outline.len()).map(|i| (outline[i], outline[(i + 1) % outline.len()]));
    if edges.clone().all(|(a, b)| (b - a).perp_dot(p - a) >= 0.0) {
        return 0.0;
    }
    edges
        .map(|(a, b)| {
            let along = (b - a) / (b - a).length_squared();
            p.distance(a + (b - a) * (p - a).dot(along).clamp(0.0, 1.0))
        })
        .fold(f64::MAX, f64::min)
}
