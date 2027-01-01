//! The walk itself: where it goes, how it falls, and why it turns.
//!
//! - The street leaves the courtyard arch between the south block and a house that is older than
//!   the street. Its corner pushes the street west.
//! - The lane keeps to the rim of the Sink. It gives way to a pier of the viaduct, then goes down
//!   with the drain that it covers.
//! - The passage goes under the tannery, and around one of its piers.
//! - The court climbs between the rim houses and the hill. The viaduct stands in the middle, so
//!   a ramp passes behind the pier and steps in front of it.
//! - A gate through the mill leads behind it and up to its roof. The old flume crosses the Sink
//!   from there, and keeps the direction it had before the streets.
//! - The service stair comes down around the next pier. The conduit that fed the tannery joins
//!   its foot to the passage.

use crate::site::Span;
use crate::ways::{Edging, Way, Ways};
use glam::Vec3;
use strate_core::surface::Surface;

use super::levels::{
    ARCH, BEND, CLIMB, CONDUIT, CORNER, GULLY, LIP, LOWER_COURT, MOUTH, NARROWS, NICHE, PIER, REST,
    ROCK, ROOF, SERVICE, SILL, UPPER_COURT,
};
use crate::scale::court;

/// The shortcut, and the threshold that closes it at its upper end.
pub const GATE: &str = "gate/conduit";

pub fn lay_out(ways: &mut Ways) {
    street(ways);
    lane(ways);
    passage(ways);
    terraces(ways);
    climb(ways);
    roofs(ways);
    service(ways);
    conduit(ways);
}

/// A corner of a street: plan position, then elevation.
type Corner = ([f32; 2], f32);

/// A stretch of street on the ground, given by its corners.
fn stretch<'a>(ways: &'a mut Ways, name: &str, corners: &[Corner]) -> &'a mut Way {
    let corners: Vec<Vec3> = corners.iter().map(|&([x, z], y)| Vec3::new(x, y, z)).collect();
    let surface = Surface::sloped(name, &corners)
        .unwrap_or_else(|| panic!("`{name}` is not flat, or not convex"));
    ways.surface(surface, Edging::Parapet, 0.5);
    grounded(ways)
}

/// A level stretch of any outline.
fn level<'a>(ways: &'a mut Ways, name: &str, y: f32, plan: &[[f32; 2]]) -> &'a mut Way {
    let corners: Vec<Corner> = plan.iter().map(|&p| (p, y)).collect();
    stretch(ways, name, &corners)
}

/// A level rectangle.
fn landing<'a>(ways: &'a mut Ways, name: &str, x: Span, z: Span, y: f32) -> &'a mut Way {
    ways.plate(name, x, z, y, Edging::Parapet);
    grounded(ways)
}

/// A straight run along `x` or `z`, from its first elevation to its second one.
fn run<'a>(ways: &'a mut Ways, name: &str, x: Span, z: Span, along: Along) -> &'a mut Way {
    let corners = match along {
        Along::X(from, to) => {
            [([x[0], z[0]], from), ([x[1], z[0]], to), ([x[1], z[1]], to), ([x[0], z[1]], from)]
        }
        Along::Z(from, to) => {
            [([x[0], z[0]], from), ([x[1], z[0]], from), ([x[1], z[1]], to), ([x[0], z[1]], to)]
        }
    };
    stretch(ways, name, &corners)
}

enum Along {
    X(f32, f32),
    Z(f32, f32),
}
use Along::{X, Z};

fn grounded(ways: &mut Ways) -> &mut Way {
    let way = ways.ways.last_mut().expect("just added");
    way.ground = Some(ROCK);
    way
}

/// A stretch that turns while it falls. It is warped, so it is made of two halves that meet
/// along the diagonal from `from[0]` to `to[1]`.
fn turning(
    ways: &mut Ways,
    name: &str,
    from: ([[f32; 2]; 2], f32),
    to: ([[f32; 2]; 2], f32),
) -> [String; 2] {
    let halves = ["a", "b"].map(|half| format!("{name}/{half}"));
    let ([p, q], high) = from;
    let ([r, s], low) = to;
    stretch(ways, &halves[0], &[(p, high), (q, high), (s, low)]);
    stretch(ways, &halves[1], &[(p, high), (s, low), (r, low)]);
    ways.plan.link(&halves[0], &halves[1]);
    halves
}

