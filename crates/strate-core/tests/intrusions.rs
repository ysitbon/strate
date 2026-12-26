//! Thin things in awkward places. Each one is smaller than the grid that used to look for it.

mod common;

use std::f32::consts::FRAC_PI_4;

use common::{part, rect, turned};
use glam::{Quat, Vec3};
use strate_core::contract::{
    Envelope, Misfit, Purpose, Reserve, Tier, clear_opening, headroom, misfits, overhangs,
};
use strate_core::structure::{Clearance, Part, Role, Structure, obstructions};
use strate_core::surface::{Surface, WalkMap, WalkPlan};

const HEIGHT: f32 = 3.0;

/// A room of 6 × 6 m between two slabs. Its walls stand around it.
fn shell() -> Vec<Part> {
    let (all, y) = ([-0.4, 6.4], [0.0, HEIGHT]);
    vec![
        part("floor", Role::Foundation, all, all, [-0.4, 0.0]),
        part("ceiling", Role::Slab, all, all, [HEIGHT, HEIGHT + 0.4]),
        part("wall/west", Role::Wall, [-0.4, 0.0], all, y),
        part("wall/east", Role::Wall, [6.0, 6.4], all, y),
        part("wall/north", Role::Wall, [0.0, 6.0], [-0.4, 0.0], y),
        part("wall/south", Role::Wall, [0.0, 6.0], [6.0, 6.4], y),
    ]
}

fn with(extra: impl IntoIterator<Item = Part>) -> Structure {
    Structure::new(shell().into_iter().chain(extra)).unwrap()
}

fn envelope() -> Envelope {
    let outline = rect([-0.4, 6.4], [-0.4, 6.4]);
    Envelope { name: "house".into(), tiers: vec![Tier { outline, base: -0.4, top: 3.4 }] }
}

fn room() -> Reserve {
    Reserve {
        name: "room".into(),
        owner: Some("house".into()),
        purpose: Purpose::Interior,
        outline: rect([0.0, 6.0], [0.0, 6.0]),
        base: 0.0,
        height: HEIGHT,
        admits: vec![],
    }
}

fn empty() -> WalkMap {
    WalkPlan::default().build().unwrap()
}

fn check(envelope: Envelope, room: Reserve, structure: &Structure) -> Vec<Misfit> {
    misfits(&[envelope], &[room], structure, &empty(), 2.6)
}

fn low(faults: &[Misfit], expected: f32) -> bool {
    matches!(faults, [Misfit::TooLow { height, .. }] if (height - expected).abs() < 1e-3)
}

#[test]
fn a_beam_of_ten_centimeters_cannot_hide_between_two_rows() {
    let beam = part("beam", Role::Beam, [1.2, 1.3], [0.0, 6.0], [2.4, 2.6]);
    let faults = check(envelope(), room(), &with([beam]));
    assert!(low(&faults, 2.4), "{faults:?}");
}

#[test]
fn a_thin_blade_across_the_diagonal_is_found() {
    let turn = Quat::from_rotation_y(FRAC_PI_4);
    let center = Vec3::new(3.0625, 2.7, 3.0625);
    let blade = turned("blade", Role::Wall, center, Vec3::new(4.0, 0.4, 0.04), turn);
    let faults = check(envelope(), room(), &with([blade]));
    assert!(low(&faults, 2.5), "{faults:?}");
}

#[test]
fn a_leaning_rod_is_as_low_as_its_lowest_free_point() {
    // It comes down to 1.9 m above the floor at one end only.
    let rod = strate_core::geometry::OrientedBox::beam(
        Vec3::new(1.0, 2.0, 1.25),
        Vec3::new(5.0, 2.9, 1.25),
        0.05,
        0.05,
    );
    let lowest = rod.bounds().min.y;
    let rod = Part::new("rod", "house", strate_core::structure::Era(0), Role::Beam, rod);
    let faults = check(envelope(), room(), &with([rod]));
    assert!(low(&faults, lowest), "{lowest}: {faults:?}");
}

#[test]
fn a_gap_of_ten_centimeters_in_the_floor_is_no_floor() {
    let mut parts = shell();
    parts.retain(|p| p.name != "floor");
    parts.push(part("floor/west", Role::Slab, [-0.4, 2.95], [-0.4, 6.4], [-0.4, 0.0]));
    parts.push(part("floor/east", Role::Slab, [3.05, 6.4], [-0.4, 6.4], [-0.4, 0.0]));
    let faults = check(envelope(), room(), &Structure::new(parts).unwrap());
    assert!(
        matches!(faults[..], [Misfit::NoFloor { area, .. }] if (area - 0.6).abs() < 1e-3),
        "{faults:?}"
    );
}

#[test]
fn a_room_that_leaves_its_building_by_ten_centimeters_is_reported() {
    let wide = Reserve { outline: rect([0.0, 6.5], [0.0, 6.0]), ..room() };
    let mut narrow = shell();
    narrow.retain(|p| p.name != "wall/east");
    narrow.push(part("more floor", Role::Foundation, [6.4, 7.0], [-0.4, 6.4], [-0.4, 0.0]));
    let faults = check(envelope(), wide, &Structure::new(narrow).unwrap());
    assert!(
        matches!(faults[..], [Misfit::OutsideEnvelope { area, .. }] if (area - 0.6).abs() < 1e-3),
        "{faults:?}"
    );
}

