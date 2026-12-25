//! The Three Thresholds block: Step Street, the Toll House, and the links between routes.
//!
//! The player camera looks from the south-east, so the house steps down toward the street:
//! low roofs beside it, taller wings behind.

use strate_core::structure::Role;

use crate::district::GROUND;
use crate::site::{Site, Span};
use crate::ways::{Edging, Ways, rect, square};

const STREET_WIDTH: f32 = 4.0;
const HOUSE_WIDTH: f32 = 3.0;

pub fn lay_out(ways: &mut Ways) {
    street(ways);
    house(ways);

    // T0: a porch under the middle block, between the forecourt and the street.
    let ends = ("lane/forecourt", "street/foot");
    ways.strip("porch", ends, [15.0, 0.0, 11.65], [20.0, 0.0, 11.65], 2.3, Edging::None);
    // T3: a covered gallery from the street terrace into the house.
    let ends = ("street/terrace", "house/crossing");
    ways.strip("gallery", ends, [24.0, 3.0, 0.0], [31.5, 3.0, 0.0], 2.4, Edging::None);

    let plan = &mut ways.plan;
    plan.passage("gate/lane-entrance", &[("lane/delivery", "lane/forecourt")], &[]);
    plan.passage("gate/lane", &[("lane/forecourt", "lane/porch")], &[]);
    plan.passage("gate/porch", &[("porch", "street/foot")], &[]);
    plan.passage("gate/street-entrance", &[("street/apron", "street/foot")], &[]);
    plan.passage(
        "gate/lower-ascent",
        &[("street/foot", "street/lower-flight"), ("street/lower-flight", "street/terrace")],
        &["street/lower-flight"],
    );
    plan.passage(
        "gate/upper-ascent",
        &[("street/terrace", "street/upper-flight"), ("street/upper-flight", "street/head")],
        &["street/upper-flight"],
    );
    plan.passage("gate/gallery", &[("gallery", "house/crossing")], &[]);
    plan.passage("gate/house-entrance", &[("lower-plaza", "house/recess")], &[]);
    plan.passage("gate/courtyard", &[("house/crossing", "house/court-door")], &[]);
}

fn street(ways: &mut Ways) {
    for (name, y, z) in
        [("street/foot", 0.0, 12.0), ("street/terrace", 3.0, 0.0), ("street/head", 6.0, -12.0)]
    {
        ways.floor(name, square(22.0, z, STREET_WIDTH), y, Edging::Rail);
    }
    let mut strip = |name, ends, a: [f32; 3], b: [f32; 3]| {
        ways.strip(name, ends, a, b, STREET_WIDTH, Edging::Rail);
    };
    strip("street/apron", ("lower-plaza", "street/foot"), [22.0, 0.0, 16.0], [22.0, 0.0, 14.0]);
    strip(
        "street/lower-flight",
        ("street/foot", "street/terrace"),
        [22.0, 0.0, 10.0],
        [22.0, 3.0, 2.0],
    );
    strip(
        "street/upper-flight",
        ("street/terrace", "street/head"),
        [22.0, 3.0, -2.0],
        [22.0, 6.0, -10.0],
    );
    strip("street/arrival", ("street/head", "east-dock"), [22.0, 6.0, -14.0], [22.0, 6.0, -16.0]);
}

