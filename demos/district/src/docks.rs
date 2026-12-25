//! The docks themselves: landings, the lower lane, the Great Bridge, and the outer loop.

use glam::{Vec2, Vec3};
use strate_core::structure::Role;
use strate_core::surface::Surface;

use crate::district::GROUND;
use crate::site::Site;
use crate::ways::{Edging, Ways, chamfer, rect, square};

pub const LANE_WIDTH: f32 = 3.0;
pub const BRIDGE_WIDTH: f32 = 3.8;
const LOOP_WIDTH: f32 = 3.6;

/// Toward the center of the docks from the Lower Plaza.
const INWARD: Vec2 = Vec2::new(-1.0, -1.0);
/// From the West Dock to the East Dock.
const CROSSING: Vec2 = Vec2::new(1.0, -1.0);
const WEST: Vec3 = Vec3::new(-22.0, 6.0, 22.0);
const EAST: Vec3 = Vec3::new(22.0, 6.0, -22.0);
const NAVE: Vec3 = Vec3::new(-22.0, 12.0, -22.0);
/// Distance from the center of a dock to the edge cut for the bridge.
const BRIDGE_SEAT: f32 = 6.0 * std::f32::consts::SQRT_2 - BRIDGE_WIDTH * 0.5;

pub fn lay_out(ways: &mut Ways) {
    let plaza = chamfer(&square(22.0, 22.0, 12.0), INWARD, LANE_WIDTH);
    ways.floor("lower-plaza", plaza, 0.0, Edging::Parapet);
    let west = chamfer(&square(WEST.x, WEST.z, 12.0), CROSSING, BRIDGE_WIDTH);
    ways.floor("west-dock", west, WEST.y, Edging::Parapet);
    let east = chamfer(&square(EAST.x, EAST.z, 12.0), -CROSSING, BRIDGE_WIDTH);
    ways.floor("east-dock", east, EAST.y, Edging::Parapet);
    // The nave gives up its corners to the four pillars.
    let mut nave = square(NAVE.x, NAVE.z, 12.0);
    for corner in [Vec2::ONE, Vec2::NEG_ONE, CROSSING, -CROSSING] {
        nave = chamfer(&nave, corner, 3.4);
    }
    ways.floor("upper-nave", nave, NAVE.y, Edging::Parapet);

    lower_lane(ways);
    quay(ways);
    foundry_street(ways);

    ways.floor("nave-ramp/head", rect(-13.0, -22.0, 6.0, 4.0), 12.0, Edging::Rail);
    ways.floor("nave-ramp/foot", rect(13.0, -22.0, 6.0, 4.0), 6.0, Edging::Rail);
    let ends = ("nave-ramp/head", "nave-ramp/foot");
    ways.strip(
        "nave-ramp/flight",
        ends,
        [-10.0, 12.0, -22.0],
        [10.0, 6.0, -22.0],
        4.0,
        Edging::Rail,
    );
    ways.plan.link("upper-nave", "nave-ramp/head");
    ways.plan.link("nave-ramp/foot", "east-dock");

    let seat = |dock: Vec3, toward: Vec2| {
        let offset = toward.normalize() * BRIDGE_SEAT;
        dock + Vec3::new(offset.x, 0.0, offset.y)
    };
    let deck =
        Surface::ramp("great-bridge", seat(WEST, CROSSING), seat(EAST, -CROSSING), BRIDGE_WIDTH);
    ways.surface(deck, Edging::None, 0.5);
    ways.plan.link("west-dock", "great-bridge");
    ways.plan.link("great-bridge", "east-dock");
}

