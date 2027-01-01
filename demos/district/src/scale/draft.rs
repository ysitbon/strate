//! Builds enclosures: storeys with facades, rooms kept for later, and what they claim.
//!
//! Walls are given whole. Walkways cut their own openings into them, so a door exists once.

use glam::{Vec2, Vec3};
use strate_core::contract::{
    Doorway, Entrance, Envelope, Occupant, Purpose, Reserve, Tier, Window,
};
use strate_core::geometry::ConvexPolygon;
use strate_core::structure::Role;

use crate::program::Program;
use crate::site::{Site, Span};
use crate::ways::Ways;

/// Thickness of outer walls and partitions.
pub const WALL: f32 = 0.4;
/// Thickness of floors between two storeys.
pub const SLAB: f32 = 0.4;
/// Top of the made ground, under half a meter of paving.
pub const PAVING: f32 = -0.5;
/// A street, a yard, or a well that stays open to the sky.
pub const SKY: f32 = 60.0;

/// Which way a facade looks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    South,
    North,
    East,
    West,
}

impl Side {
    fn outward(self) -> Vec2 {
        match self {
            Self::South => Vec2::Y,
            Self::North => Vec2::NEG_Y,
            Self::East => Vec2::X,
            Self::West => Vec2::NEG_X,
        }
    }

    /// Spans in plan of what runs `along` a facade, between two depths behind its outer face.
    fn plan(self, line: f32, along: Span, depth: Span) -> (Span, Span) {
        let outward = self.outward();
        let sign = outward.x + outward.y;
        let (a, b) = (line - sign * depth[0], line - sign * depth[1]);
        let across = [a.min(b), a.max(b)];
        if outward.x == 0.0 { (along, across) } else { (across, along) }
    }
}

/// How a stretch of a facade is filled between its sill and its head.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Front {
    /// Windows with a pane set deep in the wall.
    Glazed,
    /// Windows of a room that can be entered.
    Clear,
    /// A sill and nothing above it.
    Bare,
    /// No sill either: a loggia or an open stair.
    Open,
}

/// Elevations of a facade above the floor of its storey, and the width of a bay.
#[derive(Clone, Copy, Debug)]
pub struct Style {
    pub sill: f32,
    pub head: f32,
    pub bay: f32,
}

pub const FLAT: Style = Style { sill: 0.9, head: 2.4, bay: 2.4 };
pub const SHOP: Style = Style { sill: 0.45, head: 2.7, bay: 3.4 };

pub type Bay<'a> = (&'a str, Span, Front);

pub struct Draft {
    pub site: Site,
    pub program: Program,
    owner: String,
}

impl Draft {
    pub fn reserving(ways: &Ways) -> Self {
        Self { site: Site::reserving(ways), program: Program::default(), owner: String::new() }
    }

    /// Following parts and reserves belong to this building.
    pub fn owner(&mut self, name: &str, era: u8) -> &mut Self {
        self.owner = name.into();
        self.site.owner(name, era);
        self
    }

    /// Takes back what another layout built under a name, with everything named below it. What a
    /// later composition replaces is then said in one place.
    ///
    /// # Panics
    ///
    /// Panics when nothing has that name.
    pub fn withdraw(&mut self, name: &str) -> &mut Self {
        let within = |other: &str| {
            other.strip_prefix(name).is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
        };
        let Program { envelopes, reserves, .. } = &mut self.program;
        let count = |parts: usize, e: usize, r: usize| parts + e + r;
        let before = count(self.site.parts.len(), envelopes.len(), reserves.len());
        self.site.parts.retain(|p| !within(&p.name));
        envelopes.retain(|e| !within(&e.name));
        reserves.retain(|r| !within(&r.name));
        let after = count(self.site.parts.len(), envelopes.len(), reserves.len());
        assert!(after < before, "nothing to withdraw under `{name}`");
        self
    }

    pub fn envelope(&mut self, tiers: &[(Span, Span, Span)]) -> &mut Self {
        let tier = |&(x, z, y): &(Span, Span, Span)| Tier {
            outline: outline(x, z),
            base: y[0],
            top: y[1],
        };
        let tiers = tiers.iter().map(tier).collect();
        self.program.envelopes.push(Envelope { name: self.owner.clone(), tiers });
        self
    }

    fn reserve(&mut self, name: &str, purpose: Purpose, x: Span, z: Span, y: Span) -> &mut Self {
        self.program.reserves.push(Reserve {
            name: format!("{}/{name}", self.owner),
            owner: (purpose != Purpose::Void).then(|| self.owner.clone()),
            purpose,
            outline: outline(x, z),
            base: y[0],
            height: y[1] - y[0],
            admits: Vec::new(),
        });
        self
    }

    /// Rooms that nobody can enter yet, between a floor and a ceiling.
    pub fn room(&mut self, name: &str, x: Span, z: Span, y: Span) -> &mut Self {
        self.reserve(name, Purpose::Interior, x, z, y)
    }

