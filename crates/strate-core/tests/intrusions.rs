//! Thin things in awkward places. Each one is smaller than the grid that used to look for it.

mod common;

use std::f32::consts::FRAC_PI_4;

use common::{part, rect, turned};
use glam::{Quat, Vec3, Vec3Swizzles};
use strate_core::contract::{
    Envelope, Misfit, Purpose, Reserve, Tier, clear_opening, headroom, misfits, overhangs,
};
use strate_core::geometry::ConvexPolygon;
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

/// Tiers that leave a joint between them still cover a room. For a volume, that is contact.
#[test]
fn a_joint_between_two_tiers_is_no_gap_in_the_envelope() {
    let tier = |base, top| Tier { outline: rect([-0.4, 6.4], [-0.4, 6.4]), base, top };
    let faults = |gap: f32| {
        let tiers = vec![tier(-0.4, 1.1), tier(1.1 + gap, 3.4)];
        check(Envelope { name: "house".into(), tiers }, room(), &with([])).len()
    };
    assert_eq!([faults(0.015), faults(0.025)], [0, 1]);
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

fn tier(x: [f32; 2], z: [f32; 2]) -> Tier {
    Tier { outline: rect(x, z), base: 0.0, top: HEIGHT }
}

/// How far a part leaves a building, if that is reported.
fn reach(tiers: &[Tier], part: Part, allowed: f32) -> Option<f32> {
    let envelope = Envelope { name: "house".into(), tiers: tiers.to_vec() };
    let found = overhangs(&Structure::new([part]).unwrap(), &envelope, allowed);
    found.first().map(|o| o.reach)
}

fn overhang(tiers: &[Tier], x: [f32; 2], z: [f32; 2], allowed: f32) -> Option<f32> {
    reach(tiers, part("beam", Role::Beam, x, z, [1.0, 1.2]), allowed)
}

fn near(found: Option<f32>, expected: f32) -> bool {
    found.is_some_and(|reach| (reach - expected).abs() < 1e-3)
}

/// Two wings, 2 m apart.
fn wings() -> [Tier; 2] {
    [tier([0.0, 4.0], [0.0, 6.0]), tier([6.0, 10.0], [0.0, 6.0])]
}

/// Every corner of the beam is within 1.20 m of a wing. The middle of its long side is not.
#[test]
fn a_beam_is_farthest_from_two_wings_between_its_corners() {
    let found = overhang(&wings(), [3.0, 7.0], [5.9, 7.2], 1.35);
    assert!(near(found, 1.0_f32.hypot(1.2)), "{found:?}");
}

/// The farthest point lies inside the part, as far from two corners as from a wall.
#[test]
fn a_part_is_farthest_from_three_wings_in_its_middle() {
    let [a, b] = wings();
    let tiers = [a, b, tier([3.0, 7.0], [8.0, 12.0])];
    let found = overhang(&tiers, [3.0, 7.0], [5.9, 8.1], 1.2);
    assert!(near(found, 1.25), "{found:?}");
    assert_eq!(overhang(&tiers, [3.0, 7.0], [5.9, 8.1], 1.255), None);
}

/// Between the wings the limit is a circle around each corner: 1.35 m away, 1 m to the side.
#[test]
fn a_beam_may_leave_two_wings_by_the_projection_and_no_more() {
    let limit = 6.0 + (1.35_f32 * 1.35 - 1.0).sqrt();
    let to = |z: f32| overhang(&wings(), [3.0, 7.0], [5.9, z], 1.35);
    assert_eq!(to(limit), None);
    assert!(near(to(limit + 0.005), 1.0_f32.hypot(limit + 0.005 - 6.0)));
    // Along the whole gap, the farthest points form a line instead of a single one.
    let gap = |x: f32| [tier([0.0, 4.0], [0.0, 6.0]), tier([x, 10.0], [0.0, 6.0])];
    assert_eq!(overhang(&gap(6.7), [3.0, 8.0], [1.0, 5.0], 1.35), None);
    assert!(near(overhang(&gap(6.71), [3.0, 8.0], [1.0, 5.0], 1.35), 1.355));
}

#[test]
fn a_wing_counts_only_at_the_height_of_the_part() {
    let [a, b] = wings();
    let between = tier([4.0, 6.0], [0.0, 6.0]);
    let above = Tier { base: 6.0, top: 9.0, ..between.clone() };
    let found = overhang(&[a.clone(), b.clone(), above], [3.0, 7.0], [5.9, 7.2], 1.35);
    assert!(near(found, 1.0_f32.hypot(1.2)), "{found:?}");
    assert_eq!(overhang(&[a, b, between], [3.0, 7.0], [5.9, 7.2], 1.35), None);
}

/// The same scenes in any direction, away from the origin.
#[test]
fn an_overhang_does_not_depend_on_the_direction_of_a_building() {
    let [a, b] = wings();
    let scenes = [
        (vec![a.clone(), b.clone()], 7.2, 1.35, Some(1.0_f32.hypot(1.2))),
        (vec![a.clone(), b.clone()], 6.9, 1.35, None),
        (vec![a.clone(), b.clone(), tier([3.0, 7.0], [8.0, 12.0])], 8.1, 1.2, Some(1.25)),
        (vec![a, b, tier([3.0, 7.0], [8.0, 12.0])], 8.1, 1.255, None),
    ];
    for step in 0..24 {
        let turn = Quat::from_rotation_y(step as f32 * 0.27);
        let place = |p: Vec3| turn * p + Vec3::new(60.0, 0.0, -45.0);
        for (tiers, end, allowed, expected) in &scenes {
            let tiers = tiers.iter().map(|t| {
                let points =
                    t.outline.points().iter().map(|p| place(Vec3::new(p.x, 0.0, p.y)).xz());
                Tier { outline: ConvexPolygon::new(points.collect()).unwrap(), ..t.clone() }
            });
            let envelope = Envelope { name: "house".into(), tiers: tiers.collect() };
            let center = place(Vec3::new(5.0, 1.1, (5.9 + end) * 0.5));
            let beam = turned("beam", Role::Beam, center, Vec3::new(4.0, 0.2, end - 5.9), turn);
            let found = overhangs(&Structure::new([beam]).unwrap(), &envelope, *allowed);
            let found = found.first().map(|o| o.reach);
            let agrees = expected.map_or(found.is_none(), |reach| near(found, reach));
            assert!(agrees, "turn {step}, {allowed} m: {found:?} instead of {expected:?}");
        }
    }
}

const PLATES: [f32; 4] = [0.001, 0.01, 0.02, 0.021];

#[test]
fn a_plate_of_any_thickness_may_leave_by_the_projection_and_no_more() {
    let wing = [tier([0.0, 4.0], [0.0, 6.0])];
    for thickness in PLATES {
        let to = |x: f32, y: f32| {
            let plate = part("plate", Role::Slab, [3.0, x], [1.0, 5.0], [y, y + thickness]);
            reach(&wing, plate, 1.35)
        };
        assert_eq!(to(5.35, 1.0), None, "{thickness}");
        assert!(near(to(5.36, 1.0), 1.36), "{thickness}: {:?}", to(5.36, 1.0));
        // The projection also applies above and below the building.
        assert_eq!([to(5.0, 4.35 - thickness), to(5.0, -1.35)], [None; 2], "{thickness}");
        let beyond = [to(5.0, 4.36), to(5.0, -1.36 - thickness)];
        assert_eq!(beyond, [Some(f32::INFINITY); 2], "{thickness}");
    }
}

#[test]
fn a_thin_plate_is_farthest_between_two_wings_too() {
    for thickness in PLATES {
        let to = |z: f32| {
            let y = [1.0, 1.0 + thickness];
            reach(&wings(), part("plate", Role::Slab, [3.0, 7.0], [5.9, z], y), 1.35)
        };
        assert!(near(to(7.2), 1.0_f32.hypot(1.2)), "{thickness}: {:?}", to(7.2));
        assert_eq!(to(6.9), None, "{thickness}");
    }
}

/// A canopy that slopes away from the building, and one that also turns with it.
#[test]
fn a_thin_plate_that_leans_is_measured_like_any_other() {
    let wing = [tier([0.0, 4.0], [0.0, 6.0])];
    for thickness in PLATES {
        for lean in [0.01_f32, 0.2, 0.7] {
            let to = |x: f32| {
                let size = Vec3::new(2.0, thickness, 3.0);
                let turn = Quat::from_rotation_z(-lean);
                // Its upper outer corners are the farthest, half a thickness beyond its axis.
                let end = lean.cos() + 0.5 * thickness * lean.sin();
                let center = Vec3::new(x - end, 1.5, 3.0);
                reach(&wing, turned("canopy", Role::Slab, center, size, turn), 1.35)
            };
            assert_eq!(to(5.349), None, "{thickness}, {lean}");
            assert!(near(to(5.36), 1.36), "{thickness}, {lean}: {:?}", to(5.36));
        }
    }
}

/// Its footprint is smaller than a square centimeter.
#[test]
fn a_thin_post_is_not_too_small_to_leave_a_building() {
    let wing = [tier([0.0, 4.0], [0.0, 6.0])];
    for lean in [0.0, 0.1] {
        for width in [0.001, 0.005] {
            let at = |x: f32| {
                let size = Vec3::new(width, 2.0, width);
                let post = turned(
                    "post",
                    Role::Column,
                    Vec3::new(x, 1.5, 3.0),
                    size,
                    Quat::from_rotation_x(lean),
                );
                reach(&wing, post, 1.35)
            };
            assert_eq!(at(5.34), None, "{width}, {lean}");
            assert!(near(at(5.4), 1.4 + width * 0.5), "{width}, {lean}: {:?}", at(5.4));
        }
    }
}

/// A tall wall stands under one wide storey and above another. Between what the two allow, only
/// the narrow core of the building is left, over a height that may be tiny.
#[test]
fn a_wall_that_leaves_only_between_two_tiers_is_reported() {
    let narrow = Tier { top: 9.0, ..tier([0.0, 4.0], [0.0, 6.0]) };
    let across = |gap: f32, x: f32| {
        let wide = tier([0.0, 8.0], [0.0, 6.0]);
        let upper = Tier { base: HEIGHT + 2.0 * 1.35 + gap, top: 9.0, ..wide.clone() };
        let wall = part("wall", Role::Wall, [3.0, x], [1.0, 1.4], [1.0, 8.0]);
        reach(&[narrow.clone(), wide, upper], wall, 1.35)
    };
    for gap in [0.005, 0.01, 0.02, 0.021, 0.5] {
        assert!(near(across(gap, 8.0), 4.0), "{gap}: {:?}", across(gap, 8.0));
        assert_eq!(across(gap, 5.35), None, "{gap}");
    }
    // Both storeys are within a millimeter, which is rounding.
    assert_eq!([across(0.0, 8.0), across(0.001, 8.0)], [None; 2]);
}

/// A thick part whose last centimeter rises above everything its building allows.
#[test]
fn a_wall_that_rises_too_high_by_a_centimeter_is_reported() {
    let up_to = |top: f32| {
        let wall = part("wall", Role::Wall, [1.0, 3.0], [1.0, 1.4], [0.0, top]);
        reach(&[tier([0.0, 4.0], [0.0, 6.0])], wall, 1.35)
    };
    assert_eq!([up_to(4.35), up_to(4.3505)], [None; 2]);
    assert_eq!([up_to(4.355), up_to(4.36)], [Some(f32::INFINITY); 2]);
}
