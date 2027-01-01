//! What may stand in a shaft or in a protected void, and what may not.

mod common;

use common::{part, rect, turned};
use glam::{Quat, Vec3};
use strate_core::contract::{
    Envelope, Misfit, Occupant, Purpose, Reserve, StairFault, StairRule, Tier, flights, misfits,
    shaft_blockers, stair_faults,
};
use strate_core::geometry::OrientedBox;
use strate_core::id::{GroupId, PartId, SurfaceId};
use strate_core::structure::{Part, Role, Structure};
use strate_core::surface::{Surface, WalkMap, WalkPlan};

/// A switchback in a well of 5 × 7 m, from 0 to 3.4 m, with its landings.
fn plan() -> WalkPlan {
    let mut plan = WalkPlan::default();
    plan.add(Surface::flat("foot", rect([0.0, 5.0], [5.0, 7.0]), 0.0));
    plan.add(Surface::ramp("up", Vec3::new(1.2, 0.0, 5.0), Vec3::new(1.2, 1.7, 2.3), 2.4));
    plan.add(Surface::flat("half", rect([0.0, 5.0], [0.0, 2.3]), 1.7));
    plan.add(Surface::ramp("on", Vec3::new(3.8, 1.7, 2.3), Vec3::new(3.8, 3.4, 5.0), 2.4));
    plan.add(Surface::flat("head", rect([0.0, 5.0], [5.0, 7.0]), 3.4));
    for (a, b) in [("foot", "up"), ("up", "half"), ("half", "on"), ("on", "head")] {
        plan.link(a, b);
    }
    plan
}

fn map() -> WalkMap {
    plan().build().unwrap()
}

/// The plate under a flat surface.
fn plate(name: &str, x: [f32; 2], z: [f32; 2], top: f32) -> Part {
    let mut plate = part(&format!("plate/{name}"), Role::Deck, x, z, [top - 0.3, top]);
    plate.surface = Some(SurfaceId::from_name(name));
    plate
}

fn shaft() -> Reserve {
    Reserve {
        name: "well".into(),
        owner: Some("house".into()),
        purpose: Purpose::Shaft,
        outline: rect([0.0, 5.0], [0.0, 7.0]),
        base: 0.0,
        height: 9.0,
        admits: vec![],
    }
}

/// The well with everything that belongs in it.
fn well() -> Reserve {
    let walkways = ["foot", "up", "half", "on", "head"].map(|n| Occupant::Walkway(n.into()));
    let admits = walkways.into_iter().chain([Occupant::Part("spine".into())]).collect();
    Reserve { admits, ..shaft() }
}

/// Plates, flights, the wall between them, and a rail fixed to a landing.
fn stair() -> Vec<Part> {
    let slope = |name: &str, x: f32, from: [f32; 2], to: [f32; 2]| {
        let (a, b) = (Vec3::new(x, from[0] - 0.2, from[1]), Vec3::new(x, to[0] - 0.2, to[1]));
        let mut flight = part(name, Role::Deck, [0.0, 1.0], [0.0, 1.0], [0.0, 1.0]);
        flight.shape = OrientedBox::beam(a, b, 2.4, 0.3);
        flight.surface = Some(SurfaceId::from_name(name));
        flight
    };
    vec![
        plate("foot", [0.0, 5.0], [5.0, 7.0], 0.0),
        slope("up", 1.2, [0.0, 5.0], [1.7, 2.3]),
        plate("half", [0.0, 5.0], [0.0, 2.3], 1.7),
        slope("on", 3.8, [1.7, 2.3], [3.4, 5.0]),
        plate("head", [0.0, 5.0], [5.0, 7.0], 3.4),
        part("spine", Role::Wall, [2.4, 2.6], [2.3, 5.0], [0.0, 4.4]),
        part("rail", Role::Trim, [0.0, 2.4], [5.0, 5.1], [3.4, 4.4]),
    ]
}

fn with(extra: impl IntoIterator<Item = Part>) -> Structure {
    Structure::new(stair().into_iter().chain(extra)).unwrap()
}

fn found(reserves: &[Reserve], structure: &Structure, map: &WalkMap) -> Vec<Misfit> {
    let tier = Tier { outline: rect([-4.0, 9.0], [-1.0, 8.0]), base: -0.4, top: 9.4 };
    misfits(&[Envelope { name: "house".into(), tiers: vec![tier] }], reserves, structure, map, 2.6)
}

