//! The walking controller against outcomes worked out by hand.

use glam::{DVec2, Vec2, Vec3};
use strate_core::geometry::OrientedBox;
use strate_core::id::PartId;
use strate_core::solids::SolidIndex;
use strate_core::surface::{Footing, Surface, WalkPlan};
use strate_core::walk::walk;

use crate::cases::{cases, lined};
use crate::scene::{BODY, PLACES, RESIDUAL, Random, World, cuboid, distance, leaning, post};

/// A fraction of a frame, a frame at walking speed, a stride, and the whole way at once.
const STEPS: [f32; 4] = [0.01, 4.3 / 60.0, 0.33, 4.0];

/// `--nocapture` prints the table.
#[test]
fn a_body_gets_through_where_there_is_room_and_nowhere_else() {
    let mut wrong = Vec::new();
    println!(
        "| In the doorway | Gets through at | Held back at | Attempts | Wrong |\n|---|---|---|---|---|"
    );
    for case in cases() {
        let (before, mut attempts) = (wrong.len(), 0);
        for place in PLACES {
            let world = World::new(&case.blockers, place);
            for &(x, passes) in &case.lanes {
                for side in [-1.0_f32, 1.0] {
                    for step in STEPS {
                        // 2 m before the wall to 2 m beyond it.
                        attempts += 1;
                        let calls = (4.0 / step).round() as usize;
                        let heading = Vec2::new(0.0, -side * step);
                        let run = world.push(world.stand(x, side * 2.0), heading, calls);
                        let outcome = run.map(|path| {
                            let end = world.local(path[path.len() - 1]);
                            (end.y * f64::from(side) < 0.0, end)
                        });
                        if !matches!(outcome, Ok((crossed, _)) if crossed == passes) {
                            wrong.push(format!(
                                "{} at {x} from {side}, {step} m at a time: {outcome:?}, {place:?}",
                                case.name
                            ));
                        }
                    }
                }
            }
        }
        let lanes = |open: bool| {
            let lanes = case.lanes.iter().filter(|(_, passes)| *passes == open);
            lanes.map(|(x, _)| x.to_string()).collect::<Vec<_>>().join(", ")
        };
        let (name, faults) = (case.name, wrong.len() - before);
        println!("| {name} | {} | {} | {attempts} | {faults} |", lanes(true), lanes(false));
    }
    assert!(wrong.is_empty(), "{} wrong outcomes: {wrong:#?}", wrong.len());
}

/// Walks at 4.3 m/s and 60 Hz toward the post of ADR-0002 and toward both gaps beside it, from
/// both sides. `--nocapture` prints the trace.
#[test]
fn a_post_of_five_millimeters_stops_a_body_from_both_sides() {
    let (radius, frame) = (f64::from(BODY.radius), 4.3 / 60.0);
    let world = World::new(&[post(0.0, 0.005)], PLACES[0]);
    println!("| Aim | From | Ends at z | Closest to a solid | Crossed |\n|---|---|---|---|---|");
    let mut crossings = 0;
    for (aim, x) in [("post", 0.0), ("left gap", -0.30125), ("right gap", 0.30125)] {
        for (from, side) in [("south", -1.0_f32), ("north", 1.0)] {
            let start = world.stand(x, side * 2.0);
            let path = world.walk(start, Vec2::new(0.0, -side * frame), 120);
            let path: Vec<_> = path.into_iter().map(|at| world.local(at)).collect();
            let closest = path.iter().map(|p| world.room(*p)).fold(f64::MAX, f64::min);
            let end = path[path.len() - 1].y;
            let crossed = end * f64::from(side) < 0.0;
            crossings += u32::from(crossed || closest < radius - RESIDUAL);
            println!("| {aim} | {from} | {end:.3} | {closest:.4} | {crossed} |");
        }
    }
    assert_eq!(crossings, 0);
}

