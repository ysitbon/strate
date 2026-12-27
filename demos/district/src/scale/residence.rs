//! The residential block: 30 × 24 m, eight storeys, two stairs.
//!
//! The first stair climbs from the entrance hall to a wash house open to the courtyard. The
//! second one goes on from there to the upper street. Neither runs the whole height, because
//! the block was let floor by floor and the upper street came later.

use std::ops::Range;

use strate_core::contract::Occupant;
use strate_core::structure::Role;

use super::draft::{Bay, Draft, FLAT, Front, PAVING, SHOP, SLAB, Side, WALL};
use crate::program::{PRIVATE, PUBLIC};
use crate::site::Span;
use crate::ways::{Edging, Ways};

pub const NAME: &str = "residence";
pub const STOREY: f32 = 3.4;
/// Outer faces of the plate.
pub const X: Span = [-14.0, 16.0];
pub const Z: Span = [-24.0, 0.0];

/// Rooms along the lower street and along the court, up to the inner faces of the walls.
const SOUTH: [Span; 4] = [[-13.6, -6.4], [-6.0, 0.9], [1.3, 8.1], [8.5, 15.6]];
const SOUTH_Z: Span = [-13.3, -0.4];
const NORTH_Z: Span = [-23.6, -16.5];
const NORTH_EAST: Span = [6.3, 15.6];
const CORRIDOR_Z: Span = [-16.1, -13.7];

/// Inner faces of both stairs. Two flights of 2.3 m and the wall between them.
const FIRST: Span = [1.0, 5.9];
const SECOND: Span = [-13.6, -8.7];
const FLIGHT: f32 = 2.3;
const LANDING: Span = [-18.7, -16.5];
const HALF_LANDING: Span = [-23.6, -21.4];

fn level(storey: u8) -> f32 {
    STOREY * f32::from(storey)
}

