//! Acceptance tests for the streets on relief. No renderer is involved.

use std::collections::BTreeSet;

use crate::checks;
use crate::explorer::Explorer;
use district_demo::{BODY, CLEARANCE, District, Layout, STAIRS};
use glam::{Vec2, Vec3Swizzles};
use strate_core::contract::{Drift, StairFault, StairRule, drifts, flights, stair_faults};
use strate_core::geometry::{Bounds, ConvexPolygon, OrientedBox};
use strate_core::id::{PartId, PassageId, SurfaceId};
use strate_core::routes::{reachable, shortest_route};
use strate_core::structure::{Era, Part, Role, Structure};
use strate_core::surface::{Access, Footing};

fn district() -> District {
    District::of(Layout::Relief)
}

#[test]
fn contracts_hold() {
    let district = district();
    let mut all = Vec::new();
    for (name, found) in [
        ("floating", checks::floating(&district)),
        ("obstructions", checks::obstructions(&district)),
        ("promises", checks::broken_promises(&district)),
        ("overhangs", checks::overhanging(&district)),
        ("narrow", checks::narrow_ways(&district)),
        ("low", checks::low_ceilings(&district)),
        ("bare", checks::bare_edges(&district)),
    ] {
        println!("{name}: {found:#?}");
        all.extend(found);
    }
    assert!(all.is_empty());
}

#[test]
fn stairs_hold() {
    let district = district();
    let rule = StairRule { landing: 2.0, ..STAIRS };
    let found = flights(&district.structure, &district.map, &rule);
    let faults = stair_faults(&found, &rule);
    assert!(faults.is_empty(), "{faults:#?}");
}

/// The walk of the plan, one floor for each place and for each way between two places.
const LOOP: [&str; 12] = [
    "street/bend",
    "lane/gully",
    "passage/mouth",
    "passage/niche",
    "court/lower",
    "court/upper",
    "mill/turn",
    "roof/north",
    "roof/south",
    "service/landing",
    "street/rest",
    "street/bend",
];

#[test]
fn the_loop_can_be_walked_both_ways() {
    let district = district();
    let mut explorer = Explorer::on(&district, LOOP[0]);
    explorer.follow(&LOOP[1..]);
    let mut back = LOOP;
    back.reverse();
    explorer.follow(&back[1..]);
}

#[test]
fn every_link_can_be_walked_both_ways() {
    checks::walk_every_link(&district());
}

#[test]
fn no_push_escapes_the_walkways_or_enters_a_solid() {
    checks::push_everywhere(&district());
}

/// The elevations that the walk was designed around.
#[test]
fn the_loop_goes_down_before_it_climbs_and_never_rests_on_one_level() {
    let district = district();
    let heights = LOOP.map(|name| district.map.surface_named(name).unwrap().center().y);
    let lowest = heights.iter().copied().fold(f32::MAX, f32::min);
    let highest = heights.iter().copied().fold(f32::MIN, f32::max);
    assert!(highest - lowest > 10.0, "{lowest} to {highest}");
    let bottom = heights.iter().position(|y| *y == lowest).unwrap();
    let top = heights.iter().position(|y| *y == highest).unwrap();
    assert!(heights[..=bottom].is_sorted_by(|a, b| a >= b));
    assert!(heights[bottom..=top].is_sorted());
    assert!(heights[top..heights.len() - 1].is_sorted_by(|a, b| a >= b));
}

/// The crossing passes over the lane. Nothing joins them but the whole way around.
#[test]
fn the_crossing_and_the_lane_share_a_place_and_no_threshold() {
    let district = district();
    let map = &district.map;
    let over = map.surface_named("roof/crossing").unwrap();
    let crossed = |surface: &&strate_core::surface::Surface| {
        surface.boundary.intersection(&over.boundary).is_some_and(|both| both.area() > 0.5)
    };
    let lanes: Vec<_> = map.surfaces().iter().filter(|s| s.id != over.id).filter(crossed).collect();
    assert!(lanes.iter().any(|s| s.name == "lane/head"), "{lanes:?}");
    for lane in lanes {
        assert!(map.exits(over.id).all(|portal| portal.other(over.id) != lane.id));
        let gap = over.elevation_range().0 - lane.elevation_range().1;
        assert!(gap > 7.0, "{}: {gap}", lane.name);
        let way = shortest_route(map, lane.id, over.id, |_| true).unwrap();
        assert!(way.length > 30.0, "{} is {} m away", lane.name, way.length);
    }
}

/// Floors at both ends of the shortcut.
const ENDS: [&str; 2] = ["passage/mouth", "service/landing"];

