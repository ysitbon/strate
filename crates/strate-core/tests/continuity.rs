//! S6: a world that nobody meant to change comes back the same, down to what a door closes.

use glam::Vec2;
use strate_core::contract::{Drift, drifts};
use strate_core::geometry::ConvexPolygon;
use strate_core::id::{PassageId, PortalId, SurfaceId};
use strate_core::surface::{Access, Portal, Surface, WalkMap, WalkPlan};

const TOLERANCE: f32 = 0.01;

/// Four rooms around a crossing. Every pair of neighbors is linked.
const ROOMS: [(&str, [f32; 2], [f32; 2]); 4] = [
    ("west", [0.0, 4.0], [0.0, 4.0]),
    ("east", [4.0, 8.0], [0.0, 4.0]),
    ("north", [0.0, 4.0], [-4.0, 0.0]),
    ("corner", [4.0, 8.0], [-4.0, 0.0]),
];
const LINKS: [(&str, &str); 4] =
    [("west", "east"), ("west", "north"), ("north", "corner"), ("east", "corner")];

fn floor(name: &str, x: [f32; 2], z: [f32; 2]) -> Surface {
    let outline = ConvexPolygon::rect(Vec2::new(x[0], z[0]), Vec2::new(x[1], z[1]));
    Surface::flat(name, outline, 0.0)
}

