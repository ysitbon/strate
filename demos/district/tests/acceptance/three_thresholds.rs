//! The connectivity contract of the Three Thresholds block, from section 5.1 of the plan.
//!
//! The block is isolated: no route may use the West Dock, the nave, or the outer loop.

use std::collections::BTreeSet;

use crate::explorer::Explorer;
use district_demo::{BODY, District, Landmark, UPPER_ASCENT};
use strate_core::id::{PassageId, SurfaceId};
use strate_core::routes::{reachable, reduce, shortest_route};
use strate_core::surface::{Access, AccessRejection, Portal};

const A: &str = "lower-plaza";
const D: &str = "east-dock";
const V0: &str = "lane/forecourt";
const R0: &str = "street/foot";
const R3: &str = "street/terrace";
const H3: &str = "house/crossing";
const NODES: [&str; 6] = [A, D, V0, R0, R3, H3];

/// Each edge of the reduced graph, with the gate that closes it.
const EDGES: [(&str, &str, &str); 9] = [
    ("gate/lane-entrance", A, V0),
    ("gate/lane", V0, D),
    ("gate/street-entrance", A, R0),
    ("gate/lower-ascent", R0, R3),
    (UPPER_ASCENT, R3, D),
    ("gate/house-entrance", A, H3),
    ("gate/courtyard", H3, D),
    ("gate/porch", V0, R0),
    ("gate/gallery", R3, H3),
];
const CROSS_CONNECTIONS: [&str; 2] = ["gate/porch", "gate/gallery"];

fn id(name: &str) -> SurfaceId {
    SurfaceId::from_name(name)
}

fn nodes() -> BTreeSet<SurfaceId> {
    NODES.map(id).into()
}

/// Surfaces of the block once B, C, and the outer loop are removed.
fn block(district: &District) -> BTreeSet<SurfaceId> {
    let outside = ["west-dock", "great-bridge", "upper-nave", "nave-ramp/", "quay/", "foundry"];
    let surfaces = district.map.surfaces().iter();
    surfaces.filter(|s| !outside.iter().any(|o| s.name.starts_with(o))).map(|s| s.id).collect()
}

fn inside(block: &BTreeSet<SurfaceId>) -> impl Fn(&Portal) -> bool + '_ {
    |portal| block.contains(&portal.a) && block.contains(&portal.b)
}

fn set(district: &mut District, gate: &str, access: Access) {
    let changed = district.map.set_access(PassageId::from_name(gate), access, &[], BODY.radius);
    assert_eq!(changed, Ok(true), "{gate}");
}

#[test]
fn the_reduced_graph_has_nine_edges_and_four_cycles() {
    let district = District::reference();
    let chains = reduce(&district.map, &block(&district), &nodes()).unwrap_or_else(|junction| {
        panic!("undeclared junction {}", district.map.surface(junction).unwrap().name)
    });
    let found: BTreeSet<_> = chains.iter().map(|c| c.ends).collect();
    let expected = EDGES.map(|(_, a, b)| [id(a).min(id(b)), id(a).max(id(b))]);
    assert_eq!(found, expected.into());
    assert_eq!(chains.len(), 9);
    assert_eq!(chains.len() - NODES.len() + 1, 4);
}

#[test]
fn three_routes_work_alone_and_share_nothing() {
    let families: [&[&str]; 3] = [
        &["gate/street-entrance", "gate/lower-ascent", UPPER_ASCENT],
        &["gate/house-entrance", "gate/courtyard"],
        &["gate/lane-entrance", "gate/lane"],
    ];
    let mut used = BTreeSet::new();
    for kept in families {
        let mut district = District::reference();
        let others = families.iter().filter(|f| **f != kept).flat_map(|f| f.iter());
        for gate in others.chain(&CROSS_CONNECTIONS) {
            set(&mut district, gate, Access::Closed);
        }
        let block = block(&district);
        let mut explorer = Explorer::on(&district, A);
        explorer.travel(id(D), inside(&block));
        for surface in &explorer.visited[1..explorer.visited.len() - 1] {
            let name = &district.map.surface(*surface).unwrap().name;
            assert!(used.insert(*surface), "{name} belongs to two routes");
        }
        explorer.travel(id(A), inside(&block));
    }
}