/// The shortcut on foot: open, closed from where the body stands, and open again.
#[test]
fn the_shortcut_can_be_closed_and_the_loop_stays_whole() {
    let mut district = district();
    let gate = PassageId::from_name(district.closable().0);
    let [below, above] = ENDS.map(SurfaceId::from_name);
    let [step, head] = ["conduit/third", "conduit/head"].map(SurfaceId::from_name);
    let length = |d: &District| shortest_route(&d.map, below, above, |_| true).unwrap().length;

    let open = length(&district);
    let mut explorer = Explorer::on(&district, ENDS[0]);
    explorer.travel(above, |_| true);
    assert!(explorer.crossed(step, head), "the conduit is the short way");
    explorer.travel(below, |_| true);
    let footing = explorer.footing;

    let close = district.map.set_access(gate, Access::Closed, &[footing], BODY.radius);
    assert_eq!(close, Ok(true));
    let around = length(&district);
    assert!(around > open * 1.5, "{open} m through the conduit, {around} m around");
    assert_eq!(reachable(&district.map, below, |_| true).len(), district.map.surfaces().len());

    // Both sides of the gate hold, whatever the step and the angle.
    for (from, other) in [(step, head), (head, step)] {
        let name = district.map.surface(from).unwrap().name.clone();
        let mut explorer = Explorer::on(&district, &name);
        let toward = district.map.surface(other).unwrap().center().xz();
        for turn in -4..=4 {
            for reach in [0.07, 0.6, 1.7, 6.0] {
                let way = (toward - explorer.footing.position.xz()).normalize();
                explorer.push(Vec2::from_angle(turn as f32 * 0.2).rotate(way) * reach);
                assert!(!explorer.visited.contains(&other), "went through the closed gate");
            }
        }
    }

    // The other way, then the whole loop, both with the gate closed.
    let mut explorer = Explorer::resume(&district, footing);
    explorer.travel(above, |_| true);
    assert!(!explorer.visited.contains(&head));
    explorer.travel(SurfaceId::from_name(LOOP[0]), |_| true);
    explorer.follow(&LOOP[1..]);
    let mut back = LOOP;
    back.reverse();
    explorer.follow(&back[1..]);
    explorer.travel(below, |_| true);
    let footing = explorer.footing;

    assert_eq!(district.map.set_access(gate, Access::Open, &[footing], BODY.radius), Ok(true));
    assert!((length(&district) - open).abs() < 1e-3);
    let mut explorer = Explorer::resume(&district, footing);
    explorer.travel(above, |_| true);
    assert!(explorer.crossed(step, head), "the short way is back");
}

/// Nobody is caught in the gate.
#[test]
fn the_gate_stays_open_while_someone_stands_in_it() {
    let mut district = district();
    let gate = PassageId::from_name(district.closable().0);
    let [step, head] = ["conduit/third", "conduit/head"].map(SurfaceId::from_name);
    let portal = district.map.exits(step).find(|p| p.other(step) == head).unwrap();
    let footing = Footing { surface: head, position: portal.middle() };
    let revision = district.map.revision();
    let refused = district.map.set_access(gate, Access::Closed, &[footing], BODY.radius);
    assert!(refused.is_err());
    assert_eq!(district.map.revision(), revision);
    assert_eq!(district.map.passage_access(gate), Some(Access::Open));
}

#[test]
fn a_rebuild_keeps_every_threshold_and_the_closed_gate() {
    let (mut before, mut after) = (district(), district());
    assert!(before.structure.parts().eq(after.structure.parts()));
    assert_eq!(before.map.surfaces(), after.map.surfaces());
    assert_eq!(drifts(&before.map, &after.map, 0.0), []);
    let gate = PassageId::from_name(before.closable().0);
    before.map.set_access(gate, Access::Closed, &[], BODY.radius).unwrap();
    let forgotten = drifts(&before.map, &after.map, 0.0);
    assert_eq!(forgotten, [Drift::Access(gate, Some(Access::Open))]);
    after.map.adopt_access(&before.map);
    assert_eq!(drifts(&before.map, &after.map, 0.0), []);
}

/// Parts made for a street by what it rests on, each with the name of that street.
fn ground_parts(district: &District) -> Vec<(&str, &str, &Part)> {
    let parts: Vec<_> = district
        .structure
        .parts()
        .filter_map(|part| {
            let (kind, rest) = part.name.split_once('/')?;
            let street = if kind == "plate" { rest } else { rest.rsplit_once('/')?.0 };
            ["plate", "bed", "curb"].contains(&kind).then_some((kind, street, part))
        })
        .collect();
    let bedded: BTreeSet<&str> = parts.iter().filter(|p| p.0 == "bed").map(|p| p.1).collect();
    parts.into_iter().filter(|(_, street, _)| bedded.contains(street)).collect()
}

/// Every corner counts, those of the underside too.
#[test]
fn the_plate_and_the_ground_of_a_street_stay_under_it() {
    let district = district();
    let mut sloping = 0;
    for (kind, street, part) in ground_parts(&district) {
        let surface = district.map.surface_named(street).unwrap();
        if kind == "curb" {
            continue;
        }
        sloping += u32::from(kind == "plate" && !surface.is_flat());
        for corner in part.shape.corners() {
            let out = -surface.boundary.inside_distance(corner.xz());
            assert!(out <= 1e-3, "`{}` reaches {out} m out of its street", part.name);
        }
    }
    assert!(sloping > 20, "{sloping} sloping plates");
}