pub fn lay_out(ways: &mut Ways) {
    let open = Edging::None;
    // Street, porch, and a hall two storeys high.
    ways.plate("residence/porch", [2.2, 6.8], [-2.0, 0.0], 0.0, open);
    ways.plate("residence/door", [3.2, 5.8], [-2.4, -2.0], 0.0, open);
    ways.plate("residence/hall", [1.3, 8.1], [SOUTH_Z[0], -2.4], 0.0, open).clear = 6.2;
    ways.plate("residence/arch", [2.2, 6.8], [-13.7, -13.3], 0.0, open);
    ways.plate("residence/corridor", [-1.8, 8.1], CORRIDOR_Z, 0.0, open);
    ways.plate("residence/rear", [-1.8, 0.6], [-23.6, -16.1], 0.0, open);
    ways.plate("residence/rear-door", [-1.8, 0.6], [-24.0, -23.6], 0.0, open);
    for pair in [
        ["low/street", "residence/porch"],
        ["residence/porch", "residence/door"],
        ["residence/door", "residence/hall"],
        ["residence/hall", "residence/arch"],
        ["residence/arch", "residence/corridor"],
        ["residence/corridor", "residence/rear"],
        ["residence/rear", "residence/rear-door"],
        ["residence/rear-door", "court/terrace"],
    ] {
        ways.plan.link(pair[0], pair[1]);
    }

    for storey in 0..3 {
        climb(ways, "first", FIRST, storey);
    }
    landing(ways, "first", FIRST, 3);
    ways.plate("residence/first/foot", [2.0, 4.9], [-16.5, -16.1], 0.0, open);
    ways.plan.link("residence/corridor", "residence/first/foot");
    ways.plan.link("residence/first/foot", "residence/first/0");

    // A gallery over the hall, and a flat that can be visited.
    let first = level(1);
    ways.plate("residence/gallery-arch", [2.0, 4.9], [-16.5, -16.1], first, open).thickness = SLAB;
    let gallery = ways.plate("residence/gallery", [-6.0, 8.1], CORRIDOR_Z, first, Edging::Parapet);
    gallery.thickness = SLAB;
    let door = |ways: &mut Ways, name: &str, z: Span| {
        let way = ways.plate(name, [-3.1, -2.1], z, first, Edging::None);
        (way.thickness, way.clear) = (SLAB, PRIVATE.height + 0.05);
    };
    door(ways, "residence/flat/door", [-13.7, -13.3]);
    door(ways, "residence/flat/inner-door", [-8.2, -7.9]);
    ways.plate("residence/flat/hall", SOUTH[1], [-13.3, -8.2], first, open).thickness = SLAB;
    ways.plate("residence/flat/living", SOUTH[1], [-7.9, -0.4], first, open).thickness = SLAB;
    for pair in [
        ["residence/first/1", "residence/gallery-arch"],
        ["residence/gallery-arch", "residence/gallery"],
        ["residence/gallery", "residence/flat/door"],
        ["residence/flat/door", "residence/flat/hall"],
        ["residence/flat/hall", "residence/flat/inner-door"],
        ["residence/flat/inner-door", "residence/flat/living"],
    ] {
        ways.plan.link(pair[0], pair[1]);
    }

    // The wash house joins both stairs above the courtyard.
    let third = level(3);
    ways.plate("residence/wash-door", [0.6, 1.0], LANDING, third, open).thickness = SLAB;
    ways.plate("residence/wash-house", [-8.3, 0.6], NORTH_Z, third, Edging::Parapet).thickness =
        SLAB;
    ways.plate("residence/wash-exit", [-8.7, -8.3], LANDING, third, open).thickness = SLAB;
    for storey in 3..5 {
        climb(ways, "second", SECOND, storey);
    }
    landing(ways, "second", SECOND, 5);
    ways.plate("residence/exit", [-14.0, -13.6], LANDING, level(5), open).thickness = SLAB;
    for pair in [
        ["residence/first/3", "residence/wash-door"],
        ["residence/wash-door", "residence/wash-house"],
        ["residence/wash-house", "residence/wash-exit"],
        ["residence/wash-exit", "residence/second/3"],
        ["residence/second/5", "residence/exit"],
        ["residence/exit", "high/forecourt"],
    ] {
        ways.plan.link(pair[0], pair[1]);
    }
    ways.plan.passage("gate/upper-door", &[("residence/exit", "high/forecourt")], &[]);
}

/// The landing of a storey, where a stair is entered and left.
fn landing(ways: &mut Ways, stair: &str, x: Span, storey: u8) {
    let name = format!("residence/{stair}/{storey}");
    let way = ways.plate(&name, x, LANDING, level(storey), Edging::Rail);
    way.thickness = if storey == 0 { 0.5 } else { SLAB };
}

/// Two flights of ten risers and the landing between them, from one storey to the next.
fn climb(ways: &mut Ways, stair: &str, x: Span, storey: u8) {
    landing(ways, stair, x, storey);
    let (from, half, to) = (level(storey), level(storey) + STOREY * 0.5, level(storey + 1));
    let name = |part: &str| format!("residence/{stair}/{storey}{part}");
    ways.plate(&name("/half"), x, HALF_LANDING, half, Edging::Rail).thickness = 0.3;
    let (west, east) = (x[0] + FLIGHT * 0.5, x[1] - FLIGHT * 0.5);
    let (south, north) = (LANDING[0], HALF_LANDING[1]);
    let next = format!("residence/{stair}/{}", storey + 1);
    for (flight, ends, a, b) in [
        ("/up", (name(""), name("/half")), [west, from, south], [west, half, north]),
        ("/on", (name("/half"), next), [east, half, north], [east, to, south]),
    ] {
        ways.strip(&name(flight), (&ends.0, &ends.1), a, b, FLIGHT, Edging::Rail);
        ways.ways.last_mut().expect("just added").thickness = 0.3;
    }
}

