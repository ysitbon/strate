//! A two-storey house with an L-shaped plan, then one mistake at a time.

use glam::{Vec2, Vec3};
use strate_core::contract::{
    Doorway, Drift, Entrance, EntranceFault, Envelope, Flight, Misfit, Purpose, Reserve,
    StairFault, StairRule, Tier, Window, WindowFault, account, clear_opening, drifts,
    entrance_fault, flights, headroom, measure, misfits, overhangs, shaft_blockers, stair_faults,
    window_fault,
};
use strate_core::geometry::{Bounds, ConvexPolygon, OrientedBox};
use strate_core::id::{PartId, PassageId, SurfaceId};
use strate_core::space::{SpacePlan, Spaces};
use strate_core::structure::{Era, Part, Role, Structure};
use strate_core::surface::{Access, PlanError, Surface, WalkMap, WalkPlan};

/// Areas here stay below 200 m², so a few dozen cuts round to much less than this.
const ROUNDING: f32 = 1e-3;
const STEP: f32 = 0.35;
const HEADROOM: f32 = 2.6;
const RULE: StairRule = StairRule {
    gradient: 0.3,
    riser: 0.18,
    tread: 0.28,
    headroom: HEADROOM,
    landing: 1.2,
    step: STEP,
    edging: 0.02,
};

fn rect(x: [f32; 2], z: [f32; 2]) -> ConvexPolygon {
    ConvexPolygon::rect(Vec2::new(x[0], z[0]), Vec2::new(x[1], z[1]))
}

fn part(name: &str, role: Role, x: [f32; 2], z: [f32; 2], y: [f32; 2]) -> Part {
    let bounds = Bounds::new(Vec3::new(x[0], y[0], z[0]), Vec3::new(x[1], y[1], z[1]));
    Part::new(name, "house", Era(0), role, OrientedBox::from_bounds(bounds))
}

/// Street to the south, a door, a hall, and a flight along the east wall to a landing at 3.4 m.
///
/// The west wing only exists for z in 0..6: the corner x in 0..6, z in 6..12 is missing.
fn plan() -> WalkPlan {
    let mut plan = WalkPlan::default();
    plan.add(Surface::flat("street", rect([0.0, 14.0], [12.4, 18.0]), 0.0));
    plan.add(Surface::flat("door", rect([8.0, 10.4], [12.0, 12.4]), 0.0));
    plan.add(Surface::flat("hall", rect([6.4, 13.6], [6.0, 12.0]), 0.0));
    let (foot, head) = (Vec3::new(12.4, 0.0, 6.0), Vec3::new(12.4, 1.7, 3.3));
    plan.add(Surface::ramp("flight", foot, head, 2.4));
    plan.add(Surface::flat("landing", rect([8.8, 13.6], [0.9, 3.3]), 1.7));
    for (a, b) in [("street", "door"), ("door", "hall"), ("hall", "flight"), ("flight", "landing")]
    {
        plan.link(a, b);
    }
    plan.passage("gate", &[("street", "door")], &["door"]);
    plan
}

fn parts() -> Vec<Part> {
    vec![
        part("ground", Role::Foundation, [-2.0, 16.0], [-2.0, 20.0], [-3.0, 0.0]),
        part("wall/south/west", Role::Wall, [6.0, 8.0], [12.0, 12.4], [0.0, 3.0]),
        part("wall/south/east", Role::Wall, [10.4, 14.0], [12.0, 12.4], [0.0, 3.0]),
        part("wall/south/head", Role::Beam, [6.0, 14.0], [12.0, 12.4], [3.0, 3.4]),
        part("wall/west", Role::Wall, [0.0, 0.4], [0.0, 6.0], [0.0, 3.0]),
        // Open over the flight, so that nobody walks into the upper floor.
        part("slab/west", Role::Slab, [0.0, 8.4], [0.0, 6.0], [3.0, 3.4]),
        part("slab/hall", Role::Slab, [6.0, 14.0], [6.4, 12.0], [3.0, 3.4]),
    ]
}

