//! Areas in plan of the slices of boxes, against areas worked out in `f64` without any hull, then
//! what the checks that measure those areas make of them.

use std::f64::consts::{FRAC_PI_2, FRAC_PI_4, PI};

use glam::{DQuat, DVec2, DVec3, Quat, Vec2, Vec3, Vec3Swizzles};
use strate_core::contract::{Misfit, Purpose, Reserve, measure, misfits};
use strate_core::geometry::{Bounds, ConvexPolygon, OrientedBox};
use strate_core::structure::{Era, Hold, Part, Role, Structure, contact_hold};
use strate_core::surface::WalkPlan;

const STEP: f64 = f32::EPSILON as f64;
/// A bar, and how wide it is.
const LENGTH: f64 = 4.0;
const WIDTH: f64 = 1.2;

/// The same box turned around the vertical through the origin, then moved.
fn placed(shape: &OrientedBox, yaw: f64, at: Vec3) -> OrientedBox {
    let turn = Quat::from_rotation_y(yaw as f32);
    OrientedBox {
        center: turn * shape.center + at,
        rotation: turn * shape.rotation,
        half: shape.half,
    }
}

fn area(shape: &OrientedBox, [low, high]: [f32; 2]) -> f64 {
    shape.footprint_between(low, high).map_or(0.0, |p| f64::from(p.area()))
}

/// Every eighth of a turn, where corners are aligned with an axis or a diagonal, and others.
fn yaws() -> impl Iterator<Item = f64> {
    let eighths = (0..8).map(|i| f64::from(i) * FRAC_PI_4);
    eighths.chain([1e-7, 1e-4, FRAC_PI_2 + 1e-6, 0.3, 1.1, -2.9])
}

#[test]
fn a_quarter_turn_keeps_every_corner_of_a_slice() {
    // A bar that rises through the head of a body at 1.80 m.
    let (a, b) = (Vec3::new(-0.6, 1.82, 0.0), Vec3::new(0.6, 1.88, 0.0));
    let bar = OrientedBox::beam(a, b, 0.10, 0.10);
    for quarter in 0..4 {
        let shape = placed(&bar, f64::from(quarter) * FRAC_PI_2, Vec3::ZERO);
        let found = area(&shape, [0.35, 1.80]);
        // From -0.599 to 0.00125 m along the bar, over its width.
        assert!((found - 0.060_025).abs() < 1e-5, "{quarter} quarter turns: {found}");
    }
}

/// Extent along a bar of what lies between two heights. In its vertical plane the bar is a
/// rectangle, so this is the extent of its corners in the band and of its sides at both levels.
fn run([length, thickness]: [f64; 2], slope: f64, [low, high]: [f64; 2]) -> Option<[f64; 2]> {
    let (sin, cos) = (slope / slope.hypot(1.0), 1.0 / slope.hypot(1.0));
    let around = [[-0.5, -0.5], [0.5, -0.5], [0.5, 0.5], [-0.5, 0.5]].map(|[i, j]| {
        let (x, y) = (i * length, j * thickness);
        DVec2::new(x * cos - y * sin, x * sin + y * cos)
    });
    let corners = around.iter().filter(|p| (low..=high).contains(&p.y)).map(|p| p.x);
    let mut along: Vec<f64> = corners.collect();
    for i in 0..4 {
        let (a, b) = (around[i], around[(i + 1) % 4]);
        let crossed = [low, high].into_iter().filter(|y| (a.y - y) * (b.y - y) < 0.0);
        along.extend(crossed.map(|y| a.x + (b.x - a.x) * (y - a.y) / (b.y - a.y)));
    }
    let from = along.iter().copied().reduce(f64::min)?;
    Some([from, along.into_iter().fold(from, f64::max)])
}