/// What belongs in a stairwell: the landing of every storey, the flights and half landings
/// between them, and the wall that they turn around.
fn flight_of(stair: &str, storeys: Range<u8>) -> Vec<Occupant> {
    let last = storeys.end - 1;
    let storey = |k: u8| {
        let name = format!("{NAME}/{stair}/{k}");
        let climb = ["/up", "/half", "/on"].map(|part| Occupant::Walkway(format!("{name}{part}")));
        let spine = Occupant::Part(format!("{NAME}/{stair}/spine/{k}"));
        let climb = climb.into_iter().filter(move |_| k < last);
        [Occupant::Walkway(name), spine].into_iter().chain(climb)
    };
    storeys.flat_map(storey).collect()
}

pub fn build(draft: &mut Draft) {
    let [k6, k7, k8] = [level(6), level(7), level(8)];
    draft.owner(NAME, 0).envelope(&[
        (X, Z, [PAVING, k6]),
        ([-12.6, -9.6], [-22.4, -19.0], [k6, k6 + 2.4]),
        ([-6.4, 16.0], [-24.0, -5.0], [k6, k7]),
        ([0.6, 16.0], [-24.0, -9.0], [k7, k8 + 1.2]),
    ]);
    // The hall takes the height of two storeys.
    draft.void("hall", SOUTH[2], [SOUTH_Z[0], -2.4], [level(1), level(2) - SLAB - 0.25]);
    draft.shaft("first-shaft", FIRST, NORTH_Z, [level(3) + 3.0, k8 - SLAB]);
    draft.stairwell(
        "first-stair",
        (FIRST, NORTH_Z, [0.0, level(3) + 3.0]),
        flight_of("first", 0..4),
    );
    draft.stairwell(
        "second-stair",
        (SECOND, NORTH_Z, [level(3), k6 - SLAB]),
        flight_of("second", 3..6),
    );
    for (name, x, storeys) in [("first", FIRST, 0..4), ("second", SECOND, 3..6)] {
        let wall = [x[0] + FLIGHT, x[1] - FLIGHT];
        let run = [HALF_LANDING[1], LANDING[0]];
        let last = storeys.end - 1;
        for k in storeys {
            // It ends as a parapet beside the last landing.
            let top = if k == last { level(k) + 1.0 } else { level(k + 1) };
            let foot = if k == 0 { PAVING } else { level(k) };
            draft.site.fill(&format!("{name}/spine/{k}"), Role::Wall, wall, run, [foot, top]);
        }
    }
    entrance(draft);
    for storey in 0..8 {
        plate(draft, storey);
        partitions(draft, storey);
        rooms(draft, storey);
        facades(draft, storey);
    }
    posts(draft);
    roofs(draft);
    draft
        .entrance("front", ["low/street", "residence/porch"], PUBLIC)
        .entrance("door", ["residence/porch", "residence/door"], PUBLIC)
        .entrance("court", ["court/terrace", "residence/rear-door"], PUBLIC)
        .entrance("upper", ["high/forecourt", "residence/exit"], PUBLIC)
        .entrance("flat", ["residence/gallery", "residence/flat/door"], PRIVATE)
        .entrance("living", ["residence/flat/hall", "residence/flat/inner-door"], PRIVATE);
}

/// Extent of a storey inside its outer walls. The last two step back from the streets.
fn inside(storey: u8) -> (Span, Span) {
    match storey {
        6 => ([-6.0, 15.6], [-23.6, -5.4]),
        7 => ([1.0, 15.6], [-23.6, -9.4]),
        _ => ([-13.6, 15.6], [-23.6, -0.4]),
    }
}