fn build() -> (WalkMap, Structure) {
    (plan().build().unwrap(), Structure::new(parts()).unwrap())
}

fn with(extra: impl IntoIterator<Item = Part>) -> Structure {
    Structure::new(parts().into_iter().chain(extra)).unwrap()
}

fn envelope() -> Envelope {
    let tier = |x, z| Tier { outline: rect(x, z), base: -0.5, top: 7.0 };
    Envelope {
        name: "house".into(),
        tiers: vec![tier([0.0, 14.0], [0.0, 6.0]), tier([6.0, 14.0], [6.0, 12.4])],
    }
}

fn room(name: &str, x: [f32; 2], z: [f32; 2], base: f32, height: f32) -> Reserve {
    let owner = Some("house".into());
    let purpose = Purpose::Interior;
    Reserve { name: name.into(), owner, purpose, outline: rect(x, z), base, height, admits: vec![] }
}

fn check(reserves: &[Reserve], structure: &Structure) -> Vec<Misfit> {
    misfits(&[envelope()], reserves, structure, &build().0, HEADROOM)
}

// S1

#[test]
fn a_room_that_fits_is_measured_net_of_what_stands_in_it() {
    let (_, structure) = build();
    let west = room("west", [0.4, 6.0], [0.0, 6.0], 0.0, 3.0);
    assert_eq!(check(std::slice::from_ref(&west), &structure), []);
    let crowded = with([
        part("column", Role::Column, [2.0, 3.0], [2.0, 3.0], [0.0, 3.0]),
        part("beam", Role::Beam, [0.0, 8.4], [4.0, 4.5], [2.6, 3.0]),
    ]);
    let found = measure(&crowded, &west);
    assert!((found.gross - 33.6).abs() < 1e-3);
    assert!((found.usable - 32.6).abs() < 0.2, "the column takes a square meter: {found:?}");
    assert!((found.clear_height - 2.6).abs() < 1e-3, "down to the beam: {found:?}");
    let faults = check(&[west], &crowded);
    assert!(matches!(faults[..], [Misfit::TooLow { height, .. }] if (height - 2.6).abs() < 1e-3));
}

#[test]
fn a_room_over_a_missing_corner_does_not_fit() {
    let (_, structure) = build();
    let faults = check(&[room("corner", [1.0, 6.4], [2.0, 10.0], 0.0, 2.9)], &structure);
    let outside = |f: &Misfit| matches!(f, Misfit::OutsideEnvelope { area, .. } if *area > 15.0);
    assert!(faults.iter().any(outside), "its bounding box would have hidden this: {faults:?}");
}

#[test]
fn rooms_need_a_floor_an_owner_and_a_place_of_their_own() {
    let (_, structure) = build();
    let upper = room("upper", [0.4, 8.8], [0.4, 5.6], 3.4, 2.8);
    let faults = check(&[upper], &structure);
    assert!(matches!(faults[..], [Misfit::NoFloor { area, .. }] if area > 2.0), "{faults:?}");

    let (a, b) =
        (room("a", [0.4, 4.0], [0.0, 6.0], 0.0, 3.0), room("b", [3.0, 6.0], [0.0, 6.0], 1.0, 1.5));
    let faults = check(&[a.clone(), b], &structure);
    assert!(faults.iter().any(|f| matches!(f, Misfit::Overlap { area, .. } if *area > 5.9)));
    let above = room("above", [0.4, 4.0], [0.0, 6.0], 3.4, 2.8);
    assert_eq!(check(&[a.clone(), above], &structure), [], "one storey over the other");

    let stranger = Reserve { owner: Some("barn".into()), ..a };
    let faults = check(&[stranger], &structure);
    assert_eq!(faults, [Misfit::UnknownOwner { reserve: "a".into() }]);
}