/// A bar between two heights covers a rectangle, whatever its slope, thickness, direction and
/// place. Its area has to be found, and four corners, without any that rounding makes.
#[test]
fn a_slice_of_a_bar_is_a_rectangle_everywhere() {
    let places =
        [[0.0, 0.0, 0.0], [12.3, 4.7, -33.1], [-61.7, -17.4, 88.2], [900.0, 120.0, -700.0]];
    let mut checked = 0;
    let mut check = |slope: f64, thickness: f64, yaw: f64, at: Vec3, [middle, half]: [f64; 2]| {
        let end = (DVec3::new(1.0, slope, 0.0).normalize() * LENGTH * 0.5).as_vec3();
        let bar = OrientedBox::beam(-end, end, WIDTH as f32, thickness as f32);
        let base = f64::from(at.y);
        let level = base + middle * f64::from(bar.bounds().max.y);
        let band = [(level - half) as f32, (level + half) as f32];
        let ends = run([LENGTH, thickness], slope, band.map(|y| f64::from(y) - base));
        let Some([from, to]) = ends.filter(|[from, to]| to - from > 1e-3) else { return };

        // A height is off by this, and moves both ends of a slice by that much per slope.
        let up = 1e-6 + base.abs() * STEP;
        let aside = 1e-6 + f64::from(at.abs().max_element()) * STEP;
        let slack = 2.0 * WIDTH * up * (1.0 + 1.0 / slope.min(1.0)) + 12.0 * aside;
        let polygon = placed(&bar, yaw, at).footprint_between(band[0], band[1]).unwrap();
        let (found, expected) = (f64::from(polygon.area()), WIDTH * (to - from));
        let case = format!("slope {slope}, {thickness} thick, yaw {yaw}, {at}, {band:?}");
        assert!((found - expected).abs() < slack, "{case}: {found}, not {expected}");
        assert_eq!(polygon.points().len(), 4, "{case}: {polygon:?}");
        checked += 1;
    };
    for slope in [0.0005, 0.0012, 0.002, 0.01, 0.05, 0.3, 0.57, 1.0, 3.0] {
        for thickness in [0.01, 0.05, 0.2, 0.4] {
            for yaw in yaws() {
                for at in places.map(Vec3::from) {
                    for middle in [-0.9, -0.5, -0.1, 0.0, 0.3, 0.8] {
                        for half in [0.001, 0.02, 0.4, 50.0] {
                            check(slope, thickness, yaw, at, [middle, half]);
                        }
                    }
                }
            }
        }
    }
    assert!(checked > 30_000, "{checked}");
}

/// The part of a closed outline in space where `beyond` is not negative.
fn keep(points: &[DVec3], beyond: impl Fn(DVec3) -> f64) -> Vec<DVec3> {
    let mut out = Vec::new();
    for (i, &a) in points.iter().enumerate() {
        let b = points[(i + 1) % points.len()];
        let (da, db) = (beyond(a), beyond(b));
        if da >= 0.0 {
            out.push(a);
        }
        if da * db < 0.0 {
            out.push(a.lerp(b, da / (da - db)));
        }
    }
    out
}

/// Area in plan of the part of a box between two heights. A solid covers its outline once with
/// the faces that look up. Here those are parts of the faces of the box, and the section at the
/// upper height. Nothing is sorted, and no hull is built.
fn shadow(half: DVec3, turn: DQuat, [low, high]: [f64; 2]) -> f64 {
    let mut out = 0.0;
    for axis in 0..3 {
        for side in [-1.0, 1.0] {
            // Every face turns the same way, seen from outside.
            let face = [[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]].map(|[u, v]| {
                let mut at = [side; 3];
                (at[(axis + 1) % 3], at[(axis + 2) % 3]) = (u * side, v);
                turn * (half * DVec3::from(at))
            });
            let band = keep(&keep(&face, |p| high - p.y), |p| p.y - low);
            let twice = |i: usize| band[i].zx().perp_dot(band[(i + 1) % band.len()].zx());
            out += (0..band.len()).map(twice).sum::<f64>().max(0.0) * 0.5;
            // One side of the section, with the solid always on the same hand.
            let cuts: Vec<DVec2> = (0..4)
                .map(|i| (face[i], face[(i + 1) % 4]))
                .filter(|(a, b)| (a.y - high) * (b.y - high) < 0.0)
                .map(|(a, b)| a.lerp(b, (high - a.y) / (b.y - a.y)).zx())
                .collect();
            if let [p, q] = cuts[..] {
                let outward = (face[1] - face[0]).cross(face[2] - face[1]).zx();
                out -= (q - p).perp_dot(outward).signum() * p.perp_dot(q) * 0.5;
            }
        }
    }
    out
}