/// The pump passage: down under both crossings, then up behind the facades.
fn lower_lane(ways: &mut Ways) {
    // The delivery ramp leaves the plaza at an angle and enters a small forecourt.
    let forecourt = chamfer(&square(12.75, 12.75, 4.5), -INWARD, LANE_WIDTH);
    ways.floor("lane/forecourt", forecourt, 0.0, Edging::Parapet);
    let diagonal = |corner: f32, side: f32| {
        let d = corner + side * LANE_WIDTH * 0.5 / std::f32::consts::SQRT_2;
        Vec3::new(d, 0.0, d)
    };
    ways.strip(
        "lane/delivery",
        ("lower-plaza", "lane/forecourt"),
        diagonal(16.0, 1.0),
        diagonal(15.0, -1.0),
        LANE_WIDTH,
        Edging::Rail,
    );
    for (name, x, y, z) in [
        ("lane/gate", 12.0, 0.0, 5.0),
        ("lane/foot", 3.0, -2.0, 5.0),
        ("lane/bend", 3.0, -2.0, -10.0),
        ("lane/corner", 12.0, -2.0, -10.0),
        ("lane/sump", 12.0, -2.0, -26.0),
        ("lane/half-landing", 4.0, 0.0, -26.0),
        ("lane/switchback", 4.0, 2.0, -33.0),
        ("lane/loading", 22.0, 6.0, -33.0),
    ] {
        ways.floor(name, square(x, z, LANE_WIDTH), y, Edging::Rail);
    }
    // A hollow service room replaces the straight run between the two crossings.
    ways.floor("lane/pump-room", rect(7.5, -10.0, 6.0, LANE_WIDTH), -2.0, Edging::None);
    ways.plan.link("lane/bend", "lane/pump-room");
    ways.plan.link("lane/pump-room", "lane/corner");
    ways.floor("lane/pump-alcove", rect(7.25, -12.75, 5.5, 2.5), -2.0, Edging::None);
    ways.plan.link("lane/pump-room", "lane/pump-alcove");

    let mut strip = |name, ends, a: [f32; 3], b: [f32; 3]| {
        ways.strip(name, ends, a, b, LANE_WIDTH, Edging::Rail);
    };
    strip("lane/porch", ("lane/forecourt", "lane/gate"), [12.0, 0.0, 10.5], [12.0, 0.0, 6.5]);
    strip("lane/descent", ("lane/gate", "lane/foot"), [10.5, 0.0, 5.0], [4.5, -2.0, 5.0]);
    strip("lane/underpass", ("lane/foot", "lane/bend"), [3.0, -2.0, 3.5], [3.0, -2.0, -8.5]);
    strip(
        "lane/undercroft",
        ("lane/corner", "lane/sump"),
        [12.0, -2.0, -11.5],
        [12.0, -2.0, -24.5],
    );
    strip(
        "lane/first-climb",
        ("lane/sump", "lane/half-landing"),
        [10.5, -2.0, -26.0],
        [5.5, 0.0, -26.0],
    );
    strip(
        "lane/second-climb",
        ("lane/half-landing", "lane/switchback"),
        [4.0, 0.0, -27.5],
        [4.0, 2.0, -31.5],
    );
    strip(
        "lane/back-stairs",
        ("lane/switchback", "lane/loading"),
        [5.5, 2.0, -33.0],
        [20.5, 6.0, -33.0],
    );
    strip("lane/yard", ("lane/loading", "east-dock"), [22.0, 6.0, -31.5], [22.0, 6.0, -28.0]);
}

/// The outer path along the drop, from the Lower Plaza up to the West Dock.
fn quay(ways: &mut Ways) {
    for (name, x, y, z) in [
        ("quay/corner", 10.0, 0.0, 22.0),
        ("quay/east-turn", 10.0, 2.0, 30.0),
        ("quay/west-turn", 1.0, 2.0, 30.0),
        ("quay/overlook", 1.0, 4.0, 22.0),
    ] {
        ways.floor(name, square(x, z, LOOP_WIDTH), y, Edging::Rail);
    }
    let mut strip = |name, ends, a: [f32; 3], b: [f32; 3]| {
        ways.strip(name, ends, a, b, LOOP_WIDTH, Edging::Rail);
    };
    strip("quay/entrance", ("lower-plaza", "quay/corner"), [16.0, 0.0, 22.0], [11.8, 0.0, 22.0]);
    strip(
        "quay/first-steps",
        ("quay/corner", "quay/east-turn"),
        [10.0, 0.0, 23.8],
        [10.0, 2.0, 28.2],
    );
    strip("quay/walk", ("quay/east-turn", "quay/west-turn"), [8.2, 2.0, 30.0], [2.8, 2.0, 30.0]);
    strip(
        "quay/second-steps",
        ("quay/west-turn", "quay/overlook"),
        [1.0, 2.0, 28.2],
        [1.0, 4.0, 23.8],
    );
    strip("quay/ramp", ("quay/overlook", "west-dock"), [-0.8, 4.0, 22.0], [-16.0, 6.0, 22.0]);
    // A quiet dead end over the shaft, facing the bridge.
    ways.floor("quay/balcony", rect(1.0, 17.9, LOOP_WIDTH, 4.6), 4.0, Edging::Rail);
    ways.plan.link("quay/overlook", "quay/balcony");
}