fn house(ways: &mut Ways) {
    let open = Edging::None;
    ways.strip(
        "house/recess",
        ("lower-plaza", "house/hall"),
        [28.0, 0.0, 22.0],
        [31.5, 0.0, 22.0],
        HOUSE_WIDTH,
        open,
    );
    // Rooms are wider than the route through them. Thresholds are as deep as their wall.
    ways.floor("house/hall", span([31.5, 40.5], [12.9, 23.5]), 0.0, open);
    ways.floor("house/arch", span([33.5, 38.5], [12.5, 12.9]), 0.0, open);
    ways.floor("house/stair-lobby", span([31.5, 40.5], [9.5, 12.5]), 0.0, open);
    ways.plan.link("house/hall", "house/arch");
    ways.plan.link("house/arch", "house/stair-lobby");

    ways.floor("house/upper-landing", square(39.0, 0.0, HOUSE_WIDTH), 3.0, open);
    ways.floor("house/crossing", square(33.0, 0.0, HOUSE_WIDTH), 3.0, open);
    ways.floor("house/court-door", span([31.5, 34.5], [-2.0, -1.5]), 3.0, open);
    ways.floor("house/courtyard", span([31.5, 40.5], [-9.0, -2.0]), 3.0, open);
    ways.floor("house/arcade-door", span([33.5, 38.5], [-9.5, -9.0]), 3.0, open);
    ways.floor("house/rear-arcade", span([31.5, 40.5], [-12.5, -9.5]), 3.0, open);
    ways.floor("house/upper-lobby", square(39.0, -22.0, HOUSE_WIDTH), 6.0, open);
    for (a, b) in [
        ("house/crossing", "house/court-door"),
        ("house/court-door", "house/courtyard"),
        ("house/courtyard", "house/arcade-door"),
        ("house/arcade-door", "house/rear-arcade"),
    ] {
        ways.plan.link(a, b);
    }
    let mut strip = |name, ends, a: [f32; 3], b: [f32; 3]| {
        ways.strip(name, ends, a, b, HOUSE_WIDTH, open);
    };
    strip(
        "house/lower-stairs",
        ("house/stair-lobby", "house/upper-landing"),
        [39.0, 0.0, 9.5],
        [39.0, 3.0, 1.5],
    );
    strip(
        "house/balcony",
        ("house/upper-landing", "house/crossing"),
        [37.5, 3.0, 0.0],
        [34.5, 3.0, 0.0],
    );
    strip(
        "house/upper-stairs",
        ("house/rear-arcade", "house/upper-lobby"),
        [39.0, 3.0, -12.5],
        [39.0, 6.0, -20.5],
    );
    strip(
        "house/loggia",
        ("house/upper-lobby", "east-dock"),
        [37.5, 6.0, -22.0],
        [28.0, 6.0, -22.0],
    );
}

fn span(x: Span, z: Span) -> strate_core::geometry::ConvexPolygon {
    let middle = |s: Span| (s[0] + s[1]) * 0.5;
    rect(middle(x), middle(z), x[1] - x[0], z[1] - z[0])
}

pub fn build(site: &mut Site) {
    street_base(site);
    middle_block(site);
    gallery(site);
    entrance(site);
    hall(site);
    crossing(site);
    courtyard(site);
    upper_wing(site);
    roofs(site);
}

fn street_base(site: &mut Site) {
    site.owner("step-street", 0)
        .fill("base", Role::Volume, [19.9, 24.1], [-16.0, 16.0], [GROUND, -0.5])
        .fill("base/middle", Role::Volume, [19.9, 24.1], [-14.2, 2.0], [-0.5, 2.5])
        .fill("base/upper", Role::Volume, [19.9, 24.1], [-16.0, -10.0], [2.5, 5.5]);
    // Bearing for the stall beams, tucked under the lower flight.
    site.fill("base/flight", Role::Volume, [19.9, 24.1], [2.0, 4.6], [-0.5, 1.5]);
    // Two plinths frame the first steps.
    site.fill("plinth/west", Role::Volume, [18.9, 19.9], [8.6, 10.2], [-5.0, 1.5])
        .fill("plinth/east", Role::Volume, [24.1, 25.3], [8.6, 14.4], [GROUND, 1.5])
        .fill("bench/terrace", Role::Volume, [24.1, 25.6], [-4.6, -1.5], [GROUND, 3.9]);
    for (i, z) in [-13.0, -8.5, 5.5].into_iter().enumerate() {
        site.fill(
            &format!("pilaster/{i}"),
            Role::Volume,
            [24.1, 24.7],
            [z - 0.5, z + 0.5],
            [GROUND, z.min(0.0) * -0.25 + 0.4],
        );
    }
}