#[test]
fn a_missing_stretch_of_the_envelope_is_found_at_any_height() {
    let tier = |base, top| Tier { outline: rect([-0.4, 6.4], [-0.4, 6.4]), base, top };
    let split = Envelope { name: "house".into(), tiers: vec![tier(-0.4, 1.1), tier(1.4, 3.4)] };
    let faults = check(split, room(), &with([]));
    assert!(matches!(faults[..], [Misfit::OutsideEnvelope { .. }]), "{faults:?}");
}

#[test]
fn contact_within_the_joint_tolerance_is_no_intrusion() {
    let lining = part("lining", Role::Trim, [0.0, 0.015], [0.0, 6.0], [1.0, 2.0]);
    let ceiling = part("finish", Role::Trim, [0.0, 6.0], [0.0, 6.0], [HEIGHT - 0.015, HEIGHT]);
    assert_eq!(check(envelope(), room(), &with([lining, ceiling])), []);
    // A joint in the floor, narrower than the tolerance.
    let mut parts = shell();
    parts.retain(|p| p.name != "floor");
    parts.push(part("floor/west", Role::Slab, [-0.4, 3.0], [-0.4, 6.4], [-0.4, 0.0]));
    parts.push(part("floor/east", Role::Slab, [3.015, 6.4], [-0.4, 6.4], [-0.4, 0.0]));
    assert_eq!(check(envelope(), room(), &Structure::new(parts).unwrap()), []);
}

#[test]
fn a_column_is_deducted_but_a_ledge_on_it_is_not_forgiven() {
    let column = part("column", Role::Column, [2.0, 2.4], [2.0, 2.4], [0.0, HEIGHT]);
    assert_eq!(check(envelope(), room(), &with([column.clone()])), []);
    let ledge = part("ledge", Role::Bracket, [2.4, 2.48], [2.0, 2.4], [2.0, 2.2]);
    let faults = check(envelope(), room(), &with([column, ledge]));
    assert!(low(&faults, 2.0), "{faults:?}");
}

/// A flight that rises 1.70 m over 2.70 m, 2.40 m wide.
fn flight() -> WalkMap {
    let mut plan = WalkPlan::default();
    plan.add(Surface::ramp("flight", Vec3::new(0.0, 0.0, 1.2), Vec3::new(2.7, 1.7, 1.2), 2.4));
    plan.build().unwrap()
}

#[test]
fn a_low_beam_over_a_slope_is_measured_from_the_slope() {
    let map = flight();
    let surface = map.surface_named("flight").unwrap();
    // Its uphill edge is the closest to the steps.
    let beam = part("beam", Role::Beam, [1.29, 1.34], [0.0, 2.4], [2.8, 3.0]);
    let expected = 2.8 - 1.34 * 1.7 / 2.7;
    let found = headroom(&Structure::new([beam]).unwrap(), &map, surface, 0.35, 0.02);
    assert!((found - expected).abs() < 1e-3, "{found} instead of {expected}");
}

/// Level slices of the slope, 0.45 m long here, hid up to 28 cm at the end of each.
#[test]
fn a_beam_over_the_end_of_a_slice_obstructs_a_slope() {
    let map = flight();
    let surface = map.surface_named("flight").unwrap();
    let clearance = Clearance { step: 0.35, headroom: 2.6 };
    let above = |height: f32| {
        let low = 0.45 * 1.7 / 2.7 + height;
        let beam = part("beam", Role::Beam, [0.4, 0.45], [0.0, 2.4], [low, low + 0.2]);
        obstructions(&Structure::new([beam]).unwrap(), surface, clearance).len()
    };
    assert_eq!([above(2.4), above(2.65)], [1, 0]);
}

#[test]
fn a_post_of_three_centimeters_splits_a_door() {
    let mut plan = WalkPlan::default();
    plan.add(Surface::flat("a", rect([0.0, 2.4], [0.0, 3.0]), 0.0));
    plan.add(Surface::flat("b", rect([0.0, 2.4], [3.0, 6.0]), 0.0));
    plan.link("a", "b");
    let map = plan.build().unwrap();
    let post = part("post", Role::Column, [1.01, 1.04], [3.1, 3.13], [0.0, 3.0]);
    let found = clear_opening(&Structure::new([post]).unwrap(), &map.portals()[0], 2.6, 0.35);
    assert!((found.width - 1.36).abs() < 1e-3, "{found:?}");
}

#[test]
fn a_part_that_crosses_a_notch_of_its_building_is_reported() {
    let tier = |x| Tier { outline: rect(x, [0.0, 6.0]), base: 0.0, top: 3.0 };
    let split = Envelope { name: "house".into(), tiers: vec![tier([0.0, 4.9]), tier([5.7, 9.0])] };
    let bar = part("bar", Role::Beam, [0.5, 8.5], [1.0, 1.2], [1.0, 1.2]);
    let found = overhangs(&Structure::new([bar]).unwrap(), &split, 0.1);
    assert_eq!(found.len(), 1, "both ends are inside, the middle is not");
}