#[test]
fn a_reserve_cannot_take_the_space_above_a_walkway() {
    let (_, structure) = build();
    let faults = check(&[room("kitchen", [6.4, 9.0], [6.4, 11.0], 0.0, 2.9)], &structure);
    assert!(matches!(&faults[..], [Misfit::OnWalkway { surface, .. }] if surface == "hall"));
}

#[test]
fn the_area_of_a_storey_adds_up() {
    let (map, structure) = build();
    let rooms = [room("west", [0.4, 6.0], [0.0, 6.0], 0.0, 3.0)];
    let storey = (0.0, 3.4);
    let found = account(&envelope(), storey, 1.2, &structure, &map, &rooms);
    assert!((found.gross - 135.2).abs() < 0.1, "{found:?}");
    assert!((found.divided() - found.gross).abs() < ROUNDING);
    assert!((found.reserved - 33.6).abs() < ROUNDING, "{found:?}");
    assert!(found.walkable > 43.2 && found.unassigned > 20.0, "{found:?}");
}

// S2

fn entrance() -> Entrance {
    let between = ["street".into(), "door".into()];
    let required = Doorway { width: 2.2, height: HEADROOM };
    Entrance { name: "front".into(), owner: "house".into(), between, required }
}

fn fault(structure: &Structure, map: &WalkMap, entrance: &Entrance) -> Option<EntranceFault> {
    entrance_fault(structure, map, entrance, SurfaceId::from_name("street"), STEP)
}

#[test]
fn a_door_needs_two_floors_and_a_free_opening() {
    let (map, structure) = build();
    assert_eq!(fault(&structure, &map, &entrance()), None);
    let portal = map.exits(SurfaceId::from_name("door")).next().unwrap();
    let found = clear_opening(&structure, portal, HEADROOM, STEP);
    assert!((found.width - 2.4).abs() < 0.06 && (found.height - 3.0).abs() < 1e-3, "{found:?}");

    let to = |floor: &str| Entrance { between: ["street".into(), floor.into()], ..entrance() };
    let missing = Some(EntranceFault::UnknownFloor("cellar".into()));
    assert_eq!(fault(&structure, &map, &to("cellar")), missing);
    assert_eq!(fault(&structure, &map, &to("hall")), Some(EntranceFault::NotConnected));
}

#[test]
fn a_door_into_a_column_or_under_a_low_beam_is_no_entrance() {
    let (map, _) = build();
    // The column stands behind the door, not in it.
    let column = with([part("column", Role::Column, [8.9, 9.5], [11.4, 12.0], [0.0, 3.0])]);
    let between = ["door".into(), "hall".into()];
    let inner = Entrance { between, ..entrance() };
    assert!(matches!(
        fault(&column, &map, &inner),
        Some(EntranceFault::Obstructed(found)) if found.width < 1.0
    ));
    let beam = with([part("beam", Role::Beam, [6.0, 14.0], [12.1, 12.3], [2.4, 3.0])]);
    assert!(matches!(fault(&beam, &map, &entrance()), Some(EntranceFault::Obstructed(_))));
}

#[test]
fn a_door_behind_a_closed_gate_is_out_of_reach() {
    let (mut map, structure) = build();
    map.set_access(PassageId::from_name("gate"), Access::Closed, &[], 0.35).unwrap();
    let inner = Entrance { between: ["door".into(), "hall".into()], ..entrance() };
    assert_eq!(fault(&structure, &map, &inner), Some(EntranceFault::Unreachable));
}

#[test]
fn landings_at_different_levels_never_join() {
    let mut plan = plan();
    plan.add(Surface::flat("gallery", rect([4.0, 8.8], [0.9, 3.3]), 1.9));
    plan.link("landing", "gallery");
    assert!(matches!(plan.build(), Err(PlanError::NoSharedEdge(..))));
}