/// A body that walks into something thin from any direction stops or slides, and then rests.
#[test]
fn a_body_held_back_by_a_post_comes_to_rest() {
    for size in [0.001, 0.005, 0.05] {
        for place in PLACES {
            let world = World::new(&[post(0.0, size)], place);
            for turn in 0..24 {
                let heading = Vec2::from_angle(turn as f32 * std::f32::consts::TAU / 24.0);
                let side = if heading.y < 0.0 { 1.5 } else { -1.5 };
                for step in [0.02, 4.3 / 60.0, 0.5] {
                    // Enough to reach the far end of a wall on the way.
                    let calls = (16.0 / step) as usize;
                    // Off the axis: head on, a body can stay balanced on the post for seconds.
                    let start = world.stand(0.02, side);
                    let path = world.push(start, heading * step, calls);
                    let path = path.unwrap_or_else(|e| panic!("{size}, {turn}, {step}: {e}"));
                    let path: Vec<_> = path.into_iter().map(|at| world.local(at)).collect();
                    let end = path[path.len() - 1];
                    assert!(end.y * f64::from(side) > 0.0, "{size}, {turn}, {step}: {end}");
                    let late = &path[calls * 3 / 4..];
                    let apart = late.iter().map(|p| p.distance(end)).fold(0.0, f64::max);
                    assert!(apart < 0.01, "{size}, {turn}, {step} at {place:?}: still {apart} m");
                }
            }
        }
    }
}

/// Along a sheet of a millimeter, a body keeps its distance and loses no ground.
#[test]
fn a_body_slides_along_a_thin_sheet() {
    let sheet = cuboid([1.0, 1.001], [-3.6, -0.6], [0.0, 2.6]);
    for place in PLACES {
        let world = World::new(std::slice::from_ref(&sheet), place);
        for (x, side) in [(0.4_f32, 1.0_f32), (1.6, -1.0)] {
            for step in [0.01_f32, 4.3 / 60.0, 0.4] {
                // 45° into the sheet, over 2 m along it.
                let heading = Vec2::new(side, 1.0).normalize() * step;
                let calls = (2.0 / heading.y).round() as usize;
                let path = world.push(world.stand(x, -3.3), heading, calls).unwrap();
                let end = world.local(path[calls]);
                let beside = (end.x - 1.0005).abs() - 0.0005;
                assert!((beside - 0.35).abs() < 2.0 * RESIDUAL, "{step}: {end}, {place:?}");
                let expected = -3.3 + f64::from(heading.y) * calls as f64;
                assert!((end.y - expected).abs() < 0.01, "{step}: {end}, {place:?}");
                assert!((end.x > 1.0) == (x > 1.0), "through the sheet");
            }
        }
    }
}

/// A sheet closes the room from wall to wall. Whatever a body tries, it stays on its side.
#[test]
fn nothing_gets_through_a_closed_sheet_of_a_millimeter() {
    let sheet = cuboid([-3.0, 3.0], [-2.0005, -1.9995], [0.0, 2.6]);
    let mut random = Random(3);
    for place in PLACES {
        let world = World::new(std::slice::from_ref(&sheet), place);
        for start in [-3.0, -1.0] {
            let mut at = world.stand(0.0, start);
            for _ in 0..1500 {
                let length = random.between(0.001, 2.0) as f32;
                let heading = Vec2::from_angle(random.between(0.0, 6.3) as f32) * length;
                at = world.push(at, heading, 1).unwrap()[1];
                let z = world.local(at).y;
                assert!((z < -2.0) == (start < -2.0), "{z} from {start}, {place:?}");
            }
        }
    }
}

/// Random walks between rods, sheets and posts that lean, some of them closer than a body.
#[test]
fn random_walks_never_enter_a_thin_solid() {
    let mut random = Random(5);
    for round in 0..40 {
        let place = PLACES[round % PLACES.len()];
        let mut blockers = vec![];
        while blockers.len() < 14 {
            let size = [random.between(0.001, 0.01), random.between(0.001, 0.4)];
            let (x, z) = (random.between(-2.5, 2.5), random.between(-3.5, 3.5));
            let size = if blockers.len() % 2 == 0 { size } else { [size[1], size[0]] };
            let solid = cuboid([x, x + size[0]], [z, z + size[1]], [0.0, 2.6]);
            // Leaves both places where a walk starts free.
            if [-3.0, 3.0].iter().all(|z| distance(&solid.print, DVec2::new(0.0, *z)) > 0.4) {
                blockers.push(solid);
            }
        }
        blockers.push(leaning(random.between(-0.5, 0.0), random.between(0.0, 0.5), 0.004));
        let world = World::new(&blockers, place);
        for start in [-3.0, 3.0] {
            let mut at = world.stand(0.0, start);
            for _ in 0..60 {
                let length = random.between(0.005, 0.8) as f32;
                let heading = Vec2::from_angle(random.between(0.0, 6.3) as f32) * length;
                let path = world.push(at, heading, 10);
                at = path.unwrap_or_else(|e| panic!("{round}, {heading}: {e}, {place:?}"))[10];
            }
        }
    }
}