/// The street that climbs from the West Dock, under the foundry, to the nave.
fn foundry_street(ways: &mut Ways) {
    ways.floor("foundry-street/foot", rect(-24.0, 12.0, 7.6, LOOP_WIDTH), 6.0, Edging::Rail);
    ways.floor("foundry-street/terrace", rect(-24.0, -2.0, 7.6, LOOP_WIDTH), 9.0, Edging::Rail);
    let mut strip = |name, ends, a: [f32; 3], b: [f32; 3]| {
        ways.strip(name, ends, a, b, LOOP_WIDTH, Edging::Rail);
    };
    strip(
        "foundry-street/entrance",
        ("west-dock", "foundry-street/foot"),
        [-22.0, 6.0, 16.0],
        [-22.0, 6.0, 13.8],
    );
    strip(
        "foundry-street/lower-flight",
        ("foundry-street/foot", "foundry-street/terrace"),
        [-26.0, 6.0, 10.2],
        [-26.0, 9.0, -0.2],
    );
    strip(
        "foundry-street/upper-flight",
        ("foundry-street/terrace", "upper-nave"),
        [-22.0, 9.0, -3.8],
        [-22.0, 12.0, -16.0],
    );
}

pub fn build(site: &mut Site) {
    site.owner("ground", 0).fill(
        "bed",
        Role::Foundation,
        [-120.0, 120.0],
        [-120.0, 120.0],
        [GROUND - 2.0, GROUND],
    );
    dock_base(site, "lower-plaza", (22.0, 22.0), 0.0);
    dock_base(site, "west-dock", (WEST.x, WEST.z), WEST.y);
    dock_base(site, "east-dock", (EAST.x, EAST.z), EAST.y);
    dock_base(site, "upper-nave", (NAVE.x, NAVE.z), NAVE.y);
    lane_works(site);
    pump_room(site);
    quay_works(site);
    street_works(site);
    nave_ramp(site);
    great_bridge(site);
    nave(site);
    belfry(site);
    crane(site, "west-dock-crane", (-29.4, 28.2), 6.0, Vec2::new(0.75, -0.66));
    crane(site, "east-dock-crane", (15.2, -29.2), 6.0, Vec2::new(0.62, 0.78));
}

/// A massive core with corner piers and string courses, topped by the dock plate.
fn dock_base(site: &mut Site, group: &str, (x, z): (f32, f32), level: f32) {
    let under = level - 0.5;
    let around = |half: f32| ([x - half, x + half], [z - half, z + half]);
    let (cx, cz) = around(5.0);
    let (sx, sz) = around(5.7);
    site.owner(group, 0).mass("core", Role::Volume, cx, cz, [GROUND, under]).mass(
        "cap",
        Role::Slab,
        sx,
        sz,
        [under - 1.2, under],
    );
    for (i, (kx, kz)) in
        [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)].into_iter().enumerate()
    {
        let (px, pz) = (x + kx * 4.9, z + kz * 4.9);
        site.mass(
            &format!("pier/{i}"),
            Role::Column,
            [px - 0.7, px + 0.7],
            [pz - 0.7, pz + 0.7],
            [GROUND, under - 1.2],
        );
    }
    let mut y = level - 5.0;
    let mut course = 0;
    while y > GROUND + 4.0 {
        let (rx, rz) = around(5.45);
        site.mass(&format!("course/{course}"), Role::Slab, rx, rz, [y - 0.6, y]);
        y -= 7.0;
        course += 1;
    }
}

fn pier(site: &mut Site, name: &str, at: (f32, f32), size: f32, y: (f32, f32)) {
    site.block(&format!("pier/{name}"), Role::Column, at, (size, size), y);
}