type Door<'a> = (&'a str, &'a [(&'a str, &'a str)], &'a [&'a str]);

fn plan(doors: &[Door]) -> WalkPlan {
    let mut plan = WalkPlan::default();
    for (name, x, z) in ROOMS {
        plan.add(floor(name, x, z));
    }
    LINKS.iter().for_each(|(a, b)| plan.link(a, b));
    doors.iter().for_each(|(name, links, interior)| plan.passage(name, links, interior));
    plan
}

fn map(doors: &[Door]) -> WalkMap {
    plan(doors).build().unwrap()
}

fn close(map: &mut WalkMap, door: &str) {
    map.set_access(PassageId::from_name(door), Access::Closed, &[], 0.35).unwrap();
}

fn between(map: &WalkMap, a: &str, b: &str) -> PortalId {
    let [a, b] = [a, b].map(SurfaceId::from_name);
    let joins = |p: &&Portal| [[p.a, p.b], [p.b, p.a]].contains(&[a, b]);
    map.portals().iter().find(joins).unwrap().id
}

const DOOR: Door = ("door", &[("west", "east"), ("north", "corner")], &[]);

#[test]
fn the_order_of_construction_is_no_drift() {
    let mut before = map(&[DOOR]);
    close(&mut before, "door");
    let mut plan = WalkPlan::default();
    for (name, x, z) in ROOMS.into_iter().rev() {
        plan.add(floor(name, x, z));
    }
    LINKS.iter().rev().for_each(|(a, b)| plan.link(b, a));
    plan.passage("door", &[("corner", "north"), ("east", "west")], &[]);
    let mut after = plan.build().unwrap();
    after.adopt_access(&before);
    assert_eq!(drifts(&before, &after, TOLERANCE), []);
}

/// It keeps its name and stays closed, but it closes another route.
#[test]
fn a_closed_door_that_moves_to_another_route_is_reported() {
    let mut before = map(&[("door", &[("west", "east")], &[])]);
    close(&mut before, "door");
    let mut after = map(&[("door", &[("west", "north")], &[])]);
    after.adopt_access(&before);
    let (east, north) = (between(&before, "west", "east"), between(&before, "west", "north"));
    let found = drifts(&before, &after, TOLERANCE);
    let door = PassageId::from_name("door");
    assert_eq!(found.len(), 3, "{found:?}");
    for expected in [
        Drift::Rewired { passage: door, lost: vec![east], gained: vec![north] },
        Drift::Switched(east, Access::Open),
        Drift::Switched(north, Access::Closed),
    ] {
        assert!(found.contains(&expected), "{expected:?} is missing from {found:?}");
    }
    let said: Vec<_> = found.iter().map(|d| d.describe(&before, &after)).collect();
    assert!(said.iter().any(|s| s.contains("passage door lost")), "{said:?}");
    assert!(said.iter().any(|s| s.contains("is now Closed")), "{said:?}");
}

#[test]
fn an_open_door_is_compared_too() {
    let before = map(&[DOOR]);
    let after = map(&[("door", &[("west", "east")], &[])]);
    let lost = vec![between(&before, "north", "corner")];
    let passage = PassageId::from_name("door");
    assert_eq!(
        drifts(&before, &after, TOLERANCE),
        [Drift::Rewired { passage, lost: lost.clone(), gained: vec![] }]
    );
    let back = drifts(&after, &before, TOLERANCE);
    assert_eq!(back, [Drift::Rewired { passage, lost: vec![], gained: lost }]);
}

#[test]
fn the_floor_inside_a_passage_belongs_to_it() {
    let doors = |floor: &'static str| map(&[("door", &[("west", "east")], &[floor])]);
    let (lost, gained) = (SurfaceId::from_name("west"), SurfaceId::from_name("east"));
    let passage = PassageId::from_name("door");
    let expected = Drift::Enclosed { passage, lost: vec![lost], gained: vec![gained] };
    assert_eq!(drifts(&doors("west"), &doors("east"), TOLERANCE), [expected]);
}

/// Both passages count as closed before and after, yet one threshold has opened.
#[test]
fn a_threshold_shared_by_two_passages_is_compared_on_its_own() {
    let doors: [Door; 2] = [("wide", DOOR.1, &[]), ("narrow", &[("west", "east")], &[])];
    let mut before = map(&doors);
    close(&mut before, "wide");
    let mut after = map(&doors);
    close(&mut after, "narrow");
    let reopened = between(&before, "north", "corner");
    assert_eq!(drifts(&before, &after, TOLERANCE), [Drift::Switched(reopened, Access::Open)]);
}

#[test]
fn a_door_that_opens_is_reported_once() {
    let mut before = map(&[DOOR]);
    close(&mut before, "door");
    let door = PassageId::from_name("door");
    let open = [Drift::Access(door, Some(Access::Open))];
    assert_eq!(drifts(&before, &map(&[DOOR]), TOLERANCE), open);
    let found = drifts(&before, &map(&[]), TOLERANCE);
    assert_eq!(found, [Drift::Access(door, None)], "a lost door explains its thresholds");
}

#[test]
fn a_removed_connection_is_reported() {
    let before = map(&[]);
    let mut plan = WalkPlan::default();
    for (name, x, z) in ROOMS {
        plan.add(floor(name, x, z));
    }
    LINKS[1..].iter().for_each(|(a, b)| plan.link(a, b));
    let lost = Drift::LostThreshold(between(&before, "west", "east"));
    assert_eq!(drifts(&before, &plan.build().unwrap(), TOLERANCE), [lost]);
}

#[test]
fn a_threshold_may_move_by_the_tolerance() {
    let narrowed = |by: f32| {
        let mut plan = WalkPlan::default();
        plan.add(floor("west", [0.0, 4.0], [0.0, 4.0]));
        plan.add(floor("east", [4.0, 8.0], [by, 4.0]));
        plan.link("west", "east");
        plan.build().unwrap()
    };
    let before = narrowed(0.0);
    assert_eq!(drifts(&before, &narrowed(0.008), TOLERANCE), []);
    let found = drifts(&before, &narrowed(0.03), TOLERANCE);
    assert!(matches!(found[..], [Drift::MovedThreshold(_, by)] if (by - 0.03).abs() < 1e-3));
}

#[test]
fn an_addition_is_no_drift() {
    let mut before = map(&[DOOR]);
    close(&mut before, "door");
    let mut plan = plan(&[DOOR]);
    plan.add(floor("yard", [8.0, 12.0], [0.0, 4.0]));
    plan.link("east", "yard");
    plan.passage("gate", &[("east", "yard")], &[]);
    let mut after = plan.build().unwrap();
    after.adopt_access(&before);
    assert_eq!(drifts(&before, &after, TOLERANCE), []);
}