fn street(ways: &mut Ways) {
    ways.plate("street/arch", court::ARCH, [-60.0, -48.0], ARCH, Edging::Parapet).clear = 3.4;
    grounded(ways);
    let corner = [[-9.6, -67.4], [-4.2, -65.6]];
    let head =
        turning(ways, "street/head", ([[-9.0, -60.0], [-5.0, -60.0]], ARCH), (corner, CORNER));
    let rest = [[-10.4, -72.0], [-6.6, -72.0]];
    let squeeze = turning(ways, "street/squeeze", (corner, CORNER), (rest, REST));
    landing(ways, "street/rest", [-10.4, -6.6], [-74.6, -72.0], REST);
    run(ways, "street/steps", [-10.4, -6.6], [-75.92, -74.6], Z(BEND, REST));
    let bend = [[-10.4, -75.92], [-6.6, -75.92], [-5.4, -79.0], [-6.6, -82.4], [-10.4, -82.4]];
    level(ways, "street/bend", BEND, &bend);
    for [a, b] in [
        ["court/arch", "street/arch"],
        ["street/arch", &head[0]],
        // The far edge of a turn belongs to its second half, the near one to its first.
        [&head[1], &squeeze[0]],
        [&squeeze[1], "street/rest"],
        ["street/rest", "street/steps"],
        ["street/steps", "street/bend"],
    ] {
        ways.plan.link(a, b);
    }
}

fn lane(ways: &mut Ways) {
    let corners = [
        ([-10.4, -78.0], BEND),
        ([-10.4, -82.4], BEND),
        ([-13.4, -82.6], NARROWS),
        ([-13.4, -79.85], NARROWS),
    ];
    stretch(ways, "lane/head", &corners);
    let corners = [
        ([-13.4, -79.85], NARROWS),
        ([-13.4, -82.6], NARROWS),
        ([-22.6, -82.7], SILL),
        ([-22.6, -79.85], SILL),
    ];
    stretch(ways, "lane/narrow", &corners);
    landing(ways, "lane/sill", [-25.0, -22.6], [-82.7, -79.6], SILL);
    run(ways, "lane/steps", [-27.04, -25.0], [-82.7, -79.6], X(GULLY, SILL));
    let gully = [[-27.04, -79.6], [-27.04, -82.7], [-29.3, -83.0], [-29.3, -79.2]];
    level(ways, "lane/gully", GULLY, &gully);
    let near = [[-29.3, -83.0], [-29.3, -79.2]];
    let far = [[-35.2, -84.0], [-34.6, -78.8]];
    let turn = turning(ways, "lane/turn", (near, GULLY), (far, MOUTH));
    for [a, b] in [
        ["street/bend", "lane/head"],
        ["lane/head", "lane/narrow"],
        ["lane/narrow", "lane/sill"],
        ["lane/sill", "lane/steps"],
        ["lane/steps", "lane/gully"],
        ["lane/gully", &turn[0]],
        [&turn[1], "passage/mouth"],
    ] {
        ways.plan.link(a, b);
    }
}

fn passage(ways: &mut Ways) {
    let mouth = [[-34.6, -78.8], [-40.6, -78.8], [-40.6, -84.0], [-35.2, -84.0]];
    level(ways, "passage/mouth", MOUTH, &mouth);
    run(ways, "passage/south", [-40.4, -37.4], [-89.0, -84.0], Z(PIER, MOUTH));
    let jog = [
        ([-40.4, -89.0], PIER),
        ([-37.4, -89.0], PIER),
        ([-35.8, -92.6], NICHE),
        ([-38.6, -92.6], NICHE),
    ];
    stretch(ways, "passage/jog", &jog);
    landing(ways, "passage/niche", [-38.6, -35.8], [-95.2, -92.6], NICHE);
    run(ways, "passage/steps", [-38.6, -35.9], [-97.3, -95.2], Z(LIP, NICHE));
    let lip = [[-39.0, -97.3], [-35.4, -97.3], [-35.4, -101.2], [-38.2, -101.6]];
    level(ways, "passage/lip", LIP, &lip);
    chain(
        ways,
        &["passage/mouth", "passage/south", "passage/jog", "passage/niche", "passage/steps"],
    );
    chain(ways, &["passage/steps", "passage/lip"]);
}

fn terraces(ways: &mut Ways) {
    run(ways, "court/ascent", [-35.4, -32.9], [-101.2, -98.3], X(LIP, LOWER_COURT));
    let lower = [[-32.9, -98.2], [-26.8, -98.2], [-26.8, -108.0], [-30.2, -108.8], [-32.9, -104.6]];
    level(ways, "court/lower", LOWER_COURT, &lower);
    run(ways, "court/stair", [-26.8, -24.7], [-101.4, -98.4], X(LOWER_COURT, UPPER_COURT));
    run(ways, "court/ramp", [-26.8, -18.5], [-108.0, -105.2], X(LOWER_COURT, UPPER_COURT));
    let middle = [[-24.7, -98.2], [-18.5, -98.2], [-18.5, -102.9], [-24.7, -102.0]];
    level(ways, "court/middle", UPPER_COURT, &middle);
    let upper = [[-18.5, -98.2], [-15.5, -98.2], [-15.5, -107.6], [-18.5, -108.0]];
    level(ways, "court/upper", UPPER_COURT, &upper);
    let lookout = [[-18.5, -98.2], [-13.6, -98.2], [-13.6, -94.3], [-18.5, -95.4]];
    level(ways, "court/lookout", UPPER_COURT, &lookout);
    chain(ways, &["passage/lip", "court/ascent", "court/lower", "court/stair", "court/middle"]);
    chain(ways, &["court/middle", "court/upper", "court/ramp", "court/lower"]);
    ways.plan.link("court/upper", "court/lookout");
}