/// The block between the lane and the street. Its street face is always in view, so it
/// carries the shopfronts, awnings, and setbacks.
fn middle_block(site: &mut Site) {
    site.owner("middle-block", 0)
        .mass("south", Role::Volume, [15.3, 19.35], [1.6, 14.2], [GROUND, 7.4])
        .mass("north", Role::Volume, [14.9, 19.35], [-8.6, 1.6], [GROUND, 9.2])
        .mass("rear", Role::Volume, [14.9, 19.35], [-15.4, -8.6], [GROUND, 0.7]);
    // Jambs of the porch, offset so that the street steps show through.
    site.fill("porch/jamb/west", Role::Column, [16.6, 17.3], [12.8, 13.4], [-0.5, 3.4]).fill(
        "porch/jamb/east",
        Role::Column,
        [19.0, 19.7],
        [9.9, 10.5],
        [-0.5, 3.4],
    );
    site.facade("south/skin", [15.3, 19.35], [1.6, 9.6], [0.4, 7.4], 1.9, 3.4).facade(
        "north/skin",
        [14.9, 19.35],
        [-8.6, 1.4],
        [3.4, 9.2],
        2.0,
        2.9,
    );
    site.mass("south/cornice", Role::Slab, [15.0, 20.2], [1.4, 14.6], [7.4, 7.8]).mass(
        "north/cornice",
        Role::Slab,
        [14.6, 20.1],
        [-8.9, 1.4],
        [9.2, 9.6],
    );
    // Awnings over the street on short brackets.
    for (i, (z, y)) in [(7.6, 5.8), (4.2, 6.5), (-0.8, 7.2), (-4.4, 8.7)].into_iter().enumerate() {
        site.trim(
            &format!("awning/{i}"),
            Role::Slab,
            [19.35, 21.0],
            [z - 1.3, z + 1.3],
            [y, y + 0.22],
        );
        for (k, dz) in [-1.0, 1.0].into_iter().enumerate() {
            let (a, b) = ([19.35, y - 0.8, z + dz], [20.8, y + 0.02, z + dz]);
            site.beam(&format!("awning/{i}/bracket/{k}"), Role::Bracket, a, b, (0.14, 0.16));
        }
    }
    site.era(1)
        .mass("attic", Role::Volume, [15.6, 18.6], [3.0, 9.4], [7.8, 10.6])
        .mass("attic/roof", Role::Slab, [15.3, 19.0], [2.7, 9.8], [10.6, 10.95])
        .facade("attic/skin", [15.6, 18.6], [3.0, 9.4], [7.8, 10.6], 1.6, 2.7)
        .era(3)
        .mass("lantern", Role::Volume, [15.4, 17.8], [-7.0, -3.2], [9.6, 12.4])
        .mass("lantern/roof", Role::Slab, [15.1, 18.2], [-7.3, -2.9], [12.4, 12.7])
        .drum("tank", Role::Volume, (17.6, 12.0), 1.3, [7.8, 9.9])
        .era(0)
        .trim("duct/0", Role::Trim, [19.35, 19.65], [1.35, 1.85], [3.6, 11.5])
        .trim("duct/1", Role::Trim, [19.0, 19.4], [-9.0, -8.6], [0.7, 11.0]);
    for i in 0..3_u8 {
        let z = -14.4 + 2.2 * f32::from(i);
        site.trim(
            &format!("rear/vent/{i}"),
            Role::Volume,
            [16.0, 17.6],
            [z - 0.6, z + 0.6],
            [0.7, 1.5],
        );
    }
    for (i, (x, z, w, d)) in [(17.0, 8.4, 1.6, 0.9), (16.4, 5.6, 0.9, 1.4), (17.7, 4.2, 0.8, 0.8)]
        .into_iter()
        .enumerate()
    {
        site.block(&format!("attic/vent/{i}"), Role::Trim, (x, z), (w, d), (10.95, 11.7));
    }
    site.era(0);
    kerb(site, "south/kerb", [15.0, 20.0], [1.4, 14.6], 7.8);
    kerb(site, "north/kerb", [14.6, 20.0], [-8.9, 1.3], 9.6);
}