/// The wall between the porch and the hall, and the deep recess above it.
fn entrance(draft: &mut Draft) {
    let hall = SOUTH[2];
    let deep = [-2.4, -2.0];
    draft
        .site
        .carve("porch/wall", Role::Wall, hall, deep, [PAVING, 3.0])
        .carve("porch/pier/west", Role::Wall, [1.3, 2.2], [-2.0, 0.0], [PAVING, 3.0])
        .carve("porch/pier/east", Role::Wall, [6.8, 8.1], [-2.0, 0.0], [PAVING, 3.0]);
    let wide = super::draft::Style { sill: 0.5, head: 2.6, bay: 3.4 };
    let bays: [Bay; 1] = [("residence/hall", hall, Front::Clear)];
    draft.face("hall/window", (Side::South, -2.0, hall), (3.0, 3.4, 6.4), wide, &bays);
    // A balcony over the entrance, seen from the street below.
    let y = level(2);
    draft.site.fill("balcony", Role::Slab, [1.8, 7.6], [0.0, 1.3], [y - 0.3, y]);
    for (i, x) in [2.2, 4.7, 7.2].into_iter().enumerate() {
        let (a, b) = ([x, y - 0.95, -0.1], [x, y - 0.35, 1.1]);
        draft.site.beam(&format!("balcony/bracket/{i}"), Role::Bracket, a, b, (0.2, 0.24));
    }
    draft
        .site
        .fill("balcony/rail", Role::Trim, [1.8, 7.6], [1.18, 1.3], [y, y + 1.0])
        .fill("balcony/rail/west", Role::Trim, [1.8, 1.92], [0.0, 1.18], [y, y + 1.0])
        .fill("balcony/rail/east", Role::Trim, [7.48, 7.6], [0.0, 1.18], [y, y + 1.0]);
}

fn plate(draft: &mut Draft, storey: u8) {
    // A setback keeps the roof of the storey below, terrace included.
    let (x, z) = inside(storey.saturating_sub(u8::from(storey > 5)));
    let y = level(storey);
    let thickness = if storey == 0 { -PAVING } else { SLAB };
    draft.site.carve(&format!("{storey}/slab"), Role::Slab, x, z, [y - thickness, y]);
}

fn partitions(draft: &mut Draft, storey: u8) {
    let (ix, iz) = inside(storey);
    let y = [level(storey), level(storey) + STOREY - SLAB];
    let mut wall = |name: &str, x: Span, z: Span| {
        let (x, z) = (clip(x, ix), clip(z, iz));
        if x[1] - x[0] > 0.1 && z[1] - z[0] > 0.1 {
            draft.site.carve(&format!("{storey}/{name}"), Role::Wall, x, z, y);
        }
    };
    let (north, south) = ([NORTH_Z[1], CORRIDOR_Z[0]], [CORRIDOR_Z[1], SOUTH_Z[0]]);
    wall("wall/north", ix, north);
    // The gallery overlooks the hall through a gap in the corridor wall.
    if storey == 1 {
        wall("wall/south/west", [ix[0], SOUTH[2][0]], south);
        wall("wall/south/east", [SOUTH[2][1], ix[1]], south);
    } else {
        wall("wall/south", ix, south);
    }
    for (i, pair) in SOUTH.windows(2).enumerate() {
        wall(&format!("party/{i}"), [pair[0][1], pair[1][0]], [SOUTH_Z[0], Z[1]]);
    }
    let core = [Z[0] + WALL, NORTH_Z[1]];
    wall("core/west", [FIRST[0] - WALL, FIRST[0]], core);
    wall("core/east", [FIRST[1], FIRST[1] + WALL], core);
    match storey {
        0 => {
            wall("rear/wall", [-2.2, -1.8], [Z[0] + WALL, CORRIDOR_Z[1]]);
            wall("corridor/end", [8.1, 8.5], CORRIDOR_Z);
        }
        1 => {
            wall("corridor/west", [-6.4, -6.0], CORRIDOR_Z);
            wall("corridor/end", [8.1, 8.5], CORRIDOR_Z);
            wall("flat/wall", SOUTH[1], [-8.2, -7.9]);
        }
        3..=5 => wall("second/east", [SECOND[1], SECOND[1] + WALL], core),
        _ => {}
    }
}