fn lane_works(site: &mut Site) {
    site.owner("lane-works", 0)
        .fill("south", Role::Volume, [0.0, 18.0], [0.0, 18.0], [GROUND, -5.0])
        .fill("north", Role::Volume, [0.0, 16.0], [-28.5, -2.0], [GROUND, -5.8])
        .fill("rear", Role::Volume, [0.5, 27.0], [-36.5, -28.5], [GROUND, -1.6]);
    for (name, x, z, base, level) in [
        ("forecourt", 12.6, 12.6, -5.0, 0.0),
        ("gate", 12.0, 5.0, -5.0, 0.0),
        ("foot", 3.0, 5.0, -5.0, -2.0),
        ("bend", 3.0, -10.0, -5.8, -2.0),
        ("corner", 12.0, -10.0, -5.8, -2.0),
        ("sump", 12.0, -26.0, -5.8, -2.0),
        ("half-landing", 4.0, -26.0, -5.8, 0.0),
        ("switchback", 4.0, -33.0, -1.6, 2.0),
        ("loading", 22.0, -33.0, -1.6, 6.0),
    ] {
        pier(site, name, (x, z), 2.2, (base, level - 0.5));
    }
    // The portal frame over the first steps down.
    site.fill("frame/west", Role::Column, [10.02, 10.5], [7.1, 10.4], [-5.0, 4.0])
        .fill("frame/east", Role::Column, [13.5, 13.98], [7.1, 10.4], [-5.0, 4.0])
        .fill("frame/lintel", Role::Slab, [9.7, 14.3], [6.9, 10.6], [4.0, 4.7]);
    // Retaining walls hold the ground back from the sunken runs.
    site.mass("wall/underpass", Role::Volume, [4.8, 5.4], [-8.2, 3.2], [-5.8, -0.6])
        .mass("wall/undercroft-west", Role::Volume, [9.6, 10.2], [-24.2, -17.4], [-5.8, 0.4])
        .mass("wall/undercroft-east", Role::Volume, [13.8, 14.5], [-29.0, -7.0], [-5.8, 0.4])
        .mass("wall/sump", Role::Volume, [5.8, 14.5], [-28.5, -27.8], [-5.8, 1.0]);
    for i in 0..4_u8 {
        let z = -13.0 - f32::from(i) * 3.1;
        site.mass(
            &format!("buttress/{i}"),
            Role::Volume,
            [13.6, 14.2],
            [z - 0.35, z + 0.35],
            [-5.8, 1.6],
        );
    }
}

/// The lane runs through a low room with pumps along its far wall.
fn pump_room(site: &mut Site) {
    let floor = -2.5;
    site.owner("pump-room", 0)
        .fill("base", Role::Volume, [4.5, 10.5], [-17.0, -8.1], [-5.8, floor])
        .fill("wall/far", Role::Wall, [4.1, 10.4], [-17.4, -17.0], [-5.8, 1.4])
        .fill("wall/south", Role::Wall, [4.5, 10.5], [-8.5, -8.1], [floor, 1.4])
        .fill("wall/west", Role::Wall, [4.1, 4.5], [-17.0, -11.8], [-5.8, 1.4])
        .fill("wall/east", Role::Wall, [10.0, 10.4], [-17.0, -11.8], [-5.8, 1.4])
        .fill("lintel/west", Role::Beam, [4.1, 4.5], [-11.8, -8.1], [0.8, 1.4])
        .fill("lintel/east", Role::Beam, [10.0, 10.4], [-11.8, -8.1], [0.8, 1.4]);
    for i in 0..3_u8 {
        let x = 4.1 + 2.27 * f32::from(i);
        site.fill(&format!("roof/{i}/near"), Role::Slab, [x, x + 2.26], [-12.6, -8.1], [1.4, 1.75])
            .fill(&format!("roof/{i}/far"), Role::Slab, [x, x + 2.26], [-17.4, -12.6], [1.4, 1.75]);
    }
    for i in 0..3_u8 {
        let x = 5.5 + 2.0 * f32::from(i);
        site.drum(&format!("pump/{i}"), Role::Volume, (x, -15.6), 0.75, [floor, -0.4]).fill(
            &format!("pipe/{i}"),
            Role::Trim,
            [x - 0.14, x + 0.14],
            [-15.74, -15.46],
            [-0.4, 1.4],
        );
    }
    site.fill("curb", Role::Wall, [4.5, 10.0], [-14.3, -14.0], [floor, -1.2]);
}