#[test]
fn a_switchback_belongs_in_its_own_well() {
    let structure = with([]);
    assert_eq!(shaft_blockers(&structure, &well()), [].into());
    assert_eq!(found(&[well()], &structure, &map()), []);
    // The same stair in a well that was never told about it.
    assert_eq!(shaft_blockers(&structure, &shaft()).len(), stair().len() - 1, "all but the foot");
}

#[test]
fn the_landing_of_another_stair_does_not_belong() {
    let mut plan = plan();
    plan.add(Surface::flat("other/landing", rect([3.0, 8.0], [0.0, 2.0]), 6.0));
    let landing = plate("other/landing", [3.0, 8.0], [0.0, 2.0], 6.0);
    let structure = with([landing.clone()]);
    assert_eq!(shaft_blockers(&structure, &well()), [landing.id].into());
    let misfits = found(&[well()], &structure, &plan.build().unwrap());
    let other =
        |m: &Misfit| matches!(m, Misfit::OnWalkway { surface, .. } if surface == "other/landing");
    assert!(misfits.len() == 1 && other(&misfits[0]), "{misfits:?}");
}

#[test]
fn a_beam_crosses_only_with_permission() {
    let beam = part("tie", Role::Beam, [-1.0, 6.0], [3.0, 3.1], [7.0, 7.1]);
    let structure = with([beam.clone()]);
    assert_eq!(shaft_blockers(&structure, &well()), [beam.id].into());
    let mut allowed = well();
    allowed.admits.push(Occupant::Part("tie".into()));
    assert_eq!(shaft_blockers(&structure, &allowed), [].into());
}

#[test]
fn a_permission_for_nothing_is_out_of_date() {
    let mut stale = well();
    stale.admits.push(Occupant::Part("tie".into()));
    stale.admits.push(Occupant::Walkway("ladder".into()));
    let unknown = |occupant: &str| Misfit::UnknownOccupant {
        reserve: "well".into(),
        occupant: occupant.into(),
    };
    assert_eq!(found(&[stale], &with([]), &map()), ["tie", "ladder"].map(unknown));
}

/// Touching an admitted landing is not enough to belong.
#[test]
fn a_detail_belongs_only_with_its_owner() {
    let mut pipe = part("pipe", Role::Trim, [1.0, 1.2], [5.2, 5.4], [3.4, 9.5]);
    assert_eq!(shaft_blockers(&with([pipe.clone()]), &well()), [].into());
    pipe.group = GroupId::from_name("neighbor");
    assert_eq!(shaft_blockers(&with([pipe.clone()]), &well()), [pipe.id].into());
}

#[test]
fn a_void_covers_a_walkway_but_none_crosses_it() {
    let void = |base: f32| Reserve { purpose: Purpose::Void, owner: None, base, ..shaft() };
    let mut plan = WalkPlan::default();
    plan.add(Surface::flat("street", rect([-3.0, 8.0], [1.0, 3.0]), 1.0));
    let map = plan.build().unwrap();
    let structure = Structure::new([plate("street", [-3.0, 8.0], [1.0, 3.0], 1.0)]).unwrap();
    for base in [1.0, 2.0] {
        assert_eq!(found(&[void(base)], &structure, &map), [], "the street runs below");
        assert_eq!(shaft_blockers(&structure, &void(base)), [].into());
    }
    assert!(matches!(found(&[void(0.0)], &structure, &map)[..], [Misfit::OnWalkway { .. }]));
    assert_eq!(shaft_blockers(&structure, &void(0.0)).len(), 1);
    let bridge = Reserve { admits: vec![Occupant::Walkway("street".into())], ..void(0.0) };
    assert_eq!(found(std::slice::from_ref(&bridge), &structure, &map), []);
    assert_eq!(shaft_blockers(&structure, &bridge), [].into());
}

#[test]
fn a_well_that_a_rebuild_obstructs_is_reported() {
    assert_eq!(shaft_blockers(&with([]), &well()), [].into());
    let slab = part("storey/slab", Role::Slab, [-4.0, 9.0], [-1.0, 8.0], [6.0, 6.4]);
    // The order of construction changes nothing.
    let rebuilt = Structure::new([slab.clone()].into_iter().chain(stair().into_iter().rev()));
    assert_eq!(shaft_blockers(&rebuilt.unwrap(), &well()), [slab.id].into());
}