#[test]
fn the_reference_areas_are_right_on_known_solids() {
    let whole = [-9.0, 9.0];
    let half = DVec3::new(0.6, 0.05, 0.05);
    assert!((shadow(half, DQuat::IDENTITY, whole) - 0.12).abs() < 1e-12);
    assert!((shadow(half, DQuat::IDENTITY, [-0.01, 0.02]) - 0.12).abs() < 1e-12);
    // A unit cube that stands on a corner covers a hexagon, and its middle is a smaller one.
    let diagonal = DQuat::from_rotation_arc(DVec3::ONE.normalize(), DVec3::Y);
    let cube = DVec3::splat(0.5);
    assert!((shadow(cube, diagonal, whole) - 3.0_f64.sqrt()).abs() < 1e-12);
    let middle = shadow(cube, diagonal, [-1e-9, 1e-9]);
    assert!((middle - 0.75 * 3.0_f64.sqrt()).abs() < 1e-6, "{middle}");
}

/// The same numbers on every machine.
struct Random(u64);

impl Random {
    fn between(&mut self, low: f64, high: f64) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        low + (high - low) * (self.0 >> 11) as f64 / (1_u64 << 53) as f64
    }
}

/// Boxes of any proportions, leaning by anything from a rounding error to their side, half of them
/// in directions that align their corners.
#[test]
fn any_slice_has_the_area_that_the_faces_of_the_solid_cover() {
    let mut random = Random(23);
    let (mut cut, mut aligned) = (0, 0);
    for round in 0..60_000 {
        let mut size = || 10.0_f64.powf(random.between(-2.0, 1.0)) * 0.5;
        let half = DVec3::new(size(), size(), size()).as_vec3();
        let lean = 10.0_f64.powf(random.between(-8.0, 0.2));
        let snaps = round % 2 == 0;
        let snap = |v: f64, to: f64| if snaps { (v / to).round() * to } else { v };
        let toward = snap(random.between(-PI, PI), FRAC_PI_2);
        let yaw = snap(random.between(-PI, PI), FRAC_PI_4);
        let tilt = DQuat::from_axis_angle(DVec3::new(toward.cos(), 0.0, toward.sin()), lean);
        let rotation = (DQuat::from_rotation_y(yaw) * tilt).as_quat();
        let far = [0.0, 30.0, 300.0][round % 3];
        let mut side = || random.between(-far, far);
        let center = DVec3::new(side(), side() * 0.1, side()).as_vec3();
        let solid = OrientedBox { center, half, rotation };
        let (bounds, at) = (solid.bounds(), f64::from(center.y));
        let level = random.between(bounds.min.y.into(), bounds.max.y.into());
        let depth = [0.001, 0.02, random.between(0.0, 3.0)][round / 6 % 3];
        let band = [(level - depth) as f32, (level + depth) as f32];

        let found = area(&solid, band);
        let (half, turn) = (half.as_dvec3(), rotation.as_dquat().normalize());
        // Rounding moves the heights by this much.
        let up = STEP * (2.0 * at.abs() + 8.0 * half.length());
        let within = |by: f64| {
            let [low, high] = [f64::from(band[0]) - at - by, f64::from(band[1]) - at + by];
            if low < high { shadow(half, turn, [low, high]) } else { 0.0 }
        };
        let (most, least) = (within(up), within(-up));
        // It moves the outline too. A polygon under 1 cm² may be refused.
        let aside = STEP * (2.0 * f64::from(center.abs().max_element()) + 8.0 * half.length());
        let slack = 8.0 * half.length() * aside + if found == 0.0 { 1e-4 } else { 2e-6 };
        assert!(
            found <= most + slack && found >= least - slack,
            "{round}: {found}, not {least} to {most}, {solid:?} {band:?}"
        );
        if most < 0.99 * shadow(half, turn, [-1e6, 1e6]) {
            cut += 1;
            aligned += usize::from(snaps);
        }
    }
    assert!(cut > 10_000 && aligned > 5_000, "hardly anything was cut: {cut} {aligned}");
}

