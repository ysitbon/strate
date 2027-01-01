//! Thin plates that lean a little, and leave the height of the body part of the way.
//!
//! Over the thickness of such a plate nothing seems to lean. Over its length the height changes by
//! several times that thickness, and decides where it is in the way.

use glam::{DQuat, DVec2, DVec3, Vec2, Vec3, Vec3Swizzles};
use strate_core::geometry::OrientedBox;

use crate::scene::{BODY, Blocker, PLACES, Place, RESIDUAL, Random, World};

const HALF: f64 = 0.6;
/// A frame at walking speed, a stride, and the whole way at once.
const STEPS: [f32; 3] = [4.3 / 60.0, 0.33, 4.0];

/// Which end of the height of the body a plate crosses.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Crosses {
    Head,
    Step,
}

/// A plate of 1.20 m by 0.10 m over the whole doorway. The face turned to the body meets the head
/// or the step at `edge`, and rises by `slope` per meter toward the east.
fn plate(crosses: Crosses, slope: f64, edge: f64, thickness: f64) -> Blocker {
    // Half the thickness, measured along the vertical.
    let half = thickness * 0.5 * slope.hypot(1.0);
    let middle = match crosses {
        Crosses::Head => f64::from(BODY.height) + half,
        Crosses::Step => f64::from(BODY.step) - half,
    };
    let end = |x: f64| DVec3::new(x, middle + slope * (x - edge), 0.0).as_vec3();
    // The low end is under the head, and the high end over the step.
    let west = (crosses == Crosses::Head) == (slope > 0.0);
    let (x0, x1) = if west { (-HALF, edge) } else { (edge, HALF) };
    Blocker {
        shape: OrientedBox::beam(end(-HALF), end(HALF), 0.10, thickness as f32),
        print: [(x0, -0.05), (x1, -0.05), (x1, 0.05), (x0, 0.05)].map(DVec2::from).to_vec(),
    }
}

/// How far rounding moves the place where a face meets a level. `f32` decides the heights, and a
/// gentle slope multiplies what it leaves.
fn rounding(place: Place, slope: f64) -> f64 {
    let height = 5e-7 + f64::from(place.at.y.abs() * f32::EPSILON) * 1.5;
    f64::from(place.rounding()) + height / slope.abs()
}

/// Extent along the threshold of what the plate has over the height of the body.
fn extent(shape: &OrientedBox, place: Place) -> Option<(f64, f64)> {
    let (low, high) = (place.at.y + BODY.step, place.at.y + BODY.height);
    let along = place.turn(Vec3::X).xz();
    let outline = place.solid(shape).outline_between(low, high)?;
    let (from, to) = outline.span(along, place.at.xz());
    Some((f64::from(from), f64::from(to)))
}

/// Where a body that walks straight on from either side ends, and what was wrong on the way.
fn crossings(world: &World, x: f32) -> Vec<(f64, Result<DVec2, String>)> {
    let tries = [-1.0_f32, 1.0].into_iter().flat_map(|side| STEPS.map(|step| (side, step)));
    tries
        .map(|(side, step)| {
            let calls = (4.0 / step).round() as usize;
            let heading = Vec2::new(0.0, -side * step);
            let run = world.push(world.stand(x, side * 2.0), heading, calls);
            (f64::from(side), run.map(|path| world.local(path[path.len() - 1])))
        })
        .collect()
}

/// The reproduction. It rises by 6 mm over its length, and the western quarter is below the head.
fn reported() -> Blocker {
    let ends = [Vec3::new(-0.6, 1.799, 0.0), Vec3::new(0.6, 1.805, 0.0)];
    let print = [(-0.6, -0.05), (-0.3, -0.05), (-0.3, 0.05), (-0.6, 0.05)];
    Blocker {
        shape: OrientedBox::beam(ends[0], ends[1], 0.10, 0.001),
        print: print.map(DVec2::from).to_vec(),
    }
}

#[test]
fn the_outline_of_a_plate_ends_where_it_leaves_the_height() {
    for place in PLACES {
        let (from, to) = extent(&reported().shape, place).unwrap();
        let slack = rounding(place, 0.005);
        assert!((from + 0.6).abs() < slack && (to + 0.3).abs() < slack, "{from} {to}, {place:?}");
    }
}

#[test]
fn the_opening_beside_a_low_end_is_measured() {
    for place in PLACES {
        for found in World::new(&[reported()], place).openings() {
            let error = (f64::from(found.width) - 0.9).abs();
            assert!(error < rounding(place, 0.005), "{found:?}, {place:?}");
            assert!((found.height - BODY.height).abs() < 1e-3, "{found:?}, {place:?}");
        }
    }
}

