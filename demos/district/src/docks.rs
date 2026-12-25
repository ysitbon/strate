//! The docks themselves: landings, the lower lane, and the Great Bridge.

use glam::{Vec2, Vec3};
use strate_core::structure::Role;
use strate_core::surface::Surface;

use crate::district::GROUND;
use crate::site::Site;
use crate::ways::{Edging, Ways, chamfer, square};

pub const LANE_WIDTH: f32 = 3.0;
pub const BRIDGE_WIDTH: f32 = 3.8;

/// Toward the center of the docks from the Lower Plaza.
const INWARD: Vec2 = Vec2::new(-1.0, -1.0);
/// From the West Dock to the East Dock.
const CROSSING: Vec2 = Vec2::new(1.0, -1.0);
const WEST: Vec3 = Vec3::new(-22.0, 6.0, 22.0);
const EAST: Vec3 = Vec3::new(22.0, 6.0, -22.0);
/// Distance from the center of a dock to the edge cut for the bridge.
const BRIDGE_SEAT: f32 = 6.0 * std::f32::consts::SQRT_2 - BRIDGE_WIDTH * 0.5;

pub fn lay_out(ways: &mut Ways) {
    let plaza = chamfer(&square(22.0, 22.0, 12.0), INWARD, LANE_WIDTH);
    ways.floor("lower-plaza", plaza, 0.0, Edging::Parapet);
    let west = chamfer(&square(WEST.x, WEST.z, 12.0), CROSSING, BRIDGE_WIDTH);
    ways.floor("west-dock", west, WEST.y, Edging::Parapet);
    let east = chamfer(&square(EAST.x, EAST.z, 12.0), -CROSSING, BRIDGE_WIDTH);
    ways.floor("east-dock", east, EAST.y, Edging::Parapet);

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
    ] {
        ways.floor(name, square(x, z, LANE_WIDTH), y, Edging::Rail);
    }
    let mut strip = |name, ends, a: [f32; 3], b: [f32; 3]| {
        ways.strip(name, ends, a, b, LANE_WIDTH, Edging::Rail);
    };
    strip(
        "lane/porch",
        ("lane/forecourt", "lane/gate"),
        [12.0, 0.0, 10.5],
        [12.0, 0.0, 6.5],
    );
    strip(
        "lane/descent",
        ("lane/gate", "lane/foot"),
        [10.5, 0.0, 5.0],
        [4.5, -2.0, 5.0],
    );
    strip(
        "lane/underpass",
        ("lane/foot", "lane/bend"),
        [3.0, -2.0, 3.5],
        [3.0, -2.0, -8.5],
    );

    let seat = |dock: Vec3, toward: Vec2| {
        let offset = toward.normalize() * BRIDGE_SEAT;
        dock + Vec3::new(offset.x, 0.0, offset.y)
    };
    let deck = Surface::ramp(
        "great-bridge",
        seat(WEST, CROSSING),
        seat(EAST, -CROSSING),
        BRIDGE_WIDTH,
    );
    ways.surface(deck, Edging::None, 0.5);
    ways.plan.link("west-dock", "great-bridge");
    ways.plan.link("great-bridge", "east-dock");
}

pub fn build(site: &mut Site) {
    site.owner("ground", 0).block(
        "bed",
        Role::Foundation,
        (0.0, 0.0),
        (240.0, 240.0),
        (GROUND - 2.0, GROUND),
    );
    dock_base(site, "lower-plaza", (22.0, 22.0), 0.0);
    dock_base(site, "west-dock", (WEST.x, WEST.z), WEST.y);
    dock_base(site, "east-dock", (EAST.x, EAST.z), EAST.y);
    lane_base(site);
    great_bridge(site);
    far_wall(site);
}

/// A massive core with corner piers and string courses, topped by the dock plate.
fn dock_base(site: &mut Site, group: &str, (x, z): (f32, f32), level: f32) {
    let under = level - 0.5;
    site.owner(group, 0)
        .block("core", Role::Volume, (x, z), (10.0, 10.0), (GROUND, under))
        .block(
            "cap",
            Role::Slab,
            (x, z),
            (11.4, 11.4),
            (under - 1.2, under),
        );
    for (i, (sx, sz)) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)]
        .into_iter()
        .enumerate()
    {
        let corner = (x + sx * 4.9, z + sz * 4.9);
        site.block(
            &format!("pier/{i}"),
            Role::Column,
            corner,
            (1.4, 1.4),
            (GROUND, under - 1.2),
        );
    }
    let mut y = level - 5.0;
    let mut course = 0;
    while y > GROUND + 4.0 {
        site.block(
            &format!("course/{course}"),
            Role::Slab,
            (x, z),
            (10.9, 10.9),
            (y - 0.6, y),
        );
        y -= 7.0;
        course += 1;
    }
}

fn lane_base(site: &mut Site) {
    site.owner("lane-works", 0)
        .block(
            "south",
            Role::Volume,
            (9.0, 9.0),
            (18.0, 18.0),
            (GROUND, -5.0),
        )
        .block(
            "north",
            Role::Volume,
            (8.0, -13.0),
            (16.0, 22.0),
            (GROUND, -5.8),
        );
    for (name, x, z, base, level) in [
        ("forecourt", 12.6, 12.6, -5.0, 0.0),
        ("gate", 12.0, 5.0, -5.0, 0.0),
        ("foot", 3.0, 5.0, -5.0, -2.0),
        ("bend", 3.0, -10.0, -5.8, -2.0),
    ] {
        site.block(
            &format!("pier/{name}"),
            Role::Column,
            (x, z),
            (2.2, 2.2),
            (base, level - 0.5),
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

/// Distant masses that give the drop a scale.
fn far_wall(site: &mut Site) {
    site.owner("far-wall", 0);
    for i in 0..8_u16 {
        let step = f32::from(i);
        let u = -46.0 + step * 13.0;
        let (h, k) = (6.0 + (step * 7.3) % 17.0, 9.0 + (step * 5.1) % 13.0);
        site.block(
            &format!("north/{i}"),
            Role::Volume,
            (u, -56.0),
            (12.0, 12.0),
            (GROUND, h),
        )
        .block(
            &format!("west/{i}"),
            Role::Volume,
            (-56.0, u),
            (12.0, 12.0),
            (GROUND, k),
        );
    }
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
        assert!(
            widths.iter().all(|w| (w - BRIDGE_WIDTH).abs() < 0.01),
            "{widths:?}"
        );
    }
}