/// A low upstand around a flat roof.
fn kerb(site: &mut Site, name: &str, x: Span, z: Span, y: f32) {
    let y = [y, y + 0.35];
    site.mass(&format!("{name}/west"), Role::Trim, [x[0], x[0] + 0.3], z, y)
        .mass(&format!("{name}/east"), Role::Trim, [x[1] - 0.3, x[1]], z, y)
        .mass(&format!("{name}/north"), Role::Trim, [x[0] + 0.3, x[1] - 0.3], [z[0], z[0] + 0.3], y)
        .mass(
            &format!("{name}/south"),
            Role::Trim,
            [x[0] + 0.3, x[1] - 0.3],
            [z[1] - 0.3, z[1]],
            y,
        );
}

/// Covered link between the street terrace and the house, over the slot between them.
fn gallery(site: &mut Site) {
    site.owner("gallery", 0);
    for (label, z) in [("south", 1.45), ("north", -1.45)] {
        site.fill(
            &format!("girder/{label}"),
            Role::Beam,
            [23.6, 28.6],
            [z - 0.25, z + 0.25],
            [1.7, 2.6],
        )
        .fill(
            &format!("sill/{label}"),
            Role::Wall,
            [24.0, 28.0],
            [z - 0.25, z + 0.25],
            [2.6, 3.9],
        );
        for (i, x) in [24.25, 26.1, 27.75].into_iter().enumerate() {
            site.fill(
                &format!("mullion/{label}/{i}"),
                Role::Column,
                [x - 0.2, x + 0.2],
                [z - 0.2, z + 0.2],
                [3.9, 5.9],
            );
        }
    }
    for i in 0..2_u8 {
        let x = 23.7 + 2.15 * f32::from(i);
        site.fill(&format!("roof/{i}"), Role::Slab, [x, x + 2.13], [-1.9, 1.9], [5.9, 6.2]);
    }
    // Stalls lean on the house, over the slot.
    site.era(1)
        .fill("stall", Role::Volume, [25.4, 28.4], [2.0, 4.6], [1.4, 5.4])
        .fill("stall/beam", Role::Beam, [24.0, 28.5], [2.6, 3.1], [0.8, 1.4])
        .fill("stall/beam/2", Role::Beam, [24.0, 28.5], [3.7, 4.2], [0.8, 1.4])
        .fill("stall/roof", Role::Slab, [25.1, 28.4], [1.95, 4.9], [5.4, 5.7]);
}

/// The recessed doorway beside the plaza. It stays open to the sky so that the pale floor
/// leads the eye inside.
fn entrance(site: &mut Site) {
    site.owner("toll-house", 0).fill(
        "base",
        Role::Volume,
        [27.9, 44.0],
        [-27.5, 27.5],
        [GROUND, -0.5],
    );
    for (label, z) in [("north", [19.7, 20.5]), ("south", [23.5, 24.3])] {
        site.fill(&format!("pylon/{label}"), Role::Column, [28.0, 29.0], z, [-0.5, 4.6]);
    }
    site.fill("entrance/lintel", Role::Beam, [28.1, 28.9], [19.3, 24.7], [4.6, 5.3])
        .fill("front/north", Role::Wall, [28.0, 28.5], [15.6, 19.7], [-0.5, 1.5])
        .fill("front/south", Role::Wall, [28.0, 28.5], [24.3, 27.5], [-0.5, 1.5])
        .fill("lodge/north", Role::Volume, [28.5, 31.5], [12.9, 20.5], [-0.5, 3.4])
        .fill("lodge/south", Role::Volume, [28.5, 31.5], [23.5, 27.0], [-0.5, 3.4])
        .fill("lodge/north/roof", Role::Slab, [28.3, 31.5], [12.9, 20.5], [3.4, 3.7])
        .fill("lodge/south/roof", Role::Slab, [28.3, 31.5], [23.5, 27.2], [3.4, 3.7])
        .fill("entrance/head", Role::Beam, [31.1, 31.5], [20.5, 23.5], [3.1, 3.7]);
}