/// However a movement is divided, a body that meets a post head on stops at the same place.
#[test]
fn a_movement_may_be_divided_in_any_way() {
    let post = cuboid([-0.0025, 0.0025], [-1.0025, -0.9975], [0.0, 2.6]);
    let world = World::new(&[post], PLACES[0]);
    for parts in [1, 2, 7, 30, 250] {
        let step = Vec2::new(0.0, 2.0 / parts as f32);
        let held = world.push(world.stand(0.0, -3.0), step, parts).unwrap()[parts];
        let held = world.local(held).y;
        assert!((-1.3525 - RESIDUAL..=-1.3525 + RESIDUAL).contains(&held), "{parts}: {held}");
        let free = world.push(world.stand(1.0, -3.0), step, parts).unwrap()[parts];
        assert!((world.local(free).y + 1.0).abs() < 1e-4, "{parts}");
    }
}

/// S2 answers for the doorway only. A screen beyond it closes the way all the same.
#[test]
fn a_wide_doorway_does_not_promise_a_way_through() {
    let screen = cuboid([-3.0, 3.0], [0.9, 0.901], [0.0, 2.6]);
    let world = World::new(&[screen], PLACES[0]);
    assert!(world.openings().iter().all(|o| (o.width - 1.2).abs() < 1e-5));
    let path = world.push(world.stand(0.0, -2.0), Vec2::new(0.0, 0.07), 80).unwrap();
    assert!((world.local(path[80]).y - 0.55).abs() < RESIDUAL);
}

/// On a slope the height of the body follows the floor, and so does what stops it.
#[test]
fn a_thin_post_blocks_a_flight_at_the_height_of_the_steps() {
    let mut plan = WalkPlan::default();
    plan.add(Surface::ramp("flight", Vec3::new(0.0, 0.0, 0.0), Vec3::new(6.0, 3.6, 0.0), 1.2));
    let map = plan.build().unwrap();
    let floor = &map.surfaces()[0];
    // At the middle, the floor is at 1.8 m.
    let through = |low: f32, high: f32| {
        let size = Vec2::splat(0.005);
        let post = OrientedBox::upright(Vec2::new(3.0, 0.0), size, low, high, 0.0);
        let mut solids = SolidIndex::default();
        solids.insert(PartId::from_name("post"), post);
        [0.5, 5.5].map(|x: f32| {
            let mut at = Footing { surface: floor.id, position: floor.at(Vec2::new(x, 0.0)) };
            for _ in 0..90 {
                let step = Vec2::new((3.0 - x).signum() * 0.07, 0.0);
                at = walk(&map, &solids, &BODY, at, step).footing;
            }
            (at.position.x - 3.0) * (x - 3.0) < 0.0
        })
    };
    assert_eq!(through(1.8, 5.0), [false; 2]);
    assert_eq!(through(0.0, 1.9), [true; 2], "lower than the step all the way");
    assert_eq!(through(4.0, 5.0), [true; 2], "over the head all the way");
}

/// Contact is not an obstacle. The controller leaves up to 2 mm of overlap, so that is also how
/// much narrower than the body an opening may be. Half a millimeter on either side decides.
#[test]
fn an_opening_may_be_narrower_than_the_body_by_the_residual_and_no_more() {
    for (gap, passes) in [(0.6975, false), (0.6985, true), (0.70, true)] {
        for place in PLACES {
            let world = World::new(&lined(gap), place);
            for x in [0.0_f32, 0.02, 0.2] {
                for step in STEPS {
                    let calls = (4.0 / step).round() as usize;
                    let path = world.push(world.stand(x, -2.0), Vec2::new(0.0, step), calls);
                    let end = world.local(path.unwrap()[calls]);
                    assert_eq!(end.y > 0.0, passes, "{gap} at {x}, {step}: {end}, {place:?}");
                }
            }
        }
    }
}