/// A floor of 10 m out of level by 1.2 mm per meter. Its top is 6 mm lower at one end than in the
/// middle, so a plan drawn there shows part of it.
#[test]
fn a_floor_that_hardly_leans_is_still_cut() {
    let slope = 0.0012;
    let end = Vec3::new(5.0, slope * 5.0, 0.0);
    let floor = OrientedBox::beam(-end, end, 4.0, 0.3);
    assert!(floor.is_upright(), "close enough to draw it as such");
    for quarter in 0..4 {
        let floor = placed(&floor, f64::from(quarter) * FRAC_PI_2, Vec3::ZERO);
        // The top is at 0.149 m where x = -0.83, and higher from there to the end at 5 m.
        let found = area(&floor, [0.149, 0.151]);
        assert!((found - 4.0 * (5.0 + 0.001 / 0.0012)).abs() < 2e-2, "{quarter}: {found}");
        assert!((area(&floor, [-1.0, 1.0]) - 40.0).abs() < 2e-3, "whole");
    }
}

/// A square room of 6 m around a place.
fn room(yaw: f64, at: Vec3) -> Reserve {
    let turn = DQuat::from_rotation_y(yaw);
    let corners = [[-3.0, -3.0], [3.0, -3.0], [3.0, 3.0], [-3.0, 3.0]]
        .map(|[x, z]| (turn * DVec3::new(x, 0.0, z)).as_vec3().xz() + at.xz());
    Reserve {
        name: "room".into(),
        owner: None,
        purpose: Purpose::Interior,
        outline: ConvexPolygon::new(corners.to_vec()).unwrap(),
        base: at.y,
        height: 2.5,
        admits: vec![],
    }
}

fn solid(name: &str, role: Role, shape: OrientedBox) -> Part {
    Part::new(name, "house", Era(0), role, shape)
}

/// Four plates of 0.20 m around the middle of a room, apart by a seam along both axes. They reach
/// half a meter past the walls, and their tops are level with the floor in the middle.
fn plates(seam: f32, slope: f32, yaw: f64, at: Vec3) -> Structure {
    let (near, far) = (seam * 0.5, 3.5);
    let end = Vec3::new(1.0, slope, 0.0) * (far - near) * 0.5;
    let plate = |(i, [x, z]): (usize, [f32; 2])| {
        let middle = Vec3::new(x, 0.0, z) * (near + far) * 0.5 - Vec3::Y * 0.1;
        let shape = OrientedBox::beam(middle - end, middle + end, far - near, 0.2);
        solid(&format!("plate/{i}"), Role::Slab, placed(&shape, yaw, at))
    };
    let quarters = [[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]];
    Structure::new(quarters.into_iter().enumerate().map(plate)).unwrap()
}

/// The plates lean by nothing, by a rounding error, or by enough to drain. What a seam leaves open
/// does not depend on it.
#[test]
fn s1_closes_a_seam_of_15_mm_and_reports_one_of_25_between_plates_that_lean() {
    let map = WalkPlan::default().build().unwrap();
    // Two seams that cross.
    let open = 2.0 * 6.0 * 0.025 - 0.025 * 0.025;
    for slope in [0.0, 1e-7, 1e-6, 1e-4, 0.002] {
        for yaw in yaws() {
            for at in [Vec3::ZERO, Vec3::new(41.0, 7.0, -23.0)] {
                let faults = |seam: f32| {
                    let structure = plates(seam, slope, yaw, at);
                    misfits(&[], &[room(yaw, at)], &structure, &map, 2.6)
                };
                let case = format!("slope {slope}, yaw {yaw}, {at}");
                // Where two seams cross, the corners of the plates are farther apart than the seam.
                assert_eq!([faults(0.015), faults(0.019)], [[], []], "{case}");
                let found = faults(0.025);
                let reported = |f: &Misfit| matches!(f, Misfit::NoFloor { area, .. } if (area - open).abs() < 2e-3);
                assert!(found.len() == 1 && reported(&found[0]), "{case}: {found:?}");
            }
        }
    }
}