/// S1: a stair that is admitted to its well is not admitted to the rooms beside it.
#[test]
fn rooms_and_wells_stay_apart() {
    let closet = Reserve {
        name: "closet".into(),
        purpose: Purpose::Interior,
        outline: rect([2.6, 5.0], [0.0, 2.3]),
        base: 1.7,
        height: 2.0,
        admits: vec![Occupant::Walkway("half".into())],
        ..shaft()
    };
    let found = found(&[well(), closet], &with([]), &map());
    assert!(found.iter().any(|m| matches!(m, Misfit::Overlap { .. })), "{found:?}");
    let taken = |m: &Misfit| matches!(m, Misfit::OnWalkway { surface, .. } if surface == "half");
    assert!(found.iter().any(taken), "{found:?}");
}

/// S3: a permission to cross the well says nothing about the heads of those who climb.
#[test]
fn an_admitted_beam_still_has_to_clear_the_flights() {
    let rule = StairRule {
        gradient: 0.3,
        riser: 0.18,
        tread: 0.25,
        headroom: 2.2,
        landing: 1.2,
        step: 0.35,
        edging: 0.08,
    };
    let faults = |bottom: f32| {
        let beam = part("tie", Role::Beam, [0.0, 2.4], [3.0, 3.1], [bottom, bottom + 0.1]);
        let mut allowed = well();
        allowed.admits.push(Occupant::Part("tie".into()));
        let structure = with([beam]);
        assert_eq!(shaft_blockers(&structure, &allowed), [].into());
        stair_faults(&flights(&structure, &map(), &rule), &rule)
    };
    assert_eq!(faults(4.2), []);
    assert!(matches!(&faults(3.0)[..], [StairFault::Low { flight, .. }] if flight == "up"));
}

#[test]
fn a_foreign_floor_across_the_shaft_is_reported() {
    let foreign = plate("someone else", [-3.0, 8.0], [1.0, 3.0], 6.0);
    let structure = Structure::new([foreign.clone()]).unwrap();
    assert_eq!(shaft_blockers(&structure, &shaft()), [foreign.id].into());
}

#[test]
fn a_walkable_slab_through_a_void_is_reported() {
    let void = Reserve { purpose: Purpose::Void, owner: None, ..shaft() };
    let slab = plate("bridge", [-3.0, 8.0], [1.0, 3.0], 6.0);
    let structure = Structure::new([slab.clone()]).unwrap();
    assert_eq!(shaft_blockers(&structure, &void), [slab.id].into());
}

#[test]
fn trim_and_thin_rods_block_a_shaft_too() {
    let duct = part("duct", Role::Trim, [-1.0, 6.0], [3.0, 3.8], [5.0, 5.6]);
    let rod = part("rod", Role::Beam, [2.0, 2.1], [2.0, 2.1], [4.0, 5.0]);
    let (center, size) = (Vec3::new(0.5, 7.0, 0.5), Vec3::new(3.0, 0.05, 0.05));
    let raking = Quat::from_rotation_y(0.8) * Quat::from_rotation_z(0.6);
    let tie = turned("tie", Role::Beam, center, size, raking);
    let structure = Structure::new([duct, rod, tie]).unwrap();
    let expected = ["duct", "rod", "tie"].map(PartId::from_name);
    assert_eq!(shaft_blockers(&structure, &shaft()), expected.into());
}

/// No part is too thin to cross a shaft. Contact along its edge is still a joint.
#[test]
fn a_rod_of_any_size_through_a_shaft_is_reported() {
    for size in [0.001, 0.005, 0.02] {
        let blocks = |rod: Part| shaft_blockers(&with([rod]), &well()).len();
        let rod = |x: f32| part("rod", Role::Trim, [x, x + size], [3.0, 3.0 + size], [5.0, 8.0]);
        assert_eq!(blocks(rod(1.0)), 1, "{size}");
        let turn = Quat::from_rotation_z(0.3);
        let leaning = |x: f32| {
            turned("rod", Role::Trim, Vec3::new(x, 7.0, 3.0), Vec3::new(size, 2.0, size), turn)
        };
        assert_eq!(blocks(leaning(2.0)), 1, "{size}");
        // 15 mm inside the edge is within the tolerance of a joint, 25 mm is not.
        assert_eq!([blocks(rod(0.015 - size)), blocks(rod(0.025 - size))], [0, 1], "{size}");
        assert_eq!(blocks(rod(-0.5)), 0, "{size}");
    }
}