#[test]
fn a_window_belongs_to_the_room_behind_it() {
    let (map, _) = build();
    let hall =
        SpacePlan { name: "hall".into(), floors: vec!["hall".into()], height: 3.0, outline: None };
    let spaces = Spaces::new(&map, [hall]).unwrap();
    let rooms = [room("west", [0.4, 6.0], [0.0, 6.0], 0.0, 3.0)];
    // A real hole in the west wall, glazed.
    let pierced = |extra: Vec<Part>| {
        let mut parts = parts();
        parts.retain(|p| p.name != "wall/west");
        parts.push(part("wall/west/sill", Role::Wall, [0.0, 0.4], [0.0, 6.0], [0.0, 0.9]));
        parts.push(part("pane", Role::Trim, [0.1, 0.2], [2.0, 4.0], [0.9, 2.4]));
        parts.extend(extra);
        Structure::new(parts).unwrap()
    };
    let window = Window {
        name: "west/0".into(),
        center: Vec3::new(0.2, 1.65, 3.0),
        width: 2.0,
        height: 1.5,
        outward: Vec2::NEG_X,
        depth: 0.4,
        room: "west".into(),
    };
    let look = |structure: &Structure, window: &Window| {
        window_fault(structure, &map, &spaces, &rooms, window)
    };
    let open = pierced(Vec::new());
    assert_eq!(look(&open, &window), None);
    let raised = Window { center: Vec3::new(0.2, 2.9, 3.0), ..window.clone() };
    assert_eq!(look(&open, &raised), Some(WindowFault::AcrossStorey), "it crosses the slab");
    let elsewhere = Window { room: "hall".into(), ..window.clone() };
    assert_eq!(look(&open, &elsewhere), Some(WindowFault::BesideRoom));
    let unknown = Window { room: "attic".into(), ..window.clone() };
    assert_eq!(look(&open, &unknown), Some(WindowFault::UnknownRoom));
    let pier = part("pier", Role::Column, [0.0, 0.4], [2.8, 3.2], [0.0, 3.0]);
    let blocked = Some(WindowFault::Blocked(pier.id));
    assert_eq!(look(&pierced(vec![pier]), &window), blocked);
}

// S3

fn stair(structure: &Structure, map: &WalkMap) -> (Vec<Flight>, Vec<StairFault>) {
    let found = flights(structure, map, &RULE);
    let faults = stair_faults(&found, &RULE);
    (found, faults)
}

#[test]
fn a_reference_flight_is_measured_and_accepted() {
    let (map, structure) = build();
    let (found, faults) = stair(&structure, &map);
    assert_eq!(faults, []);
    let [flight] = &found[..] else { panic!("one stair: {found:?}") };
    assert_eq!(flight.risers, 10);
    assert!((flight.rise - 1.7).abs() < 1e-4 && (flight.run - 2.7).abs() < 1e-4);
    assert!((flight.tread - 0.3).abs() < 1e-4, "nine treads for ten risers");
    assert!((flight.landings[1].unwrap() - 2.4).abs() < 0.06, "{flight:?}");
}

#[test]
fn the_next_slab_must_be_cut_over_the_last_steps() {
    let (map, _) = build();
    let uncut = with([part("slab/east", Role::Slab, [8.4, 14.0], [0.0, 6.0], [3.0, 3.4])]);
    let (_, faults) = stair(&uncut, &map);
    let low = |f: &StairFault| matches!(f, StairFault::Low { headroom, .. } if *headroom < 1.5);
    assert!(faults.iter().any(low), "it fits in plan only: {faults:?}");
    let landing = map.surface_named("landing").unwrap();
    assert!(headroom(&uncut, &map, landing, STEP, 0.02) < 1.31);
}