fn climb(ways: &mut Ways) {
    let z = [-107.6, -104.9];
    landing(ways, "mill/gate", [-15.5, -9.4], z, UPPER_COURT);
    landing(ways, "mill/foot", [-9.4, -6.6], z, UPPER_COURT);
    run(ways, "mill/first", [-6.6, -3.6], z, X(UPPER_COURT, CLIMB[0]));
    landing(ways, "mill/turn", [-3.6, -0.9], z, CLIMB[0]);
    run(ways, "mill/second", [-3.4, -0.9], [-104.9, -101.13], Z(CLIMB[0], CLIMB[1]));
    landing(ways, "mill/half", [-3.4, -0.9], [-101.13, -98.6], CLIMB[1]);
    run(ways, "mill/third", [-6.6, -3.4], [-101.1, -98.7], X(ROOF, CLIMB[1]));
    chain(ways, &["court/upper", "mill/gate", "mill/foot", "mill/first", "mill/turn"]);
    chain(ways, &["mill/turn", "mill/second", "mill/half", "mill/third", "roof/north"]);
}

fn roofs(ways: &mut Ways) {
    ways.plate("roof/north", [-13.3, -6.6], [-103.4, -94.6], ROOF, Edging::Parapet);
    let flume = [[-11.6, -94.6], [-8.6, -94.6], [-10.7, -78.0], [-13.7, -78.0]];
    let flume = flume.map(|[x, z]| Vec3::new(x, ROOF, z));
    let flume = Surface::sloped("roof/crossing", &flume).expect("a level parallelogram");
    ways.surface(flume, Edging::Parapet, 0.5);
    ways.plate("roof/south", [-13.8, -10.6], [-78.0, -70.0], ROOF, Edging::Parapet);
    chain(ways, &["roof/north", "roof/crossing", "roof/south"]);
}

fn service(ways: &mut Ways) {
    let [upper, lower, foot] = SERVICE;
    run(ways, "service/first", [-13.7, -11.2], [-70.0, -66.7], Z(ROOF, upper));
    landing(ways, "service/turn", [-13.8, -11.2], [-66.7, -64.2], upper);
    run(ways, "service/second", [-17.86, -13.8], [-66.6, -64.2], X(lower, upper));
    landing(ways, "service/half", [-20.5, -17.86], [-66.6, -64.2], lower);
    run(ways, "service/third", [-20.5, -18.0], [-69.0, -66.6], Z(foot, lower));
    landing(ways, "service/landing", [-20.5, -17.9], [-75.5, -69.0], foot);
    run(ways, "service/alley", [-17.9, -10.4], [-74.6, -72.1], X(foot, REST));
    chain(ways, &["roof/south", "service/first", "service/turn", "service/second"]);
    chain(ways, &["service/second", "service/half", "service/third", "service/landing"]);
    chain(ways, &["service/landing", "service/alley", "street/rest"]);
}

fn conduit(ways: &mut Ways) {
    let [first, second] = CONDUIT;
    let (z, top) = ([-78.0, -75.5], SERVICE[2]);
    landing(ways, "conduit/foot", [-39.8, -37.2], [-78.8, -75.5], MOUTH);
    run(ways, "conduit/first", [-37.2, -33.9], z, X(MOUTH, first));
    landing(ways, "conduit/long", [-33.9, -29.6], z, first);
    run(ways, "conduit/second", [-29.6, -26.72], z, X(first, second));
    landing(ways, "conduit/short", [-26.72, -24.0], z, second);
    run(ways, "conduit/third", [-24.0, -21.76], z, X(second, top));
    landing(ways, "conduit/head", [-21.76, -17.9], [-78.0, -75.5], top);
    chain(ways, &["passage/mouth", "conduit/foot", "conduit/first", "conduit/long"]);
    chain(ways, &["conduit/long", "conduit/second", "conduit/short", "conduit/third"]);
    chain(ways, &["conduit/third", "conduit/head", "service/landing"]);
    ways.plan.passage(GATE, &[("conduit/third", "conduit/head")], &[]);
}

/// Links each walkway to the next one.
fn chain(ways: &mut Ways, names: &[&str]) {
    for pair in names.windows(2) {
        ways.plan.link(pair[0], pair[1]);
    }
}