#[test]
fn any_single_closure_leaves_a_walkable_fallback() {
    let mut district = District::reference();
    let block = block(&district);
    for (gate, a, b) in EDGES {
        let barriers = |d: &District| [a, b].map(|s| d.map.barriers(id(s)).to_vec());
        let before = barriers(&district);
        set(&mut district, gate, Access::Closed);
        let reached = reachable(&district.map, id(A), inside(&block));
        assert!(nodes().is_subset(&reached), "{gate} isolates a junction");

        // The closed edge itself has to be replaced by another way around.
        let mut explorer = Explorer::on(&district, a);
        explorer.travel(id(b), inside(&block));
        let walked: Vec<_> = explorer
            .visited
            .iter()
            .filter_map(|s| NODES.into_iter().find(|n| id(n) == *s))
            .collect();
        println!("{gate} closed: {}", walked.join(" -> "));

        set(&mut district, gate, Access::Open);
        assert_eq!(barriers(&district), before, "{gate} does not reopen fully");
    }
}

#[test]
fn closing_both_cross_connections_keeps_the_three_routes() {
    let mut district = District::reference();
    for gate in CROSS_CONNECTIONS {
        set(&mut district, gate, Access::Closed);
    }
    let chains = reduce(&district.map, &block(&district), &nodes()).unwrap();
    assert_eq!(chains.len(), 7);
    for first in ["street/apron", "house/recess", "lane/delivery"] {
        let block = block(&district);
        let mut explorer = Explorer::on(&district, A);
        explorer.follow(&[first]);
        explorer.travel(id(D), |p| inside(&block)(p) && p.a != id(A) && p.b != id(A));
    }
}

#[test]
fn a_closed_street_is_avoided_through_the_house_without_going_down() {
    let mut district = District::reference();
    let occupant = district.spawn();
    let gate = PassageId::from_name(UPPER_ASCENT);
    let closed = district.map.set_access(gate, Access::Closed, &[occupant], BODY.radius);
    assert_eq!(closed, Ok(true));

    let block = block(&district);
    let route = shortest_route(&district.map, id(R3), id(D), inside(&block)).unwrap();
    assert!(route.surfaces.contains(&id(H3)));
    assert!(route.waypoints.windows(2).all(|w| w[1].y >= w[0].y - 1e-3));
    let mut explorer = Explorer::on(&district, R3);
    explorer.travel(id(D), inside(&block));

    // The gate stops a body that keeps pushing against it.
    let mut stubborn = Explorer::on(&district, R3);
    for _ in 0..120 {
        stubborn.push(glam::Vec2::new(0.0, -0.3));
    }
    assert_eq!(stubborn.surface(), R3);
}

#[test]
fn a_passage_never_closes_on_someone() {
    let mut district = District::reference();
    let gate = PassageId::from_name(UPPER_ASCENT);
    let climbing = Explorer::on(&district, "street/upper-flight").footing;
    let revision = district.map.revision();
    let rejected = district.map.set_access(gate, Access::Closed, &[climbing], BODY.radius);
    assert_eq!(rejected, Err(AccessRejection::Occupied));
    assert_eq!(district.map.revision(), revision);
    assert_eq!(district.map.passage_access(gate), Some(Access::Open));
}

#[test]
fn one_walk_visits_all_three_settings_and_returns_by_the_lane() {
    let district = District::reference();
    let mut explorer = Explorer::at(&district, Landmark::LowerPlaza);
    let outward = [V0, "porch", R0, R3, "gallery", H3, "house/rear-arcade", D];
    explorer.follow(&outward);
    explorer.follow(&["lane/loading", "lane/sump", "lane/underpass", V0, A]);
    explorer.follow(&[D]);
    let mut back = outward;
    back.reverse();
    explorer.follow(&back);
}