/// Everything that is not walked yet, storey by storey.
fn rooms(draft: &mut Draft, storey: u8) {
    let (ix, iz) = inside(storey);
    let y = [level(storey), level(storey) + STOREY - SLAB];
    let mut room = |name: &str, x: Span, z: Span| {
        let (x, z) = (clip(x, ix), clip(z, iz));
        if x[1] - x[0] > 2.0 {
            draft.room(&format!("{storey}/{name}"), x, z, y);
        }
    };
    for (i, x) in SOUTH.into_iter().enumerate() {
        // The hall takes two storeys, the flat is open.
        if !(storey < 2 && i == 2 || storey == 1 && i == 1) {
            room(&format!("south/{i}"), x, SOUTH_Z);
        }
    }
    room("north/east", NORTH_EAST, NORTH_Z);
    let west = match storey {
        0 => Some([ix[0], -2.2]),
        1 | 2 => Some([ix[0], FIRST[0] - WALL]),
        3 => None,
        4 | 5 => Some([SECOND[1] + WALL, FIRST[0] - WALL]),
        _ => Some([ix[0], FIRST[0] - WALL]),
    };
    if let Some(west) = west {
        room("north/west", west, NORTH_Z);
    }
    let corridors: &[Span] = match storey {
        0 => &[[-13.6, -2.2], [8.5, 15.6]],
        1 => &[[-13.6, -6.4], [8.5, 15.6]],
        _ => &[[-13.6, 15.6]],
    };
    for (i, x) in corridors.iter().enumerate() {
        room(&format!("corridor/{i}"), *x, CORRIDOR_Z);
    }
}

fn facades(draft: &mut Draft, storey: u8) {
    let (ix, iz) = inside(storey);
    let y = level(storey);
    let bottom = if storey == 0 { PAVING } else { y - SLAB };
    let levels = (bottom, y, y + STOREY - SLAB);
    let named = |room: &str| format!("{NAME}/{storey}/{room}");
    let style = if storey == 0 { SHOP } else { FLAT };
    let outer = [ix[0] - WALL, ix[1] + WALL];
    let lines = (iz[1] + WALL, iz[0] - WALL);

    let rooms: Vec<(String, Span, Front)> = (0..4)
        .map(|i| (named(&format!("south/{i}")), clip(SOUTH[i], ix)))
        .filter(|(_, x)| x[1] - x[0] > 2.0)
        .map(|(name, x)| match (storey, x) {
            (1, x) if x == SOUTH[1] => ("residence/flat/living".into(), x, Front::Clear),
            (0 | 1, x) if x == SOUTH[2] => (name, x, Front::Open),
            _ => (name, x, Front::Glazed),
        })
        .collect();
    let bays: Vec<Bay> = rooms.iter().map(|(n, x, f)| (n.as_str(), *x, *f)).collect();
    draft.face(&format!("{storey}/south"), (Side::South, lines.0, outer), levels, style, &bays);

    // Along the court, both stairs and the wash house stay open to the air.
    let (west, east) = (named("north/west"), named("north/east"));
    let shaft = format!("{NAME}/first-shaft");
    let mut bays: Vec<Bay> = vec![(&east, NORTH_EAST, Front::Glazed)];
    match storey {
        0 => bays.extend([
            (&*west, [-13.6, -8.75], Front::Glazed),
            (&*west, [-8.25, -2.2], Front::Glazed),
            (&*shaft, FIRST, Front::Bare),
        ]),
        1 | 2 => bays.extend([
            (&*west, [-13.6, -8.75], Front::Glazed),
            (&*west, [-8.25, 0.6], Front::Glazed),
            (&*shaft, FIRST, Front::Open),
        ]),
        3 => bays.extend([
            (&*west, SECOND, Front::Bare),
            (&*west, [-8.3, 0.6], Front::Open),
            (&*shaft, FIRST, Front::Open),
        ]),
        4 | 5 => bays.extend([
            (&*west, SECOND, Front::Bare),
            (&*west, [-8.3, 0.6], Front::Glazed),
            (&*shaft, FIRST, Front::Glazed),
        ]),
        6 => bays.extend([(&*west, [-6.0, 0.6], Front::Glazed), (&*shaft, FIRST, Front::Glazed)]),
        _ => bays.push((&*shaft, FIRST, Front::Glazed)),
    }
    draft.face(&format!("{storey}/north"), (Side::North, lines.1, outer), levels, FLAT, &bays);

    // The infill house leans on the lower storeys of the east wall.
    let (south_east, corridor) = (named("south/3"), named("corridor/0"));
    let mut bays: Vec<Bay> = vec![(&east, NORTH_Z, Front::Glazed)];
    if storey > 4 {
        bays.push((&south_east, clip(SOUTH_Z, iz), Front::Glazed));
        bays.push((&corridor, CORRIDOR_Z, Front::Glazed));
    }
    draft.face(&format!("{storey}/east"), (Side::East, ix[1] + WALL, iz), levels, FLAT, &bays);

    let south_west = named(if storey == 6 { "south/1" } else { "south/0" });
    let bays: Vec<Bay> = match storey {
        0 => Vec::new(),
        7 => vec![(&corridor, CORRIDOR_Z, Front::Glazed)],
        1 | 2 => vec![(&south_west, SOUTH_Z, Front::Glazed), (&west, NORTH_Z, Front::Glazed)],
        _ => vec![(&south_west, clip(SOUTH_Z, iz), Front::Glazed)],
    };
    draft.face(&format!("{storey}/west"), (Side::West, ix[0] - WALL, iz), levels, FLAT, &bays);
}

