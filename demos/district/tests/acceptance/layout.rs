//! Acceptance tests for the reference layout. No renderer is involved.

use crate::explorer::Explorer;
use district_demo::{BODY, CLEARANCE, District, Landmark};
use glam::{Vec2, Vec3Swizzles};
use strate_core::id::SurfaceId;
use strate_core::routes::shortest_route;
use strate_core::structure::all_obstructions;

#[test]
fn every_part_reaches_a_foundation() {
    let district = District::reference();
    let floating: Vec<_> = district
        .structure
        .unsupported()
        .into_iter()
        .map(|id| district.structure.part(id).unwrap().name.clone())
        .collect();
    assert!(floating.is_empty(), "{} floating parts: {floating:#?}", floating.len());
}

#[test]
fn walking_space_is_free_of_solids() {
    let district = District::reference();
    let blocked: Vec<_> = all_obstructions(&district.structure, &district.map, CLEARANCE)
        .into_iter()
        .map(|(surface, part)| {
            let surface = &district.map.surface(surface).unwrap().name;
            format!("{surface} <- {}", district.structure.part(part).unwrap().name)
        })
        .collect();
    assert!(blocked.is_empty(), "{} obstructions: {blocked:#?}", blocked.len());
}

#[test]
fn the_first_crossing_keeps_both_levels_apart() {
    let district = District::reference();
    let mut below = Explorer::at(&district, Landmark::LowerPlaza);
    below.follow(&["lane/forecourt", "lane/gate", "lane/foot"]);
    below.walk_to(3.0, -3.0);
    assert_eq!((below.surface(), below.elevation()), ("lane/underpass", -2.0));
    // Turn around right under the deck, then come back.
    below.walk_to(3.0, 2.0);
    below.walk_to(3.0, -3.0);
    assert_eq!(below.elevation(), -2.0);

    for (start, end) in
        [(Landmark::WestDock, Landmark::EastDock), (Landmark::EastDock, Landmark::WestDock)]
    {
        let mut above = Explorer::at(&district, start);
        above.walk_to(3.0, -3.0);
        assert_eq!((above.surface(), above.elevation()), ("great-bridge", 6.0));
        above.follow(&[end.surface_name()]);
    }
}

#[test]
fn reconstruction_is_deterministic() {
    let (a, b) = (District::reference(), District::reference());
    assert!(a.structure.parts().eq(b.structure.parts()));
    assert_eq!(a.map.surfaces(), b.map.surfaces());
    assert_eq!(a.map.portals(), b.map.portals());
}

#[test]
fn the_second_crossing_keeps_both_levels_apart() {
    let district = District::reference();
    let mut below = Explorer::on(&district, "lane/corner");
    below.walk_to(12.0, -22.0);
    assert_eq!((below.surface(), below.elevation()), ("lane/undercroft", -2.0));
    let mut above = Explorer::at(&district, Landmark::EastDock);
    above.walk_to(12.0, -22.0);
    assert_eq!((above.surface(), above.elevation()), ("nave-ramp/foot", 6.0));
    let [low, high] = [below.footing.surface, above.footing.surface];
    assert!(district.map.exits(low).all(|p| p.other(low) != high));
}

#[test]
fn every_link_can_be_walked_both_ways() {
    let district = District::reference();
    for portal in district.map.portals() {
        for (from, to) in [(portal.a, portal.b), (portal.b, portal.a)] {
            let name = |id| district.map.surface(id).unwrap().name.as_str();
            let mut explorer = Explorer::on(&district, name(from));
            explorer.travel(to, |p| p.id == portal.id);
            assert_eq!(explorer.visited, [from, to], "{} to {}", name(from), name(to));
        }
    }
}

#[test]
fn the_outer_loop_closes_in_both_directions() {
    let district = District::reference();
    let mut stops = [
        "quay/overlook",
        "west-dock",
        "foundry-street/terrace",
        "upper-nave",
        "east-dock",
        "street/terrace",
        "lower-plaza",
    ];
    let mut explorer = Explorer::at(&district, Landmark::LowerPlaza);
    explorer.follow(&stops);
    stops.reverse();
    explorer.follow(&stops);
    explorer.follow(&["quay/overlook", "lower-plaza"]);
}

#[test]
fn the_great_bridge_is_a_real_shortcut() {
    let district = District::reference();
    let bridge = SurfaceId::from_name("great-bridge");
    let [west, east] =
        [Landmark::WestDock, Landmark::EastDock].map(|l| district.landmark(l).surface);
    let with = shortest_route(&district.map, west, east, |_| true).unwrap();
    let without =
        shortest_route(&district.map, west, east, |p| p.a != bridge && p.b != bridge).unwrap();
    assert!(with.surfaces.contains(&bridge));
    assert!(with.length < 0.75 * without.length, "{} vs {}", with.length, without.length);
}

#[test]
fn every_opening_is_wide_enough() {
    let district = District::reference();
    let narrow: Vec<_> = district.map.portals().iter().filter(|p| p.width() < 2.2).collect();
    assert!(narrow.is_empty(), "{narrow:?}");
}

/// Pushes the body against every edge in every direction, with steps far longer than a
/// frame. It must stay on a floor and out of every solid.
#[test]
fn no_push_escapes_the_walkways_or_enters_a_solid() {
    let district = District::reference();
    let District { map, structure, .. } = &district;
    for surface in map.surfaces() {
        for direction in 0..16 {
            let heading = Vec2::from_angle(direction as f32 * std::f32::consts::TAU / 16.0);
            let mut explorer = Explorer::on(&district, &surface.name);
            for _ in 0..12 {
                explorer.push(heading * 1.7);
                let footing = explorer.footing;
                let floor = map.surface(footing.surface).unwrap();
                let plan = footing.position.xz();
                assert!(floor.boundary.contains(plan, 0.02), "left {}", floor.name);
                assert!((floor.height_at(plan) - footing.position.y).abs() < 1e-3);
                let low = footing.position.y + BODY.step + 0.02;
                let high = footing.position.y + BODY.height;
                assert!(
                    !structure.solids().blocks_body(plan, BODY.radius - 0.02, low, high),
                    "inside a solid at {} on {}",
                    footing.position,
                    floor.name,
                );
            }
        }
    }
}