fn ceiling(site: &mut Site, name: &str, x: Span, z: Span, y: Span, bays: (u8, u8)) {
    let cut = |s: Span, n: u8, i: u8| {
        let step = (s[1] - s[0]) / f32::from(n);
        [s[0] + step * f32::from(i), s[0] + step * f32::from(i + 1) - 0.02]
    };
    for i in 0..bays.0 {
        for k in 0..bays.1 {
            site.fill(
                &format!("{name}/{i}/{k}"),
                Role::Slab,
                cut(x, bays.0, i),
                cut(z, bays.1, k),
                y,
            );
        }
    }
}

/// The toll hall and the lobby of the lower stairs.
fn hall(site: &mut Site) {
    site.owner("toll-house", 0)
        .fill("hall/wall/west", Role::Wall, [31.1, 31.5], [23.5, 24.0], [3.4, 4.2])
        .fill("hall/wall/west/upper", Role::Wall, [31.1, 31.5], [12.9, 24.0], [3.7, 4.2])
        .fill("hall/wall/south", Role::Wall, [31.5, 41.0], [23.5, 24.0], [-0.5, 4.2])
        .fill("hall/wall/east", Role::Wall, [40.5, 41.0], [1.5, 23.5], [-0.5, 4.2])
        .fill("hall/partition/west", Role::Wall, [31.1, 33.5], [12.5, 12.9], [-0.5, 4.2])
        .fill("hall/partition/east", Role::Wall, [38.5, 40.5], [12.5, 12.9], [-0.5, 4.2])
        .fill("hall/partition/head", Role::Beam, [33.5, 38.5], [12.5, 12.9], [3.2, 4.2]);
    for (i, z) in [16.4, 20.0].into_iter().enumerate() {
        site.fill(
            &format!("hall/beam/{i}"),
            Role::Beam,
            [31.1, 41.0],
            [z - 0.25, z + 0.25],
            [3.7, 4.2],
        );
    }
    ceiling(site, "hall/ceiling", [31.1, 41.0], [12.7, 24.0], [4.2, 4.6], (3, 3));

    // Counting rooms fill the space beside the stairs.
    site.fill("rooms", Role::Volume, [28.5, 37.5], [1.9, 9.5], [-0.5, 5.9])
        .fill("rooms/roof", Role::Slab, [28.3, 37.5], [1.9, 9.5], [5.9, 6.2])
        .fill("lobby/wall/west", Role::Volume, [28.5, 31.5], [9.5, 12.9], [-0.5, 4.2])
        .fill("stairs/wall/east", Role::Wall, [40.5, 41.0], [1.5, 12.5], [4.2, 6.6]);
    ceiling(site, "lobby/ceiling", [28.5, 37.5], [9.5, 12.7], [4.2, 4.6], (3, 1));
    site.fill("stairs/wall/south", Role::Wall, [37.5, 41.0], [12.1, 12.5], [4.2, 6.6]);
    ceiling(site, "stairs/ceiling", [37.5, 41.0], [1.9, 12.5], [6.6, 7.0], (1, 3));
    site.fill("stairs/wall/west", Role::Wall, [37.1, 37.5], [1.9, 9.9], [6.2, 6.6]).fill(
        "stairs/wall/lobby",
        Role::Wall,
        [37.1, 37.5],
        [9.5, 12.5],
        [4.6, 6.6],
    );
}