/// A joint is where a plate or a curb goes on into a floor that its own floor is linked to.
/// Anywhere else, it would stand in someone else's place.
#[test]
fn what_carries_a_street_only_reaches_into_its_joints() {
    let district = district();
    let map = &district.map;
    let parts = ground_parts(&district);
    let plates = map.surfaces().iter().filter_map(|surface| {
        let id = PartId::from_name(&format!("plate/{}", surface.name));
        Some((surface, district.structure.part(id)?, 5e-3))
    });
    // Two curbs that meet at a sharp corner cross there. Each ends just past the other.
    let curbs = parts.iter().filter(|(kind, ..)| *kind == "curb");
    let curbs = curbs.map(|(_, street, part)| (map.surface_named(street).unwrap(), *part, 1.2e-2));
    for (surface, part, tolerated) in plates.chain(curbs) {
        let mut out = part.shape.footprint().unwrap().without(&surface.boundary);
        for portal in map.exits(surface.id) {
            let floor = map.surface(portal.other(surface.id)).unwrap();
            out = out.iter().flat_map(|piece| piece.without(&floor.boundary)).collect();
        }
        let area: f32 = out.iter().map(ConvexPolygon::area).sum();
        assert!(area < tolerated, "`{}` stands over {area} m² that it does not join", part.name);
    }
    // Nothing that carries a street comes up through any floor, its own or another.
    for (_, _, part) in parts {
        let Some(plan) = part.shape.footprint() else { continue };
        for floor in map.surfaces() {
            let Some(shared) = plan.intersection(&floor.boundary) else { continue };
            for p in shared.points().iter().map(|p| p.lerp(shared.center(), 1e-3)) {
                let Some((low, high)) = part.shape.span_over(p) else { continue };
                let paving = floor.height_at(p);
                assert!(
                    high <= paving + 2e-3 || low >= paving + CLEARANCE.headroom,
                    "`{}` stands {} m over `{}`",
                    part.name,
                    high - paving,
                    floor.name,
                );
            }
        }
    }
}

/// The same district with one more solid, the way a later transformation could add it.
fn spoiled(role: Role, x: [f32; 2], y: [f32; 2], z: [f32; 2]) -> District {
    let mut district = district();
    let bounds = Bounds { min: [x[0], y[0], z[0]].into(), max: [x[1], y[1], z[1]].into() };
    let extra = Part::new("extra", "extra", Era(0), role, OrientedBox::from_bounds(bounds));
    let parts = district.structure.parts().cloned().chain([extra]);
    district.structure = Structure::new(parts).unwrap();
    district
}

fn names(found: &[String], surface: &str) -> bool {
    found.iter().any(|line| line.starts_with(surface) && line.ends_with("<- extra"))
}

#[test]
fn a_low_slab_over_the_lane_is_reported() {
    // 2.4 m over the upper end of the narrow stretch: more than a body, less than a public way.
    let district = spoiled(Role::Slab, [-16.0, -14.0], [-1.95, -1.7], [-82.6, -79.85]);
    assert!(names(&checks::obstructions(&district), "lane/narrow"));
    assert!(checks::low_ceilings(&district).contains(&"lane/narrow".to_string()));
    let mut explorer = Explorer::on(&district, "street/bend");
    explorer.follow(&["lane/gully"]);
}

#[test]
fn a_column_in_the_covered_passage_is_reported_and_stops_the_walk() {
    // It leaves 0.5 m on each side.
    let district = spoiled(Role::Column, [-39.9, -37.9], [-7.3, -3.0], [-87.0, -86.0]);
    assert!(names(&checks::obstructions(&district), "passage/south"));
    let mut explorer = Explorer::on(&district, "passage/mouth");
    for turn in -8..=8 {
        explorer.push(Vec2::new(-38.9, -95.0) - explorer.footing.position.xz());
        explorer.push(Vec2::new(turn as f32 * 0.25, -0.4));
    }
    assert!(!explorer.visited.contains(&SurfaceId::from_name("passage/niche")));
}

#[test]
fn a_floor_over_the_last_steps_of_the_service_stair_is_reported() {
    let rule = StairRule { landing: 2.0, ..STAIRS };
    // Just before the upper landing of the second flight.
    let district = spoiled(Role::Slab, [-15.4, -13.8], [3.7, 4.0], [-66.6, -64.2]);
    let found = flights(&district.structure, &district.map, &rule);
    let low = |f: &StairFault| matches!(f, StairFault::Low { .. });
    let faults = stair_faults(&found, &rule);
    assert!(faults.iter().any(low), "{faults:?}");
    assert!(checks::low_ceilings(&district).contains(&"service/second".to_string()));
}