fn posts(draft: &mut Draft) {
    let (k6, k7, k8) = (level(6), level(7), level(8));
    let line = |xs: &[f32], z: f32| xs.iter().map(|x| [*x, z]).collect::<Vec<_>>();
    let mut full = line(&[-13.8, -6.2, 1.1, 8.3, 15.8], -0.2);
    full.extend(line(&[-13.8, -8.5, 0.8, 6.1, 15.8], -23.8));
    full.extend([[-13.8, -13.5], [15.8, -13.5]]);
    let storeys: Vec<f32> =
        (0..=6).map(|k| if k == 0 { PAVING } else { level(k) - SLAB }).collect();
    draft.stacked("post", &full, 0.38, &storeys);
    let mut middle = line(&[-6.2, 1.1, 8.3, 15.8], -5.2);
    middle.extend(line(&[-6.2, 0.8, 6.1, 15.8], -23.8));
    draft.posts("post/upper", &middle, 0.38, [k6, k7 - SLAB]);
    let mut top = line(&[0.8, 8.3, 15.8], -9.2);
    top.extend(line(&[0.8, 6.1, 15.8], -23.8));
    draft.posts("post/top", &top, 0.38, [k7, k8 - SLAB]);
}

/// Terraces on both setbacks, and the roof with what serves the stairs.
fn roofs(draft: &mut Draft) {
    let (k6, k7, k8) = (level(6), level(7), level(8));
    let outer = |s: (Span, Span)| ([s.0[0] - WALL, s.0[1] + WALL], [s.1[0] - WALL, s.1[1] + WALL]);
    let (x, z) = outer(inside(5));
    draft.kerb("terrace/west", [x[0], -6.4], z, [k6 - SLAB, k6 + 1.0]);
    draft.kerb("terrace/south", [-6.4, x[1]], [-5.0, z[1]], [k6 - SLAB, k6 + 1.0]);
    let (x, z) = outer(inside(6));
    draft.kerb("terrace/upper-west", [x[0], 0.6], z, [k7 - SLAB, k7 + 1.0]);
    draft.kerb("terrace/upper-south", [0.6, x[1]], [-9.0, z[1]], [k7 - SLAB, k7 + 1.0]);
    let (x, z) = outer(inside(7));
    draft.roof("roof", x, z, k8, 0.7);
    draft
        .site
        .fill("roof/lift", Role::Volume, [1.0, 5.9], [-21.0, -16.5], [k8, k8 + 1.1])
        .fill("roof/vent", Role::Trim, [9.0, 11.4], [-20.0, -18.6], [k8, k8 + 1.0])
        .fill("terrace/shed", Role::Volume, [-12.6, -9.6], [-22.4, -19.0], [k6, k6 + 2.4]);
}

fn clip(span: Span, to: Span) -> Span {
    [span[0].max(to[0]), span[1].min(to[1])]
}