/// The landing where the gallery, the lower stairs, and the courtyard meet.
fn crossing(site: &mut Site) {
    site.owner("toll-house", 0)
        .fill("court/base", Role::Volume, [28.5, 44.0], [-20.5, 1.5], [-0.5, 2.5])
        .fill("crossing/wall/south", Role::Wall, [28.0, 37.5], [1.5, 1.9], [-0.5, 5.9])
        .fill("crossing/jamb/south", Role::Wall, [28.0, 31.5], [1.2, 1.5], [2.5, 5.9])
        .fill("crossing/jamb/north", Role::Wall, [28.0, 31.5], [-2.0, -1.2], [2.5, 5.9])
        .fill("crossing/head", Role::Beam, [28.0, 28.5], [-1.2, 1.2], [5.65, 5.9])
        .fill("crossing/wall/east", Role::Wall, [40.5, 41.0], [-2.0, 1.5], [2.5, 6.6])
        .fill("crossing/beam", Role::Beam, [28.5, 41.0], [-2.0, -1.5], [5.65, 5.9])
        .fill("crossing/sill", Role::Beam, [37.5, 41.0], [1.5, 1.9], [6.2, 6.6]);
    // A balustrade and slender piers separate the balcony from the courtyard below the sky.
    site.fill("balcony/wall", Role::Wall, [34.5, 40.5], [-2.0, -1.5], [2.5, 4.0]);
    for (i, x) in [34.75, 36.6, 38.45, 40.25].into_iter().enumerate() {
        site.fill(
            &format!("balcony/pier/{i}"),
            Role::Column,
            [x - 0.2, x + 0.2],
            [-1.95, -1.55],
            [4.0, 5.65],
        );
    }
    ceiling(site, "crossing/ceiling", [28.0, 41.0], [-2.1, 1.9], [5.9, 6.2], (4, 1));
}

/// An open well around which both wings turn.
fn courtyard(site: &mut Site) {
    site.owner("toll-house", 0)
        .fill("court/wing/west", Role::Volume, [28.4, 31.5], [-12.9, -2.0], [2.5, 6.0])
        .fill("court/wing/west/roof", Role::Slab, [28.1, 31.8], [-13.1, -2.2], [6.0, 6.3])
        .fill("court/wing/east", Role::Volume, [40.5, 44.0], [-20.5, -2.0], [2.5, 8.8])
        .fill("arcade/beam", Role::Beam, [31.4, 40.6], [-9.5, -9.0], [5.65, 6.2])
        .fill("arcade/sill/west", Role::Wall, [31.5, 33.5], [-9.5, -9.0], [2.5, 4.0])
        .fill("arcade/sill/east", Role::Wall, [38.5, 40.5], [-9.5, -9.0], [2.5, 4.0]);
    for (i, x) in [31.75, 33.25, 38.75, 40.25].into_iter().enumerate() {
        site.fill(
            &format!("arcade/pier/{i}"),
            Role::Column,
            [x - 0.22, x + 0.22],
            [-9.47, -9.03],
            [4.0, 5.65],
        );
    }
    ceiling(site, "arcade/ceiling", [31.5, 40.5], [-12.7, -8.8], [6.2, 6.5], (3, 1));
    // Galleries and stair stubs on the court walls show who lives above.
    site.era(1);
    for (i, z) in [-7.6, -4.6].into_iter().enumerate() {
        site.trim(
            &format!("court/ledge/{i}"),
            Role::Slab,
            [39.7, 40.5],
            [z - 1.1, z + 1.1],
            [6.4, 6.65],
        )
        .beam(
            &format!("court/ledge/bracket/{i}"),
            Role::Bracket,
            [40.5, 5.7, z],
            [39.8, 6.42, z],
            (0.2, 0.2),
        );
    }
}