fn quay_works(site: &mut Site) {
    site.owner("quay-works", 0).fill(
        "terrace",
        Role::Volume,
        [-14.0, 14.0],
        [18.5, 33.5],
        [GROUND, -1.0],
    );
    for (name, x, z, level) in [
        ("corner", 10.0, 22.0, 0.0),
        ("east-turn", 10.0, 30.0, 2.0),
        ("west-turn", 1.0, 30.0, 2.0),
        ("overlook", 1.0, 22.0, 4.0),
    ] {
        pier(site, name, (x, z), 2.6, (-1.0, level - 0.5));
    }
    // A bent halves the span of the long ramp.
    for (i, z) in [20.7, 23.3].into_iter().enumerate() {
        site.fill(
            &format!("bent/{i}"),
            Role::Column,
            [-8.4, -7.8],
            [z - 0.3, z + 0.3],
            [-1.0, 4.0],
        );
    }
    site.fill("bent/cap", Role::Beam, [-8.5, -7.7], [20.2, 23.8], [4.0, 4.46]);
    // The balcony leans out over the shaft on two raking brackets.
    for (i, x) in [-0.3, 2.3].into_iter().enumerate() {
        site.beam(
            &format!("bracket/{i}"),
            Role::Bracket,
            [x, -3.2, 18.6],
            [x, 3.2, 16.0],
            (0.4, 0.5),
        );
    }
    site.fill("bracket/tie", Role::Beam, [-0.8, 2.8], [15.8, 16.4], [3.0, 3.5]);
}

fn street_works(site: &mut Site) {
    site.owner("street-works", 0)
        .fill("terrace", Role::Volume, [-38.0, -6.0], [-17.0, -3.0], [GROUND, 5.0])
        .fill("west", Role::Volume, [-39.5, -28.6], [-3.0, 32.0], [GROUND, 5.0]);
    for (name, x, z, y) in [
        ("foot-west", -26.4, 12.0, (GROUND, 5.5)),
        ("foot-east", -21.8, 12.0, (GROUND, 5.5)),
        ("terrace-west", -26.4, -2.0, (GROUND, 8.5)),
        ("terrace-east", -21.8, -2.0, (GROUND, 8.5)),
    ] {
        pier(site, name, (x, z), 1.8, y);
    }
    // Ties brace the tall piers across the open shaft.
    for (i, y) in [-8.0, -22.0, -36.0].into_iter().enumerate() {
        for (label, z) in [("south", 12.0), ("north", -2.0)] {
            let name = format!("tie/{label}/{i}");
            site.fill(&name, Role::Beam, [-25.5, -22.7], [z - 0.3, z + 0.3], [y, y + 0.9]);
        }
        let name = format!("tie/west/{i}");
        site.fill(&name, Role::Beam, [-26.7, -26.1], [-1.1, 11.1], [y - 1.6, y - 0.8]);
    }
}

