//! A lower lane passes under a deck. The only connection is a yard and a stair flight.

use glam::{Vec2, Vec3, Vec3Swizzles};
use strate_core::geometry::{Bounds, ConvexPolygon, OrientedBox, closest_on_segment};
use strate_core::id::{PartId, PassageId};
use strate_core::routes::{reachable, reduce, shortest_route};
use strate_core::solids::SolidIndex;
use strate_core::surface::{Access, Footing, Surface, WalkMap, WalkPlan};
use strate_core::walk::{Body, walk};

const BODY: Body = Body { radius: 0.35, height: 1.8, step: 0.35 };

fn flat(name: &str, min: (f32, f32), max: (f32, f32), level: f32) -> Surface {
    Surface::flat(name, ConvexPolygon::rect(min.into(), max.into()), level)
}

fn layered() -> WalkMap {
    let mut plan = WalkPlan::default();
    plan.add(flat("lane", (-1.5, -20.0), (1.5, 20.0), -2.0));
    plan.add(flat("deck", (-20.0, -2.0), (19.6, 2.0), 6.0));
    // A doorway as deep as its wall. The rest of both edges stays closed.
    plan.add(flat("door", (19.6, -0.7), (20.0, 0.7), 6.0));
    plan.add(flat("yard", (-1.5, 20.0), (26.0, 23.0), -2.0));
    plan.add(Surface::ramp("stairs", Vec3::new(24.5, -2.0, 20.0), Vec3::new(24.5, 6.0, 2.0), 3.0));
    plan.add(flat("landing", (20.0, -2.0), (26.0, 2.0), 6.0));
    plan.link("lane", "yard");
    plan.link("yard", "stairs");
    plan.link("stairs", "landing");
    plan.link("landing", "door");
    plan.link("door", "deck");
    plan.passage("flight", &[("yard", "stairs"), ("stairs", "landing")], &["stairs"]);
    plan.build().expect("valid fixture")
}

fn stand(map: &WalkMap, name: &str, x: f32, z: f32) -> Footing {
    let surface = map.surface_named(name).unwrap();
    Footing { surface: surface.id, position: surface.at(Vec2::new(x, z)) }
}

fn name(map: &WalkMap, footing: Footing) -> &str {
    &map.surface(footing.surface).unwrap().name
}

/// Steers toward a plan target the way a player would, at walking speed and 60 Hz.
fn steer(map: &WalkMap, solids: &SolidIndex, mut at: Footing, target: Vec2) -> Footing {
    for _ in 0..4000 {
        let offset = target - at.position.xz();
        if offset.length() < 0.05 {
            break;
        }
        let step = offset.clamp_length_max(4.3 / 60.0);
        at = walk(map, solids, &BODY, at, step).footing;
    }
    at
}

#[test]
fn stacked_floors_keep_their_elevation_until_the_stairs() {
    let map = layered();
    let solids = SolidIndex::default();
    let below = steer(&map, &solids, stand(&map, "lane", 0.0, -10.0), Vec2::ZERO);
    assert_eq!((name(&map, below), below.position.y), ("lane", -2.0));
    // Circle under the deck, then back out: never promoted to the upper floor.
    let back = steer(&map, &solids, below, Vec2::new(0.9, -8.0));
    assert_eq!(name(&map, back), "lane");

    let mut at = below;
    for target in [(0.0, 21.5), (24.5, 21.5), (24.5, 0.0), (0.0, 0.0)] {
        at = steer(&map, &solids, at, target.into());
    }
    assert_eq!((name(&map, at), at.position.y), ("deck", 6.0));
    assert!(at.position.xz().distance(below.position.xz()) < 0.1);

    for target in [(24.5, 0.0), (24.5, 21.5), (0.0, 21.5), (0.0, 0.0)] {
        at = steer(&map, &solids, at, target.into());
    }
    assert_eq!((name(&map, at), at.position.y), ("lane", -2.0));
}

#[test]
fn elevation_is_continuous_along_the_flight() {
    let map = layered();
    let solids = SolidIndex::default();
    let mut at = stand(&map, "yard", 24.5, 21.5);
    while at.position.z > 0.0 {
        let next = walk(&map, &solids, &BODY, at, Vec2::new(0.0, -0.07)).footing;
        assert!(next != at, "stuck at {}", at.position);
        assert!((next.position.y - at.position.y).abs() < 0.05);
        at = next;
    }
    assert_eq!(name(&map, at), "landing");
}

#[test]
fn one_huge_step_cannot_tunnel_through_a_jamb_or_leave_the_floor() {
    let map = layered();
    let solids = SolidIndex::default();
    // The doorway onto the deck spans z = -0.7..0.7, so this line hits the jamb.
    let jamb = walk(&map, &solids, &BODY, stand(&map, "landing", 24.0, 1.4), Vec2::new(-40.0, 0.0));
    assert_eq!(name(&map, jamb.footing), "landing");
    assert!(jamb.footing.position.x >= 20.35 - 0.01);
    // The clear line crosses in one call and stops at the far end of the deck.
    let clear =
        walk(&map, &solids, &BODY, stand(&map, "landing", 24.0, 0.0), Vec2::new(-90.0, 0.0));
    assert_eq!(name(&map, clear.footing), "deck");
    assert!((clear.footing.position.x + 19.65).abs() < 0.01);
    // Degenerate input leaves the body where it is.
    let still = stand(&map, "lane", 0.0, 0.0);
    for bad in [Vec2::ZERO, Vec2::splat(f32::NAN), Vec2::splat(f32::INFINITY)] {
        assert_eq!(walk(&map, &solids, &BODY, still, bad).footing, still);
    }
}

