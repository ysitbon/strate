//! S2 against widths worked out by hand.

use glam::{Quat, Vec2, Vec3};
use strate_core::contract::{Doorway, Entrance, entrance_fault};
use strate_core::geometry::OrientedBox;

use crate::cases::{cases, lined};
use crate::scene::{BODY, Blocker, LINTEL, PLACES, Random, WIDTH, World, cuboid, post};

/// `--nocapture` prints the table.
#[test]
fn the_widest_free_stretch_is_measured_whatever_stands_in_it() {
    let mut wrong = Vec::new();
    println!(
        "| In the doorway | Expected | Measured | Largest error within 100 m |\n|---|---|---|---|"
    );
    for case in cases() {
        let (mut measured, mut largest) = ([0.0; 2], 0.0_f64);
        for place in PLACES {
            let found = World::new(&case.blockers, place).openings().map(|o| f64::from(o.width));
            let error = (found[0] - case.width[0]).abs().max((found[1] - case.width[1]).abs());
            if error > f64::from(place.rounding()) {
                wrong.push(format!("{}: {found:?}, not {:?}, {place:?}", case.name, case.width));
            }
            if place.at.length() < 100.0 && error >= largest {
                (measured, largest) = (found, error);
            }
        }
        let both = |w: [f64; 2]| match w {
            [a, b] if (a - b).abs() < 1e-4 => format!("{a:.4}"),
            [a, b] => format!("{a:.4} and {b:.4}"),
        };
        let (expected, measured) = (both(case.width), both(measured));
        println!("| {} | {expected} | {measured} | {largest:.6} |", case.name);
    }
    assert!(wrong.is_empty(), "{} wrong widths: {wrong:#?}", wrong.len());
}

/// The same post, whichever way it was authored. Each used to meet a cutoff of its own.
#[test]
fn a_post_is_measured_alike_from_any_constructor() {
    for size in [0.001_f32, 0.003, 0.005, 0.0099, 0.0101, 0.05] {
        let (foot, head) = (Vec3::ZERO, Vec3::Y * LINTEL);
        let side = Vec2::splat(size);
        for shape in [
            OrientedBox::upright(Vec2::ZERO, side, 0.0, LINTEL, 0.0),
            OrientedBox::beam(foot, head, size, size),
            OrientedBox::beam(head, foot, size, size),
        ] {
            let post = Blocker { shape, print: vec![] };
            for place in PLACES {
                let [south, north] = World::new(std::slice::from_ref(&post), place).openings();
                let expected = (WIDTH - size) * 0.5;
                let error = (south.width - expected).abs().max((north.width - expected).abs());
                assert!(error <= place.rounding(), "{size}, {shape:?}, {place:?}: {south:?}");
            }
        }
    }
}

/// A post of 2.60 m that is 3.1 mm out of plumb used to be taken for an upright one.
#[test]
fn a_thin_post_slightly_out_of_plumb_is_as_wide_as_it_leans() {
    let (foot, head) = (-0.1, -0.1 + 0.0012 * f64::from(LINTEL));
    let mut shape = post(foot, 0.001).shape;
    // A small turn around the middle of the post.
    shape.center.x = ((foot + head) * 0.5) as f32;
    shape.rotation = Quat::from_rotation_z(-0.0012);
    let outline = shape.outline_between(0.0, LINTEL).unwrap();
    let (from, to) = outline.span(Vec2::X, Vec2::ZERO);
    assert!((f64::from(to - from) - (0.001 + head - foot)).abs() < 1e-5, "{}", to - from);
    let found = World::new(&[Blocker { shape, print: vec![] }], PLACES[0]).openings()[0];
    // Free from its east side at the height of the head to the east jamb.
    let expected = 0.6 - (foot + 0.0012 * f64::from(BODY.height) + 0.0005);
    assert!((f64::from(found.width) - expected).abs() < 1e-5, "{found:?}, not {expected}");
}

/// Up to six turned posts at random. Their extents along the threshold follow from a sine and a
/// cosine, and the free stretches from sorting them.
#[test]
fn any_number_of_turned_posts_leaves_the_widest_gap() {
    let mut random = Random(11);
    for round in 0..600 {
        let place = PLACES[round % PLACES.len()];
        let count = 1 + round % 6;
        let (mut posts, mut taken) = (Vec::new(), Vec::new());
        for _ in 0..count {
            let size = [random.between(0.001, 0.02), random.between(0.001, 0.15)];
            let (x, yaw) = (random.between(-0.62, 0.62), random.between(0.0, 3.1));
            let (sin, cos) = yaw.sin_cos();
            let half = (size[0] * cos.abs() + size[1] * sin.abs()) * 0.5;
            taken.push((x - half, x + half));
            let shape = OrientedBox::upright(
                Vec2::new(x as f32, random.between(-0.1, 0.1) as f32),
                Vec2::new(size[0] as f32, size[1] as f32),
                0.0,
                LINTEL,
                yaw as f32,
            );
            posts.push(Blocker { shape, print: vec![] });
        }
        taken.sort_by(|a, b| a.0.total_cmp(&b.0));
        let (mut cursor, mut expected) = (-0.6, 0.0_f64);
        for (from, to) in taken.into_iter().chain([(0.6, 0.6)]) {
            expected = expected.max(from.min(0.6) - cursor);
            cursor = cursor.max(to);
        }
        for found in World::new(&posts, place).openings() {
            let error = (f64::from(found.width) - expected).abs();
            assert!(error <= f64::from(place.rounding()), "{round}: {found:?}, not {expected}");
        }
    }
}

/// The height is measured over the free stretch, down to the thinnest plate.
#[test]
fn the_free_height_stops_at_a_thin_plate_over_the_way() {
    let height = |blockers: &[Blocker]| World::new(blockers, PLACES[0]).openings()[0].height;
    let plate = |x: [f64; 2]| cuboid(x, [-0.1, 0.1], [2.0, 2.001]);
    assert!((height(&[]) - LINTEL).abs() < 1e-5);
    assert!((height(&[plate([-0.6, 0.6])]) - 2.0).abs() < 1e-5);
    assert!((height(&[plate([0.5, 0.501])]) - 2.0).abs() < 1e-5, "even over one corner");
    // The stretch to the left of the post is the widest. The plate hangs over the other one.
    assert!((height(&[post(0.1, 0.005), plate([0.15, 0.6])]) - LINTEL).abs() < 1e-5);
    // A gap of 5 mm is still a gap, with a height of its own.
    let sides = [[-0.6, -0.0025], [0.0025, 0.6]].map(|x| cuboid(x, [-0.1, 0.1], [0.0, 2.6]));
    let found = World::new(&sides, PLACES[0]).openings()[0];
    assert!((found.width - 0.005).abs() < 1e-5 && (found.height - LINTEL).abs() < 1e-5);
}

/// An entrance needs the width that it asks for. Only a millimeter is taken for rounding.
#[test]
fn an_entrance_narrower_than_required_is_obstructed() {
    let accepted = |gap: f64| {
        let world = World::new(&lined(gap), PLACES[3]);
        let between = ["south".into(), "door".into()];
        let required = Doorway { width: 2.0 * BODY.radius, height: BODY.height };
        let door = Entrance { name: "door".into(), owner: "house".into(), between, required };
        let start = world.stand(0.0, -2.0).surface;
        entrance_fault(&world.structure, &world.map, &door, start, BODY.step).is_none()
    };
    assert_eq!([0.69, 0.698, 0.70, 0.71].map(accepted), [false, false, true, true]);
}