/// Bents carry the ramp from the nave. The last frame straddles the lower lane.
fn nave_ramp(site: &mut Site) {
    site.owner("nave-ramp", 0);
    let soffit = |x: f32| (12.0 - (x + 10.0) * 0.3 - 0.55).min(11.5);
    for (i, (x, base)) in [(-12.0, GROUND), (-5.0, GROUND), (2.2, -5.8)].into_iter().enumerate() {
        let top = soffit(x + 0.4);
        for (k, z) in [-23.5, -20.5].into_iter().enumerate() {
            site.fill(
                &format!("bent/{i}/{k}"),
                Role::Column,
                [x - 0.4, x + 0.4],
                [z - 0.4, z + 0.4],
                [base, top - 0.6],
            );
        }
        site.fill(
            &format!("bent/{i}/cap"),
            Role::Beam,
            [x - 0.4, x + 0.4],
            [-24.0, -20.0],
            [top - 0.6, top],
        );
        let mut y = top - 7.0;
        let mut tie = 0;
        while y > base + 3.0 {
            let name = format!("bent/{i}/tie/{tie}");
            site.fill(&name, Role::Beam, [x - 0.25, x + 0.25], [-23.1, -20.9], [y, y + 0.6]);
            y -= 9.0;
            tie += 1;
        }
    }
    for (label, z) in [("far", -23.6), ("near", -20.4)] {
        site.fill(
            &format!("frame/{label}/west"),
            Role::Column,
            [9.3, 10.1],
            [z - 0.4, z + 0.4],
            [-5.8, 4.8],
        )
        .fill(
            &format!("frame/{label}/east"),
            Role::Column,
            [14.6, 15.4],
            [z - 0.4, z + 0.4],
            [-5.8, 4.8],
        )
        .fill(
            &format!("frame/{label}/beam"),
            Role::Beam,
            [9.3, 15.4],
            [z - 0.3, z + 0.3],
            [4.8, 5.5],
        );
    }
    // Stringers give the flight a visible depth.
    for (label, z) in [("far", -23.7), ("near", -20.3)] {
        site.beam(
            &format!("stringer/{label}"),
            Role::Trim,
            [-10.0, 11.3, z],
            [10.0, 5.3, z],
            (0.3, 0.5),
        );
    }
}

/// Two half-through trusses. The top chord doubles as the parapet.
fn great_bridge(site: &mut Site) {
    site.owner("great-bridge", 0);
    let along = CROSSING.normalize();
    let side = Vec2::new(-along.y, along.x);
    let length = WEST.distance(EAST);
    let at = |distance: f32, offset: f32, y: f32| {
        let p = along * distance + side * offset;
        Vec3::new(WEST.x + p.x, y, WEST.z + p.y)
    };
    let (low, high) = (3.2, 7.0);
    let (first, last) = (BRIDGE_SEAT + 0.15, length - BRIDGE_SEAT - 0.15);
    let panels = 14;
    let station = |i: usize| first + (last - first) * i as f32 / panels as f32;
    for (label, sign) in [("near", 1.0), ("far", -1.0)] {
        let offset = sign * (BRIDGE_WIDTH * 0.5 + 0.17);
        // The bottom chord runs into both dock cores.
        site.beam(
            &format!("{label}/bottom"),
            Role::Beam,
            at(4.2, offset, low),
            at(length - 4.2, offset, low),
            (0.34, 0.6),
        );
        site.beam(
            &format!("{label}/top"),
            Role::Beam,
            at(first, offset, high),
            at(last, offset, high),
            (0.34, 0.34),
        );
        for i in 0..=panels {
            let s = station(i);
            site.post(
                &format!("{label}/post/{i}"),
                Role::Beam,
                at(s, offset, low),
                high,
                (0.3, 0.26),
                along,
            );
            if i < panels {
                let (from, to) = if i % 2 == 0 { (low, high) } else { (high, low) };
                site.beam(
                    &format!("{label}/brace/{i}"),
                    Role::Beam,
                    at(s, offset, from),
                    at(station(i + 1), offset, to),
                    (0.22, 0.26),
                );
            }
        }
        // Raking struts tie both ends into the dock cores.
        // The east pair stays flat enough to clear the undercroft.
        let struts = [("west", 4.4, 14.0, -5.0), ("east", length - 4.4, length - 11.0, 1.6)];
        for (end, from, to, foot) in struts {
            site.beam(
                &format!("{label}/strut/{end}"),
                Role::Bracket,
                at(from, offset * 0.8, foot),
                at(to, offset, low),
                (0.5, 0.6),
            );
        }
    }
    let reach = BRIDGE_WIDTH * 0.5 + 0.1;
    for i in 0..=panels {
        let s = station(i);
        site.beam(
            &format!("floor-beam/{i}"),
            Role::Beam,
            at(s, -reach, 5.25),
            at(s, reach, 5.25),
            (0.3, 0.5),
        );
    }
}

