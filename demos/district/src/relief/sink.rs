//! The Sink: a shaft as deep as the rock, older than the streets on its rim. Also the ground that
//! the scale section left whole here.

use strate_core::structure::Role;

use super::levels::{BEND, CONDUIT, DEEP, GULLY, MOUTH, NARROWS, ROCK, SERVICE, SILL};
use super::streets::RIM;
use crate::scale::draft::{Draft, PAVING};
use crate::site::Span;

/// Everything dug out of the ground, with its walls.
const SITE: (Span, Span) = ([-60.0, 2.0], [-130.0, -60.0]);
/// North face of the hall, whose ground stays as it was.
const HALL: f32 = -72.0;

/// Takes back what closed the section to the north, and the ground under the new streets.
pub fn clear_ground(draft: &mut Draft) {
    for name in [
        "court/arch/gate",
        "court/to-north",
        "ground/west",
        "ground/north",
        "skyline/north-1",
        "skyline/north-2",
        "skyline/north-3",
        "skyline/north-5",
    ] {
        draft.withdraw(name);
    }
    let (x, z) = SITE;
    let site = &mut draft.owner("ground", 0).site;
    for (name, x, z, top) in [
        ("west", [-120.0, -14.0], [z[1], 60.0], PAVING),
        ("hall", [x[0], -22.6], [HALL, z[1]], PAVING),
        ("beyond", [-120.0, x[0]], [z[0], z[1]], PAVING),
        ("north", [x[1], 46.0], [z[0], z[1]], PAVING),
    ] {
        site.fill(name, Role::Foundation, x, z, [ROCK, top - 0.1]).fill(
            &format!("{name}/surface"),
            Role::Slab,
            x,
            z,
            [top - 0.1, top],
        );
    }
    site.fill("rock", Role::Foundation, [x[0], 46.0], z, [ROCK - 4.0, ROCK]);
}

pub fn build(draft: &mut Draft) {
    let site = &mut draft.owner("sink", 0).site;
    site.fill("floor", Role::Foundation, [-35.0, -9.4], [-94.0, RIM], [ROCK, DEEP]);
    // The wall of the rim, one stretch for each change of level, with a ledge outside the parapet.
    let rim = [RIM - 0.8, RIM];
    for (i, (x, z, top)) in [
        ([-10.4, -9.4], rim, BEND + 1.05),
        ([-13.4, -10.4], rim, NARROWS - 0.3),
        ([-16.5, -13.4], rim, NARROWS - 0.7),
        ([-19.5, -16.5], rim, NARROWS - 1.1),
        ([-22.6, -19.5], rim, NARROWS - 1.5),
        ([-25.0, -22.6], rim, SILL - 0.3),
        // Level, while the steps go down beside it.
        ([-27.04, -25.0], rim, SILL + 0.95),
        ([-29.7, -26.64], [-84.5, -83.7], GULLY - 0.3),
        ([-32.2, -29.7], rim, GULLY - 0.6),
        ([-34.9, -32.2], rim, MOUTH + 1.3),
        ([-34.9, -34.1], [-84.0, RIM - 0.8], MOUTH - 0.3),
    ]
    .into_iter()
    .enumerate()
    {
        site.fill(&format!("rim/{i}"), Role::Volume, x, z, [ROCK, top]);
    }
    // Buttresses take the thrust of the lane, each where the rock allowed it.
    for (i, (x, depth, top)) in
        [(-14.6, 2.0, -6.2), (-19.0, 1.4, -8.6), (-24.0, 2.6, -7.4), (-31.0, 1.8, -9.8)]
            .into_iter()
            .enumerate()
    {
        let z = [-83.3 - depth, -83.3];
        site.fill(&format!("buttress/{i}"), Role::Volume, [x - 0.7, x + 0.7], z, [ROCK, top]);
    }
    // Ledges of older floors, lower and lower. Nobody gets there.
    site.fill("ledge/north", Role::Volume, [-33.0, -22.6], [-94.0, -91.6], [ROCK, -13.5])
        .fill("ledge/west", Role::Volume, [-35.0, -32.2], [-91.6, -86.0], [ROCK, -17.0])
        .fill("ledge/east", Role::Volume, [-12.6, -9.4], [-94.6, -86.4], [ROCK, -11.0])
        .fill("ledge/low", Role::Volume, [-28.4, -24.2], [-91.6, -88.6], [ROCK, -20.5])
        .fill("house", Role::Volume, [-31.6, -26.4], [-94.0, -92.0], [-13.5, -10.2])
        .fill("house/roof", Role::Slab, [-31.8, -26.2], [-94.0, -91.8], [-10.2, -9.9]);
    for (i, x) in [-30.6, -28.6].into_iter().enumerate() {
        let door = [-13.5, -11.4];
        site.fill(&format!("house/door/{i}"), Role::Trim, [x, x + 1.0], [-92.0, -91.94], door);
    }
    // The drain under the lane, where it falls out of the wall.
    site.fill(
        "drain/lip",
        Role::Bracket,
        [-29.0, -27.4],
        [-85.3, -84.4],
        [GULLY - 2.6, GULLY - 2.2],
    )
    .fill("drain/cheek/0", Role::Trim, [-29.0, -28.8], [-85.3, -84.5], [GULLY - 2.2, GULLY - 1.5])
    .fill(
        "drain/cheek/1",
        Role::Trim,
        [-27.6, -27.4],
        [-85.3, -84.5],
        [GULLY - 2.2, GULLY - 1.5],
    );

    // The wall between the lane and the conduit. It is as high as the conduit needs it.
    let site = &mut draft.owner("embankment", 0).site;
    let cover = [CONDUIT[0] + 2.85, SERVICE[2] + 2.85];
    site.flank("gully", Role::Volume, ([-27.04, -79.6], [-29.3, -79.2]), 0.9, [ROCK, cover[0]])
        .flank("turn", Role::Volume, ([-29.3, -79.2], [-34.9, -78.8]), 0.7, [ROCK, cover[0]])
        .fill("lane/0", Role::Volume, [-27.04, -22.6], [-79.6, -78.0], [ROCK, cover[1]])
        .fill("lane/1", Role::Volume, [-29.6, -27.04], [-79.15, -78.0], [ROCK, cover[1]])
        .fill("lane/2", Role::Volume, [-34.9, -29.6], [-78.8, -78.0], [ROCK, cover[0]])
        .fill("lane/3", Role::Volume, [-22.6, -21.7], [-79.85, -78.0], [ROCK, cover[1]]);
    // Beds at the foot of the piers, where the houses could not be built. Each one keeps the
    // level of its own stretch of the lane.
    for (i, (x, top)) in [([-21.7, -18.6], -4.1), ([-18.6, -15.2], -3.72), ([-15.2, -13.4], -3.3)]
        .into_iter()
        .enumerate()
    {
        site.fill(&format!("bed/{i}"), Role::Volume, x, [-79.85, -78.0], [ROCK, top]);
    }
    site.flank("head", Role::Volume, ([-10.4, -78.0], [-13.4, -79.85]), 1.2, [ROCK, BEND + 1.0]);
}