#[test]
fn a_body_is_blocked_under_the_low_end_only() {
    for place in PLACES {
        let world = World::new(&[reported()], place);
        let blocks = |x: f32| {
            let (p, y) = (place.place(Vec3::new(x, 0.0, 0.0)).xz(), place.at.y);
            let solids = world.structure.solids();
            solids.blocks_body(p, BODY.radius, y + BODY.step, y + BODY.height)
        };
        // It reaches 0.35 m west of its axis, and the plate ends at -0.3.
        assert_eq!([-0.2, 0.04, 0.06, 0.15].map(blocks), [true, true, false, false], "{place:?}");
    }
}

#[test]
fn a_body_walks_past_the_low_end_from_both_sides() {
    for place in PLACES {
        let world = World::new(&[reported()], place);
        for (side, end) in crossings(&world, 0.15) {
            let end = end.unwrap();
            assert!(end.y * side < -1.9 && (end.x - 0.15).abs() < 1e-3, "{side}: {end}, {place:?}");
        }
    }
}

/// Slopes of both signs at the head and at the step, and thicknesses on both sides of any limit
/// that would compare the lean over the thickness with a constant.
#[test]
fn the_slope_and_the_thickness_of_a_plate_do_not_matter() {
    let mut wrong = Vec::new();
    for crosses in [Crosses::Head, Crosses::Step] {
        for slope in [0.002, -0.002, 0.005, -0.005, 0.01, -0.01, 0.05, -0.05] {
            for thickness in [0.0005, 0.001, 0.0019, 0.002, 0.0021, 0.005, 0.02] {
                // 0.90 m is left beside the plate, then 0.60 m, which is too narrow.
                let west = (crosses == Crosses::Head) == (slope > 0.0);
                let open = if west { 1.0 } else { -1.0 };
                for (edge, free, x) in [(-0.3 * open, 0.9, 0.15), (0.0, 0.6, 0.3)] {
                    let plate = plate(crosses, slope, edge, thickness);
                    for place in PLACES {
                        let slack = rounding(place, slope);
                        let world = World::new(std::slice::from_ref(&plate), place).allowing(slack);
                        let mut fail = |what: String| {
                            let at = format!("{crosses:?} {slope} {thickness} {free}, {place:?}");
                            wrong.push(format!("{what}: {at}"));
                        };
                        let (from, to) = extent(&plate.shape, place).unwrap();
                        let cut = if west { to } else { from };
                        if (cut - edge).abs() > slack {
                            fail(format!("outline {from} to {to}"));
                        }
                        let widths = world.openings().map(|o| f64::from(o.width));
                        if widths.iter().any(|w| (w - free).abs() > slack) {
                            fail(format!("widths {widths:?}"));
                        }
                        for (side, end) in crossings(&world, (x * open) as f32) {
                            let passes = free > 0.7;
                            if !matches!(end, Ok(end) if (end.y * side < 0.0) == passes) {
                                fail(format!("from {side} to {end:?}"));
                            }
                        }
                    }
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{} wrong, first {:#?}", wrong.len(), &wrong[..wrong.len().min(8)]);
}

#[test]
fn a_plate_out_of_reach_is_free_and_one_within_reach_is_not() {
    // Over the head, under the step, and at the waist. All rise by 6 mm.
    for (low, free) in [(1.802, 1.2), (0.34, 1.2), (1.0, 0.0), (0.352, 0.0), (1.79, 0.0)] {
        for [west, east] in [[low, low + 0.006], [low + 0.006, low]] {
            let ends = [Vec3::new(-0.6, west, 0.0), Vec3::new(0.6, east, 0.0)];
            let whole = [(-0.6, -0.05), (0.6, -0.05), (0.6, 0.05), (-0.6, 0.05)];
            let print = if free > 0.0 { vec![] } else { whole.map(DVec2::from).to_vec() };
            let shape = OrientedBox::beam(ends[0], ends[1], 0.10, 0.001);
            for place in PLACES {
                assert_eq!(extent(&shape, place).is_some(), free == 0.0, "{low}, {place:?}");
                let world = World::new(&[Blocker { shape, print: print.clone() }], place);
                for found in world.openings() {
                    assert!((found.width - free).abs() < place.rounding(), "{low}: {found:?}");
                }
                for (side, end) in crossings(&world, 0.0) {
                    assert_eq!(end.unwrap().y * side < 0.0, free > 0.0, "{low}, {place:?}");
                }
            }
        }
    }
}

/// A canopy of 1.20 m through the doorway, that rises from south to north. Its southern quarter is
/// under the head. A body from the north gets as far as that, and not further.
#[test]
fn a_canopy_that_rises_across_the_threshold_blocks_one_side() {
    let ends = [Vec3::new(0.0, 1.799, -0.6), Vec3::new(0.0, 1.805, 0.6)];
    let shape = OrientedBox::beam(ends[0], ends[1], 1.2, 0.001);
    let print = [(-0.6, -0.6), (0.6, -0.6), (0.6, -0.3), (-0.6, -0.3)];
    let canopy = Blocker { shape, print: print.map(DVec2::from).to_vec() };
    for place in PLACES {
        let slack = rounding(place, 0.005);
        let world = World::new(std::slice::from_ref(&canopy), place).allowing(slack);
        // S2 looks 0.34 m to each side: from -0.44 to 0.24, and from -0.24 to 0.44.
        let [south, north] = world.openings().map(|o| o.width);
        assert!(south < 1e-4 && (north - 1.2).abs() < place.rounding(), "{south} {north}");
        for (side, end) in crossings(&world, 0.0) {
            let (end, expected) = (end.unwrap().y, if side < 0.0 { -0.95 } else { 0.05 });
            assert!((end - expected).abs() < RESIDUAL + slack, "{side}: {end}, {place:?}");
        }
    }
}

/// Furthest position along `axis` in the part of a box between two heights, from its center.
/// Starts at the furthest corner, then gives up the least along `axis` for the height it lacks.
fn furthest(half: DVec3, turn: DQuat, axis: DVec3, [low, high]: [f64; 2]) -> Option<f64> {
    let sides = [DVec3::X, DVec3::Y, DVec3::Z].map(|side| turn * side);
    let gain = sides.map(|side| side.dot(axis));
    let rise = sides.map(|side| side.y);
    let at: [f64; 3] = std::array::from_fn(|i| half[i].copysign(gain[i]));
    let (mut best, mut y) = (0.0, 0.0);
    for i in 0..3 {
        best += at[i] * gain[i];
        y += at[i] * rise[i];
    }
    let way = if y > high { -1.0 } else { 1.0 };
    let mut lacks = (y - high).max(low - y).max(0.0);
    let mut order = [0, 1, 2];
    let price = |i: usize| gain[i].abs() / rise[i].abs().max(1e-300);
    order.sort_by(|a, b| price(*a).total_cmp(&price(*b)));
    for i in order {
        // Moving to the other side of this axis helps when it goes the right way.
        if -at[i] * rise[i] * way > 0.0 {
            let given = lacks.min(2.0 * half[i] * rise[i].abs());
            best -= given * price(i);
            lacks -= given;
        }
    }
    (lacks <= 0.0).then_some(best)
}

/// Boxes of any proportions, from exactly upright to leaning by 0.3, between two heights that often
/// cut them. Along every direction the outline has to end where the solid does.
#[test]
fn an_outline_ends_where_the_solid_does_however_little_it_leans() {
    let mut random = Random(17);
    let (mut cut, mut gone) = (0, 0);
    for round in 0..20_000 {
        let mut size = || 10.0_f64.powf(random.between(-3.5, 0.7)) * 0.5;
        let half = DVec3::new(size(), size(), size()).as_vec3();
        let lean = if round % 8 == 0 { 0.0 } else { 10.0_f64.powf(random.between(-8.0, -0.5)) };
        let toward = random.between(0.0, 6.3);
        let tilt = DQuat::from_axis_angle(DVec3::new(toward.cos(), 0.0, toward.sin()), lean);
        let turn = tilt * DQuat::from_rotation_y(random.between(-3.1, 3.1));
        let solid = OrientedBox { center: Vec3::ZERO, half, rotation: turn.as_quat() };
        let (half, turn) = (half.as_dvec3(), solid.rotation.as_dquat().normalize());
        let reach = f64::from(solid.bounds().max.y);
        let (a, b) = (random.between(-1.2, 1.2) * reach, random.between(-1.2, 1.2) * reach);
        let (low, high) = (a.min(b) as f32, a.max(b) as f32);
        // Rounding moves a height by this much, and the outline with it.
        let (up, aside) = (1e-6_f64, 2e-6);
        let band = |by: f64| [f64::from(low) - by, f64::from(high) + by];
        let outline = solid.outline_between(low, high);
        for turned in 0..8 {
            let axis = Vec2::from_angle(turned as f32 * std::f32::consts::FRAC_PI_4);
            let flat = DVec3::new(f64::from(axis.x), 0.0, f64::from(axis.y));
            let most = furthest(half, turn, flat, band(up));
            let least =
                if high - low > 2e-6 { furthest(half, turn, flat, band(-up)) } else { None };
            let found = outline.as_ref().map(|o| f64::from(o.span(axis, Vec2::ZERO).1));
            let (Some(found), Some(most)) = (found, most) else {
                assert!(found.is_none() && least.is_none(), "{round}: {solid:?} {low} {high}");
                gone += 1;
                continue;
            };
            let whole = furthest(half, turn, flat, [-1e9, 1e9]).unwrap();
            cut += usize::from(most < whole - 1e-3);
            assert!(
                found <= most + aside && least.is_none_or(|l| found >= l - aside),
                "{round}: {found}, not {least:?} to {most}, {solid:?} {low} {high}"
            );
        }
    }
    assert!(cut > 1_000 && gone > 1_000, "the heights hardly cut anything: {cut}, {gone}");
}