    /// Kept open through every slab built afterwards.
    pub fn shaft(&mut self, name: &str, x: Span, z: Span, y: Span) -> &mut Self {
        self.site.keep_open(x, z, y);
        self.reserve(name, Purpose::Shaft, x, z, y)
    }

    /// The volume around a stair. It names what belongs in it, so that anything else is found.
    pub fn stairwell(
        &mut self,
        name: &str,
        (x, z, y): (Span, Span, Span),
        admits: Vec<Occupant>,
    ) -> &mut Self {
        self.shaft(name, x, z, y);
        self.program.reserves.last_mut().expect("just added").admits = admits;
        self
    }

    pub fn void(&mut self, name: &str, x: Span, z: Span, y: Span) -> &mut Self {
        self.reserve(name, Purpose::Void, x, z, y)
    }

    pub fn entrance(&mut self, name: &str, between: [&str; 2], required: Doorway) -> &mut Self {
        self.program.entrances.push(Entrance {
            name: format!("{}/{name}", self.owner),
            owner: self.owner.clone(),
            between: between.map(String::from),
            required,
        });
        self
    }

    /// One storey of a facade, from the underside of its floor to the underside of the next.
    /// `line` is its outer face. Stretches without a room stay blank.
    pub fn face(
        &mut self,
        name: &str,
        (side, line, span): (Side, f32, Span),
        (bottom, floor, top): (f32, f32, f32),
        style: Style,
        bays: &[Bay],
    ) -> &mut Self {
        let (sill, head) = (floor + style.sill, floor + style.head);
        let mut runs = vec![span];
        for (_, open, _) in bays.iter().filter(|b| b.2 == Front::Open) {
            runs = runs.into_iter().flat_map(|run| without(run, *open)).collect();
        }
        for (i, run) in runs.into_iter().enumerate() {
            let (x, z) = side.plan(line, run, [0.0, WALL]);
            self.site.carve(&format!("{name}/sill/{i}"), Role::Wall, x, z, [bottom, sill]);
        }
        let (x, z) = side.plan(line, span, [0.0, WALL]);
        self.site.carve(&format!("{name}/head"), Role::Beam, x, z, [head, top]);

        let mut blank = vec![span];
        for (k, &(room, bay, front)) in bays.iter().enumerate() {
            blank = blank.into_iter().flat_map(|run| without(run, bay)).collect();
            if matches!(front, Front::Bare | Front::Open) {
                continue;
            }
            for (i, hole) in windows(bay, style.bay).into_iter().enumerate() {
                let name = format!("{name}/{k}/{i}");
                blank.extend(hole.1);
                self.window(&name, room, (side, line, hole.0), [sill, head]);
                if front == Front::Glazed {
                    let (x, z) = side.plan(line, hole.0, [0.24, 0.32]);
                    self.site.fill(&format!("{name}/pane"), Role::Trim, x, z, [sill, head]);
                }
            }
        }
        for (i, run) in blank.into_iter().enumerate() {
            let (x, z) = side.plan(line, run, [0.0, WALL]);
            self.site.carve(&format!("{name}/pier/{i}"), Role::Trim, x, z, [sill, head]);
        }
        self
    }

    fn window(&mut self, name: &str, room: &str, (side, line, hole): (Side, f32, Span), y: Span) {
        let (x, z) = side.plan(line, hole, [0.0, WALL]);
        let middle = |s: Span| (s[0] + s[1]) * 0.5;
        self.program.windows.push(Window {
            name: format!("{}/{name}", self.owner),
            center: Vec3::new(middle(x), middle(y), middle(z)),
            width: hole[1] - hole[0],
            height: y[1] - y[0],
            outward: side.outward(),
            depth: WALL,
            room: room.into(),
        });
    }

    /// Structural columns that run through the storeys, slightly proud of the walls.
    pub fn posts(&mut self, name: &str, at: &[[f32; 2]], side: f32, y: Span) -> &mut Self {
        for (i, [x, z]) in at.iter().enumerate() {
            let [x, z] = [*x, *z].map(|c| [c - side * 0.5, c + side * 0.5]);
            self.site.fill(&format!("{name}/{i}"), Role::Column, x, z, y);
        }
        self
    }

    /// The same, one length for each storey between the given elevations.
    pub fn stacked(&mut self, name: &str, at: &[[f32; 2]], side: f32, levels: &[f32]) -> &mut Self {
        for (k, y) in levels.windows(2).enumerate() {
            self.posts(&format!("{name}/{k}"), at, side, [y[0], y[1]]);
        }
        self
    }

    /// A flat roof with an upstand around it.
    pub fn roof(&mut self, name: &str, x: Span, z: Span, y: f32, upstand: f32) -> &mut Self {
        let eaves = |s: Span| [s[0] - 0.15, s[1] + 0.15];
        self.site.fill(name, Role::Slab, eaves(x), eaves(z), [y - SLAB, y]);
        self.kerb(&format!("{name}/kerb"), x, z, [y, y + upstand])
    }