/// Second flight, upper lobby, and the loggia that opens onto the East Dock.
fn upper_wing(site: &mut Site) {
    site.owner("toll-house", 0)
        .fill("wing/rooms", Role::Volume, [28.4, 37.1], [-20.1, -12.9], [2.5, 5.6])
        .fill("wing/rooms/roof", Role::Slab, [28.2, 37.1], [-20.1, -13.1], [5.6, 5.9])
        .fill("wing/arcade-wall", Role::Wall, [31.5, 37.5], [-12.9, -12.5], [2.5, 6.2])
        .fill("wing/stairs/wall/west", Role::Wall, [37.1, 37.5], [-20.5, -12.9], [2.5, 8.9])
        .fill("wing/stairs/head", Role::Beam, [37.1, 40.6], [-12.9, -12.5], [6.2, 8.9])
        .fill("wing/base", Role::Volume, [28.0, 44.0], [-27.0, -20.1], [-0.5, 5.5])
        .fill("loggia/wall/north", Role::Volume, [28.0, 44.0], [-27.0, -23.5], [5.5, 9.2])
        .fill("loggia/wall/east", Role::Volume, [40.5, 44.0], [-23.5, -20.5], [5.5, 9.2])
        .fill("loggia/beam", Role::Beam, [28.0, 37.5], [-20.5, -20.1], [8.7, 9.2]);
    ceiling(site, "wing/stairs/ceiling", [37.1, 40.9], [-20.5, -12.5], [8.9, 9.2], (1, 2));
    for (i, x) in [28.3, 30.6, 32.9, 35.2, 37.2].into_iter().enumerate() {
        site.fill(
            &format!("loggia/pier/{i}"),
            Role::Column,
            [x - 0.24, x + 0.24],
            [-20.48, -20.12],
            [5.5, 8.7],
        );
    }
    for (i, a) in [28.55, 30.85, 33.15, 35.45].into_iter().enumerate() {
        site.fill(
            &format!("loggia/rail/{i}"),
            Role::Trim,
            [a, a + 1.8],
            [-20.4, -20.2],
            [6.0, 7.0],
        );
    }
    ceiling(site, "loggia/ceiling", [28.0, 40.6], [-23.7, -20.1], [9.2, 9.5], (4, 1));
}