#[test]
fn a_stair_needs_enough_run_and_two_real_landings() {
    let steeper = |run: f32, depth: f32| {
        let mut plan = WalkPlan::default();
        plan.add(Surface::flat("low", rect([0.0, 3.0], [0.0, 3.0]), 0.0));
        let (foot, head) = (Vec3::new(3.0, 0.0, 1.5), Vec3::new(3.0 + run, 1.7, 1.5));
        plan.add(Surface::ramp("flight", foot, head, 2.4));
        plan.add(Surface::flat("top", rect([3.0 + run, 3.0 + run + depth], [0.0, 3.0]), 1.7));
        plan.link("low", "flight");
        if depth > 0.5 {
            plan.link("flight", "top");
        }
        stair(&Structure::default(), &plan.build().unwrap()).1
    };
    assert_eq!(steeper(2.7, 1.5), []);
    assert!(matches!(steeper(1.8, 1.5)[..], [StairFault::Steep { .. }]));
    assert!(matches!(steeper(2.7, 0.9)[..], [StairFault::Landing { .. }]), "no room to turn");
    assert!(matches!(steeper(2.7, 0.4)[..], [StairFault::Landing { .. }]), "leads nowhere");
}

#[test]
fn a_shaft_runs_through_every_storey_it_serves() {
    let (_, structure) = build();
    let shaft =
        |x: [f32; 2]| Reserve { purpose: Purpose::Shaft, ..room("ducts", x, [1.0, 3.0], 0.0, 6.8) };
    assert!(shaft_blockers(&structure, &shaft([9.0, 11.0])).is_empty());
    let blocked = shaft_blockers(&structure, &shaft([7.0, 9.0]));
    assert_eq!(blocked, [PartId::from_name("slab/west")].into());
}

// S6

#[test]
fn a_rebuilt_world_keeps_its_thresholds() {
    let map = build().0;
    assert_eq!(drifts(&map, &build().0, 0.01), []);
    let mut wider = plan();
    wider.add(Surface::flat("yard", rect([14.0, 20.0], [12.4, 18.0]), 0.0));
    wider.link("street", "yard");
    assert_eq!(drifts(&map, &wider.build().unwrap(), 0.01), [], "growth is no drift");
}

#[test]
fn moved_lost_and_reopened_thresholds_are_reported() {
    let map = build().0;
    let threshold = map.exits(SurfaceId::from_name("landing")).next().unwrap().id;
    let mut plan = plan();
    plan.remove("landing");
    plan.add(Surface::flat("landing", rect([8.8, 13.0], [0.9, 3.3]), 1.7));
    plan.link("flight", "landing");
    let found = drifts(&map, &plan.clone().build().unwrap(), 0.01);
    let moved =
        |d: &Drift| matches!(d, Drift::MovedThreshold(id, by) if *id == threshold && *by > 0.5);
    assert!(matches!(&found[..], [one] if moved(one)), "{found:?}");

    plan.remove("landing");
    let found = drifts(&map, &plan.build().unwrap(), 0.01);
    let lost = [Drift::LostFloor(SurfaceId::from_name("landing")), Drift::LostThreshold(threshold)];
    assert_eq!(found, lost);

    let mut closed = build().0;
    let gate = PassageId::from_name("gate");
    closed.set_access(gate, Access::Closed, &[], 0.35).unwrap();
    assert_eq!(drifts(&closed, &map, 0.01), [Drift::Access(gate, Some(Access::Open))]);
    let mut rebuilt = build().0;
    rebuilt.adopt_access(&closed);
    assert_eq!(drifts(&closed, &rebuilt, 0.01), [], "the gate stays closed");
}

#[test]
fn a_shell_agrees_with_the_envelope_it_claims() {
    // The ground is wider than the house, so it belongs to someone else.
    let own = parts().into_iter().filter(|p| p.name != "ground");
    assert_eq!(overhangs(&Structure::new(own).unwrap(), &envelope(), 0.3), []);
    let bay = part("bay", Role::Volume, [2.0, 5.0], [6.0, 7.5], [0.0, 3.0]);
    let id = bay.id;
    let own = parts().into_iter().filter(|p| p.name != "ground").chain([bay]);
    let found = overhangs(&Structure::new(own).unwrap(), &envelope(), 0.3);
    assert!(matches!(found[..], [one] if one.part == id && one.reach > 1.0), "{found:?}");
}