    pub fn kerb(&mut self, name: &str, x: Span, z: Span, y: Span) -> &mut Self {
        const WIDTH: f32 = 0.3;
        let inner = [z[0] + WIDTH, z[1] - WIDTH];
        for (side, x, z) in [
            ("north", x, [z[0], z[0] + WIDTH]),
            ("south", x, [z[1] - WIDTH, z[1]]),
            ("west", [x[0], x[0] + WIDTH], inner),
            ("east", [x[1] - WIDTH, x[1]], inner),
        ] {
            self.site.carve(&format!("{name}/{side}"), Role::Trim, x, z, y);
        }
        self
    }

    /// A closed mass with the rhythm of its storeys on the outside. Nothing inside is promised.
    pub fn mass(&mut self, name: &str, x: Span, z: Span, y: Span, storey: f32) -> &mut Self {
        self.site.fill(name, Role::Volume, x, z, [y[0], y[1] - SLAB]);
        let skin = format!("{name}/skin");
        self.site.facade(&skin, x, z, [y[0], y[1] - SLAB], storey * 0.8, storey);
        self.roof(&format!("{name}/roof"), x, z, y[1], 0.5)
    }

    /// A row of closed ground floors: four walls, cross walls at `cuts`, a floor, and a ceiling.
    /// Each room between two cuts is kept for later.
    pub fn row(
        &mut self,
        name: &str,
        (x, z): (Span, Span),
        (bottom, floor, top): (f32, f32, f32),
        cuts: &[f32],
        front: Side,
    ) -> &mut Self {
        let inner = |s: Span| [s[0] + WALL, s[1] - WALL];
        let (ix, iz) = (inner(x), inner(z));
        let ceiling = top - SLAB;
        let edges: Vec<f32> = [ix[0]].into_iter().chain(cuts.iter().copied()).collect();
        let mut rooms = Vec::new();
        for (i, start) in edges.iter().enumerate() {
            let half = if i == 0 { 0.0 } else { WALL * 0.5 };
            let end = edges.get(i + 1).map_or(ix[1], |next| next - WALL * 0.5);
            rooms.push((format!("{}/{name}/{i}", self.owner), [start + half, end]));
            self.room(&format!("{name}/{i}"), [start + half, end], iz, [floor, ceiling]);
        }
        let shown: Vec<Bay> = rooms.iter().map(|(n, s)| (n.as_str(), *s, Front::Glazed)).collect();
        let levels = (bottom, floor, ceiling);
        let (near, far) = match front {
            Side::North => (z[0], (Side::South, z[1])),
            _ => (z[1], (Side::North, z[0])),
        };
        self.face(&format!("{name}/front"), (front, near, x), levels, SHOP, &shown);
        self.face(&format!("{name}/back"), (far.0, far.1, x), levels, SHOP, &[]);
        self.face(&format!("{name}/west"), (Side::West, x[0], iz), levels, SHOP, &[]);
        self.face(&format!("{name}/east"), (Side::East, x[1], iz), levels, SHOP, &[]);
        let corners = [x[0] + 0.25, x[1] - 0.25];
        let posts = corners.map(|x| [[x, z[0] + 0.25], [x, z[1] - 0.25]]).concat();
        self.posts(&format!("{name}/post"), &posts, 0.5, [bottom, ceiling]);
        for (i, cut) in cuts.iter().enumerate() {
            let wall = [cut - WALL * 0.5, cut + WALL * 0.5];
            let part = format!("{name}/party/{i}");
            self.site.fill(&part, Role::Wall, wall, iz, [floor, ceiling]);
        }
        self.site.fill(&format!("{name}/floor"), Role::Slab, ix, iz, [bottom, floor]);
        self.site.fill(&format!("{name}/ceiling"), Role::Slab, x, z, [ceiling, top]);
        self
    }
}

pub fn outline(x: Span, z: Span) -> ConvexPolygon {
    ConvexPolygon::rect(Vec2::new(x[0], z[0]), Vec2::new(x[1], z[1]))
}

/// What is left of a stretch once another one is taken out.
fn without(run: Span, hole: Span) -> Vec<Span> {
    if hole[1] <= run[0] || hole[0] >= run[1] {
        return vec![run];
    }
    let rest = [[run[0], hole[0]], [hole[1], run[1]]];
    rest.into_iter().filter(|s| s[1] - s[0] > 0.02).collect()
}

/// Evenly spaced windows, each with the pier that follows it. The first one also has a pier
/// before it.
fn windows(room: Span, bay: f32) -> Vec<(Span, Vec<Span>)> {
    let length = room[1] - room[0];
    let count = (length / bay).round().max(1.0);
    let step = length / count;
    let pier = (step * 0.16).max(0.2);
    (0..count as u32)
        .map(|i| {
            let start = room[0] + step * i as f32;
            let hole = [start + pier, start + step - pier];
            (hole, vec![[start, hole[0]], [hole[1], start + step]])
        })
        .collect()
}