/// Four pillars, a clerestory, and an eight-meter ceiling divided into bays.
fn nave(site: &mut Site) {
    let (x, z, floor) = (NAVE.x, NAVE.z, NAVE.y);
    let (spring, ceiling) = (floor + 6.6, floor + 8.0);
    site.owner("nave", 0);
    for (i, (kx, kz)) in
        [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)].into_iter().enumerate()
    {
        let (px, pz) = (x + kx * 5.46, z + kz * 5.46);
        site.block(
            &format!("pillar/{i}"),
            Role::Column,
            (px, pz),
            (1.3, 1.3),
            (floor - 0.5, spring),
        )
        .block(
            &format!("capital/{i}"),
            Role::Slab,
            (px, pz),
            (1.7, 1.7),
            (spring - 0.5, spring),
        );
    }
    for (label, k) in [("west", -1.0), ("east", 1.0)] {
        let px = x + k * 5.35;
        site.fill(
            &format!("arcade/{label}"),
            Role::Beam,
            [px - 0.5, px + 0.5],
            [z - 6.0, z + 6.0],
            [spring, ceiling],
        );
    }
    for (label, k) in [("north", -1.0), ("south", 1.0)] {
        let pz = z + k * 5.35;
        site.fill(
            &format!("arcade/{label}"),
            Role::Beam,
            [x - 4.85, x + 4.85],
            [pz - 0.5, pz + 0.5],
            [spring, ceiling],
        );
    }
    // Side aisles are roofed, the middle rises to a clerestory.
    for i in 0..4_u8 {
        let a = z - 6.2 + 3.1 * f32::from(i);
        let bay = [a, a + 3.08];
        site.fill(
            &format!("roof/west/{i}"),
            Role::Slab,
            [x - 6.2, x - 2.0],
            bay,
            [ceiling, ceiling + 0.45],
        )
        .fill(
            &format!("roof/east/{i}"),
            Role::Slab,
            [x + 2.0, x + 6.2],
            bay,
            [ceiling, ceiling + 0.45],
        )
        .fill(
            &format!("roof/crown/{i}"),
            Role::Slab,
            [x - 2.5, x + 2.5],
            bay,
            [ceiling + 2.4, ceiling + 2.8],
        );
        for (label, px) in [("west", x - 2.2), ("east", x + 2.2)] {
            let post = [px - 0.2, px + 0.2];
            site.fill(
                &format!("clerestory/{label}/{i}"),
                Role::Column,
                post,
                [a + 1.3, a + 1.8],
                [ceiling + 0.45, ceiling + 2.4],
            );
        }
    }
    for i in 0..3_u8 {
        let pz = z - 3.1 + 3.1 * f32::from(i);
        site.fill(
            &format!("rib/{i}"),
            Role::Beam,
            [x - 5.0, x + 5.0],
            [pz - 0.25, pz + 0.25],
            [ceiling - 0.6, ceiling],
        );
    }
    // Two closed sides, pierced by tall lights. The other two stay open to the docks.
    let lights = [-4.7, -1.75, 1.75, 4.7];
    site.fill(
        "wall/north",
        Role::Wall,
        [x - 6.4, x + 6.4],
        [z - 6.6, z - 6.15],
        [floor - 1.7, floor + 1.6],
    )
    .fill(
        "wall/west",
        Role::Wall,
        [x - 6.6, x - 6.15],
        [z - 6.15, z + 6.2],
        [floor - 1.7, floor + 1.6],
    );
    for (i, k) in lights.into_iter().enumerate() {
        site.fill(
            &format!("mullion/north/{i}"),
            Role::Column,
            [x + k - 0.45, x + k + 0.45],
            [z - 6.6, z - 6.15],
            [floor + 1.6, spring + 0.3],
        )
        .fill(
            &format!("mullion/west/{i}"),
            Role::Column,
            [x - 6.6, x - 6.15],
            [z + k - 0.45, z + k + 0.45],
            [floor + 1.6, spring + 0.3],
        );
    }
    site.fill(
        "lintel/north",
        Role::Beam,
        [x - 6.4, x + 6.4],
        [z - 6.6, z - 5.85],
        [spring + 0.3, ceiling],
    )
    .fill(
        "lintel/west",
        Role::Beam,
        [x - 6.6, x - 5.85],
        [z - 5.85, z + 6.2],
        [spring + 0.3, ceiling],
    );
}