/// Later floors. They rise away from the street, and nothing overhangs the courtyard.
fn roofs(site: &mut Site) {
    site.owner("toll-house", 1)
        .fill("lodging", Role::Volume, [34.6, 43.2], [13.2, 26.6], [4.6, 8.2])
        .fill("lodging/base", Role::Volume, [41.0, 44.0], [9.0, 27.0], [-0.5, 4.6])
        .fill("lodging/south", Role::Volume, [31.5, 41.0], [24.0, 27.0], [-0.5, 4.6])
        .facade("lodging/skin", [34.6, 43.2], [13.2, 26.6], [4.6, 8.2], 2.2, 3.6)
        .fill("lodging/roof", Role::Slab, [34.2, 43.7], [12.9, 27.1], [8.2, 8.6])
        .facade("lodging/base/skin", [41.0, 44.0], [9.0, 27.0], [-10.0, 4.6], 2.4, 3.6)
        .fill("annex", Role::Volume, [41.0, 43.8], [-2.0, 9.0], [-0.5, 7.6])
        .facade("annex/skin", [41.0, 43.8], [-2.0, 9.0], [-6.0, 7.6], 2.2, 3.4)
        .fill("rear", Role::Volume, [30.4, 43.6], [-26.8, -21.4], [9.5, 12.8])
        .facade("rear/skin", [30.4, 43.6], [-26.8, -21.4], [9.5, 12.8], 2.2, 3.3)
        .fill("rear/roof", Role::Slab, [30.0, 44.0], [-27.1, -21.0], [12.8, 13.2])
        .fill("east-wing/upper", Role::Volume, [40.9, 43.8], [-19.0, -9.6], [8.8, 12.0])
        .facade("east-wing/skin", [40.5, 44.0], [-20.5, -2.0], [-6.0, 8.8], 2.4, 3.6)
        .fill("east-wing/roof", Role::Slab, [40.6, 44.2], [-19.3, -9.3], [12.0, 12.35]);
    // The upper lodging was opened up, then partly rebuilt at an angle.
    site.era(2);
    for (i, x) in [35.2, 38.6, 42.4].into_iter().enumerate() {
        let top = [12.2, 9.9, 11.4][i];
        site.fill(
            &format!("lodging/stub/{i}"),
            Role::Column,
            [x - 0.24, x + 0.24],
            [14.0, 14.5],
            [8.6, top],
        );
    }
    site.fill("lodging/remnant", Role::Wall, [34.8, 42.8], [25.6, 26.2], [8.6, 10.8]);
    site.era(3);
    let turned = |center: (f32, f32), size: (f32, f32), y: Span, degrees: f32| {
        strate_core::geometry::OrientedBox::upright(
            center.into(),
            size.into(),
            y[0],
            y[1],
            f32::to_radians(degrees),
        )
    };
    site.shape("penthouse", Role::Volume, turned((39.6, 20.4), (6.0, 7.4), [8.6, 12.2], 7.0))
        .shape("penthouse/roof", Role::Slab, turned((39.6, 20.4), (6.8, 8.2), [12.2, 12.6], 7.0))
        .shape("rear/crown", Role::Volume, turned((38.2, -24.0), (7.4, 5.0), [13.2, 17.4], -8.0))
        .shape("rear/crown/roof", Role::Slab, turned((38.2, -24.0), (8.2, 5.8), [17.4, 17.8], -8.0))
        .drum("rear/tank", Role::Volume, (32.4, -24.0), 1.7, [13.2, 16.0]);
    for i in 0..3_u8 {
        let x = 36.6 + 1.6 * f32::from(i);
        site.fill(
            &format!("rear/flue/{i}"),
            Role::Trim,
            [x, x + 0.4],
            [-24.4, -24.0],
            [17.8, 19.2 + 0.8 * f32::from(i)],
        );
    }
    // Low upstands, lights, and ducts keep the near roofs legible from above.
    site.era(1);
    kerb(site, "rooms/kerb", [28.3, 37.5], [1.9, 9.5], 6.2);
    kerb(site, "lodge/north/kerb", [28.3, 31.1], [12.9, 20.5], 3.7);
    kerb(site, "lodge/south/kerb", [28.3, 31.5], [23.5, 27.2], 3.7);
    kerb(site, "wing/kerb", [28.2, 37.1], [-20.1, -13.1], 5.9);
    kerb(site, "court/kerb", [28.1, 31.8], [-13.1, -2.2], 6.3);
    for (i, (x, z, w, d, base, height)) in [
        (31.0, 5.6, 1.6, 4.4, 6.2, 0.7),
        (34.0, 5.6, 1.6, 4.4, 6.2, 0.7),
        (36.4, 7.9, 0.9, 1.5, 6.2, 1.6),
        (36.4, 3.4, 1.0, 1.0, 6.2, 1.1),
        (29.8, 17.0, 1.1, 2.6, 3.7, 0.8),
        (29.6, -5.0, 1.0, 2.2, 6.3, 0.9),
        (30.2, -10.4, 1.5, 1.5, 6.3, 1.5),
        (30.6, -17.0, 1.8, 3.6, 5.9, 0.8),
        (34.4, -16.2, 3.2, 1.1, 5.9, 0.7),
        (35.2, -18.6, 1.0, 1.0, 5.9, 1.7),
    ]
    .into_iter()
    .enumerate()
    {
        let y = (base, base + height);
        site.block(&format!("roof/unit/{i}"), Role::Trim, (x, z), (w, d), y);
    }
}