/// A ramp rises through a room. At the height where S1 looks, it takes a strip of the floor.
#[test]
fn s1_deducts_the_same_area_whichever_way_a_ramp_runs() {
    let floor = OrientedBox::upright(Vec2::ZERO, Vec2::splat(7.0), -0.2, 0.0, 0.0);
    for slope in [0.06, 0.2, 0.5] {
        let end = Vec3::new(1.0, slope, 0.0).normalize() * LENGTH as f32 * 0.5;
        let middle = Vec3::Y * 0.1;
        let ramp = OrientedBox::beam(middle - end, middle + end, WIDTH as f32, 0.05);
        let [from, to] = run([LENGTH, 0.05], slope.into(), [-0.001, 0.001]).unwrap();
        let expected = 36.0 - WIDTH * (to - from);
        for yaw in yaws() {
            let parts = [("floor", Role::Slab, &floor), ("ramp", Role::Deck, &ramp)];
            let parts = parts.map(|(name, role, s)| solid(name, role, placed(s, yaw, Vec3::ZERO)));
            let found = measure(&Structure::new(parts).unwrap(), &room(yaw, Vec3::ZERO));
            let usable = f64::from(found.usable);
            assert!((usable - expected).abs() < 1e-3, "{slope} {yaw}: {usable}, not {expected}");
        }
    }
}

/// A flight of 4 m with a wall at one end or along its side, or over a slab. Built in each of four
/// directions, every box stays aligned with the axes, and the same halves are held.
#[test]
fn a_support_holds_the_same_halves_in_every_direction() {
    let both = Hold { low: true, high: true };
    let (low, high) = (Hold { high: false, ..both }, Hold { low: false, ..both });
    let turned = |v: Vec3, quarter: i32| match quarter {
        0 => v,
        1 => Vec3::new(v.z, v.y, -v.x),
        2 => Vec3::new(-v.x, v.y, -v.z),
        _ => Vec3::new(-v.z, v.y, v.x),
    };
    // Walls that reach the corner of the flight closest to them.
    let heights = [0.2, 0.3, 0.5];
    for (slope, height) in (2..=12).flat_map(|i| heights.map(|h| (i as f32 * 0.1, h))) {
        let end = Vec3::new(1.0, slope, 0.0).normalize() * LENGTH as f32 * 0.5;
        let Vec3 { x, y, z } = OrientedBox::beam(-end, end, WIDTH as f32, 0.2).bounds().max;
        let cases = [
            ("wall at the foot", [[-x - 0.4, -y, -1.0], [-x, height - y, 1.0]], low),
            ("wall at the head", [[x, y - height, -1.0], [x + 0.4, y, 1.0]], high),
            ("wall along the side", [[-x, -y, z], [x, y, z + 0.4]], both),
            ("slab under the lower third", [[-x, -9.0, -1.0], [-x / 3.0, 0.0, 1.0]], both),
            ("slab out of reach", [[-0.5, -9.0, -1.0], [0.5, -y - 0.1, 1.0]], Hold::default()),
        ];
        for (name, support, expected) in cases {
            for (quarter, at) in (0..4).flat_map(|q| [(q, Vec3::ZERO), (q, Vec3::splat(25.9))]) {
                let place = |v: Vec3| turned(v, quarter) + at;
                let flight = OrientedBox::beam(place(-end), place(end), WIDTH as f32, 0.2);
                let [from, to] = support.map(|v| place(Vec3::from(v)));
                let support = OrientedBox::from_bounds(Bounds::new(from, to));
                let [flight, support] = [("flight", flight), ("support", support)]
                    .map(|(n, s)| solid(n, Role::Deck, s));
                let case = format!("slope {slope}, {height} high, {quarter} quarter turns, {at}");
                assert_eq!(contact_hold(&flight, &support), expected, "{name}, {case}");
            }
        }
    }
}