#[test]
fn diagonal_motion_slides_along_an_edge() {
    let map = layered();
    let at = walk(
        &map,
        &SolidIndex::default(),
        &BODY,
        stand(&map, "lane", 0.0, -10.0),
        Vec2::new(5.0, 5.0),
    )
    .footing;
    assert!((at.position.x - 1.15).abs() < 0.01, "{}", at.position);
    assert!(at.position.z > -5.5, "{}", at.position);
}

#[test]
fn a_solid_blocks_only_the_floor_it_stands_on() {
    let map = layered();
    let mut solids = SolidIndex::default();
    let pier = Bounds::new(Vec3::new(-3.0, -2.0, -1.0), Vec3::new(3.0, 1.0, 1.0));
    solids.insert(PartId::from_name("pier"), OrientedBox::from_bounds(pier));
    let low = steer(&map, &solids, stand(&map, "lane", 0.0, -10.0), Vec2::new(0.0, 10.0));
    assert!((low.position.z + 1.35).abs() < 0.01, "{}", low.position);
    let high = steer(&map, &solids, stand(&map, "deck", -10.0, 0.0), Vec2::new(10.0, 0.0));
    assert!((high.position.x - 10.0).abs() < 0.1, "{}", high.position);
}

#[test]
fn random_walks_stay_clear_of_every_barrier() {
    let map = layered();
    let solids = SolidIndex::default();
    let mut state = 7_u32;
    let mut random = || {
        state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (state >> 8) as f32 / 16_777_216.0
    };
    let mut visited = std::collections::BTreeSet::new();
    for start in ["lane", "deck", "yard", "stairs", "landing"] {
        let center = map.surface_named(start).unwrap().center();
        let mut at = stand(&map, start, center.x, center.z);
        let mut heading = Vec2::X;
        for step in 0..6000 {
            if step % 40 == 0 {
                heading = Vec2::from_angle(random() * std::f32::consts::TAU) * (0.02 + random());
            }
            at = walk(&map, &solids, &BODY, at, heading).footing;
            let surface = map.surface(at.surface).unwrap();
            let p = at.position.xz();
            assert!(surface.boundary.contains(p, 0.021), "off {} at {p}", surface.name);
            assert_eq!(surface.height_at(p), at.position.y);
            for barrier in map.barriers(at.surface) {
                let [a, b] = barrier.ends.map(|e| e.xz());
                let distance = closest_on_segment(p, a, b).0.distance(p);
                assert!(
                    distance > BODY.radius - 0.01,
                    "{distance} from an edge of {}",
                    surface.name
                );
            }
            visited.insert(surface.name.clone());
        }
    }
    assert_eq!(visited.len(), map.surfaces().len());
}

#[test]
fn closing_the_flight_cuts_route_and_motion_at_the_same_revision() {
    let mut map = layered();
    let solids = SolidIndex::default();
    let flight = PassageId::from_name("flight");
    let start = stand(&map, "yard", 24.5, 22.0);
    let deck = map.surface_named("deck").unwrap().id;

    let climbing = stand(&map, "stairs", 24.5, 10.0);
    let before = walk(&map, &solids, &BODY, start, Vec2::new(0.0, -5.0));
    assert!(map.set_access(flight, Access::Closed, &[climbing], BODY.radius).is_err());
    assert_eq!(walk(&map, &solids, &BODY, start, Vec2::new(0.0, -5.0)), before);

    assert_eq!(map.set_access(flight, Access::Closed, &[start], BODY.radius), Ok(true));
    let stopped = walk(&map, &solids, &BODY, start, Vec2::new(0.0, -5.0)).footing;
    assert_eq!(name(&map, stopped), "yard");
    assert!(shortest_route(&map, start.surface, deck, |_| true).is_none());

    assert_eq!(map.set_access(flight, Access::Open, &[stopped], BODY.radius), Ok(true));
    let climbed = walk(&map, &solids, &BODY, stopped, Vec2::new(0.0, -5.0)).footing;
    assert_eq!(name(&map, climbed), "stairs");
}

#[test]
fn graph_queries_report_branches_and_filters() {
    let map = layered();
    let id = |n: &str| map.surface_named(n).unwrap().id;
    let route = shortest_route(&map, id("lane"), id("deck"), |_| true).unwrap();
    assert_eq!(route.surfaces, ["lane", "yard", "stairs", "landing", "door", "deck"].map(id));
    let without = reachable(&map, id("lane"), |p| p.a != id("stairs") && p.b != id("stairs"));
    assert_eq!(without.len(), 2);

    let all = map.surfaces().iter().map(|s| s.id).collect();
    let chains = reduce(&map, &all, &[id("lane"), id("deck")].into()).unwrap();
    assert_eq!(chains.len(), 1);
    assert_eq!(chains[0].interior.len(), 4);
}

/// Two flights that leave a landing side by side share one of its edges. Walking straight from
/// one to the other would run into the wall between them.
#[test]
fn a_turn_on_a_landing_goes_through_its_middle() {
    let mut plan = WalkPlan::default();
    plan.add(flat("landing", (0.0, 0.0), (5.0, 2.2), 1.7));
    for (name, x, foot) in [("up", 1.2, 0.0), ("on", 3.8, 3.4)] {
        let (a, b) = (Vec3::new(x, foot, 4.9), Vec3::new(x, 1.7, 2.2));
        plan.add(Surface::ramp(name, a, b, 2.3));
        plan.link("landing", name);
    }
    let map = plan.build().unwrap();
    let id = |n: &str| map.surface_named(n).unwrap().id;
    let route = shortest_route(&map, id("up"), id("on"), |_| true).unwrap();
    assert_eq!(route.waypoints.len(), 5);
    assert_eq!(route.waypoints[2], map.surface(id("landing")).unwrap().center());
}