/// Open-topped tower beside the nave, the landmark of the district.
fn belfry(site: &mut Site) {
    let (x, z) = (-33.5, -34.0);
    let around = |half: f32| ([x - half, x + half], [z - half, z + half]);
    let (bx, bz) = around(5.0);
    site.owner("belfry", 0).mass("shaft", Role::Volume, bx, bz, [GROUND, 24.0]).facade(
        "skin",
        bx,
        bz,
        [-10.0, 24.0],
        2.5,
        6.8,
    );
    let (cx, cz) = around(5.6);
    site.fill("gallery", Role::Slab, cx, cz, [24.0, 24.8]);
    for (i, (kx, kz)) in
        [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)].into_iter().enumerate()
    {
        let (px, pz) = (x + kx * 4.2, z + kz * 4.2);
        site.block(&format!("post/{i}"), Role::Column, (px, pz), (1.7, 1.7), (24.8, 37.0)).block(
            &format!("pinnacle/{i}"),
            Role::Column,
            (px, pz),
            (0.9, 0.9),
            (38.4, 42.5),
        );
    }
    let ring = [
        ("west", [x - 5.4, x - 3.0], [z - 5.4, z + 5.4]),
        ("east", [x + 3.0, x + 5.4], [z - 5.4, z + 5.4]),
        ("north", [x - 3.0, x + 3.0], [z - 5.4, z - 3.0]),
        ("south", [x - 3.0, x + 3.0], [z + 3.0, z + 5.4]),
    ];
    for (label, rx, rz) in ring {
        site.fill(&format!("crown/{label}"), Role::Beam, rx, rz, [37.0, 38.4]);
    }
    site.fill("yoke", Role::Beam, [x - 3.4, x + 3.4], [z - 0.35, z + 0.35], [37.2, 38.0])
        .drum("bell", Role::Trim, (x, z), 1.9, [32.5, 36.4])
        .fill("bell/stem", Role::Trim, [x - 0.3, x + 0.3], [z - 0.3, z + 0.3], [36.4, 37.2]);
}

/// A slewing crane anchored beside a dock, with its jib over the landing.
fn crane(site: &mut Site, group: &str, (x, z): (f32, f32), level: f32, toward: Vec2) {
    let toward = toward.normalize();
    let at = |d: f32, y: f32| Vec3::new(x + toward.x * d, y, z + toward.y * d);
    let head = level + 13.0;
    site.owner(group, 1)
        .block("base", Role::Volume, (x, z), (2.6, 2.6), (GROUND, level - 1.0))
        .block("mast", Role::Column, (x, z), (1.0, 1.0), (level - 1.0, head + 2.6))
        .beam("jib", Role::Bracket, at(-3.4, head), at(10.5, head), (0.7, 0.7))
        .beam("tie/front", Role::Trim, at(0.0, head + 2.5), at(8.4, head + 0.3), (0.14, 0.14))
        .beam("tie/back", Role::Trim, at(0.0, head + 2.5), at(-3.0, head + 0.3), (0.14, 0.14));
    let weight = at(-3.0, head - 1.0);
    site.block(
        "counterweight",
        Role::Trim,
        (weight.x, weight.z),
        (1.5, 1.5),
        (head - 1.5, head - 0.2),
    );
    let hook = at(8.6, head);
    site.block("cable", Role::Trim, (hook.x, hook.z), (0.1, 0.1), (level + 6.4, head)).block(
        "hook",
        Role::Trim,
        (hook.x, hook.z),
        (0.6, 0.6),
        (level + 5.8, level + 6.5),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chamfered_docks_meet_the_bridge_on_a_full_width_edge() {
        let mut ways = Ways::default();
        lay_out(&mut ways);
        let map = ways.plan.build().unwrap();
        let bridge = map.surface_named("great-bridge").unwrap();
        let widths: Vec<_> = map.exits(bridge.id).map(|p| p.width()).collect();
        assert_eq!(widths.len(), 2);
        assert!(widths.iter().all(|w| (w - BRIDGE_WIDTH).abs() < 0.01), "{widths:?}");
    }
}
