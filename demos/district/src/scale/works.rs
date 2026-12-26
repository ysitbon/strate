//! The industrial hall: three naves of 20 m, ten bays of 10 m, one corner of it open.
//!
//! It was here first. The viaduct runs along its flank, and its stair is the second way
//! between both streets.

use strate_core::structure::Role;

use super::draft::{Bay, Draft, Front, PAVING, Side, Style};
use crate::program::PUBLIC;
use crate::site::Span;
use crate::ways::{Edging, Ways};

pub const NAME: &str = "works";
/// Center lines of the columns that part the naves, then of the bays.
const X: Span = [-82.0, -22.0];
const Z: Span = [-72.0, 28.0];
const BAY: f32 = 10.0;

/// Interior of the open bays, between the columns.
const FLOOR_X: Span = [-41.4, -23.4];
const FLOOR_Z: Span = [-12.0, 18.0];
/// Stair along the west columns: two flights of 25 risers for each gantry.
const STAIR: Span = [-41.4, -36.5];
/// The last flight arrives between two rails. Their posts leave 2.22 m of this.
const FLIGHT: f32 = 2.34;
const LANDING: Span = [0.2, 2.6];
const RUN: f32 = 6.75;
const HALF_LANDING: Span = [-8.95, -6.55];
/// Between the posts that part the aisle from the nave.
const ARCADE: Span = [3.0, 17.0];
pub const GANTRY: f32 = 8.5;

pub fn lay_out(ways: &mut Ways) {
    let open = Edging::None;
    ways.plate("works/door", [-23.4, -22.0], [0.8, 5.2], 0.0, open).clear = 4.2;
    ways.plate("works/floor", [-36.2, FLOOR_X[1]], FLOOR_Z, 0.0, open).clear = 7.0;
    ways.plate("works/aisle", [FLOOR_X[0], STAIR[1]], [LANDING[0], FLOOR_Z[1]], 0.0, open);
    ways.plate("works/arcade", [STAIR[1], -36.2], ARCADE, 0.0, open);
    ways.plan.link("low/under", "works/door");
    ways.plan.link("works/door", "works/floor");
    ways.plan.link("works/floor", "works/arcade");
    ways.plan.link("works/arcade", "works/aisle");
    for (i, (from, to)) in
        [("works/aisle", "works/gantry"), ("works/gantry", "works/head")].into_iter().enumerate()
    {
        let y = GANTRY * i as f32;
        let half = format!("works/stairs/{i}/half");
        ways.plate(&half, STAIR, HALF_LANDING, y + GANTRY * 0.5, Edging::Rail).thickness = 0.3;
        ways.plate(to, STAIR, LANDING, y + GANTRY, Edging::Rail).thickness = 0.4;
        let (west, east) = (STAIR[0] + FLIGHT * 0.5, STAIR[1] - FLIGHT * 0.5);
        let (south, north) = (LANDING[0], LANDING[0] - RUN);
        let middle = y + GANTRY * 0.5;
        for (flight, ends, a, b) in [
            ("up", (from, half.as_str()), [west, y, south], [west, middle, north]),
            ("on", (half.as_str(), to), [east, middle, north], [east, y + GANTRY, south]),
        ] {
            let name = format!("works/stairs/{i}/{flight}");
            ways.strip(&name, ends, a, b, FLIGHT, Edging::Rail);
            ways.ways.last_mut().expect("just added").thickness = 0.3;
        }
    }
    let high = GANTRY * 2.0;
    ways.plate("works/catwalk", [STAIR[1], -22.8], LANDING, high, Edging::Rail).thickness = 0.4;
    ways.plate("works/high-door", [-22.8, -22.0], LANDING, high, open).thickness = 0.4;
    ways.plan.link("works/head", "works/catwalk");
    ways.plan.link("works/catwalk", "works/high-door");
    ways.plan.link("works/high-door", "high/crossing");
}

pub fn build(draft: &mut Draft) {
    draft.owner(NAME, 0).envelope(&[
        ([-42.4, X[1]], Z, [PAVING, 30.4]),
        ([-62.4, -42.4], Z, [PAVING, 35.4]),
        ([X[0], -62.4], Z, [PAVING, 21.4]),
    ]);
    frame(draft);
    east_wall(draft);
    naves(draft);
    open_bays(draft);
    roofs(draft);
    draft.entrance("service", ["low/under", "works/door"], PUBLIC).entrance(
        "upper",
        ["high/crossing", "works/high-door"],
        PUBLIC,
    );
}

/// Center line of a bay, from the south end.
fn axis(i: u8) -> f32 {
    Z[1] - BAY * f32::from(i)
}

/// Columns every ten meters, and a truss over each nave.
fn frame(draft: &mut Draft) {
    for i in 0..=10 {
        let z = (axis(i)).clamp(Z[0] + 0.6, Z[1] - 0.6);
        for (nave, (x, top)) in
            [(-22.6, 25.6), (-42.0, 32.0), (-62.0, 32.0), (-81.4, 18.0)].into_iter().enumerate()
        {
            let span = [x - 0.6, x + 0.6];
            // The outer row stands inside the wall it carries.
            let span = if nave == 0 { [-23.4, -22.2] } else { span };
            let name = format!("column/{nave}/{i}");
            draft.site.fill(&name, Role::Column, span, [z - 0.6, z + 0.6], [PAVING, top]);
        }
        for (nave, (x, y)) in
            [([-42.0, -22.8], 22.4), ([-62.0, -42.0], 28.4), ([-81.4, -62.0], 15.4)]
                .into_iter()
                .enumerate()
        {
            let (foot, head) = ([y, y + 0.5], [y + 2.1, y + 2.6]);
            let wide = [z - 0.25, z + 0.25];
            let name = format!("truss/{nave}/{i}");
            draft.site.fill(&format!("{name}/foot"), Role::Beam, x, wide, foot);
            draft.site.fill(&format!("{name}/head"), Role::Beam, x, wide, head);
            let step = (x[1] - x[0]) / 6.0;
            for k in 0..6_u8 {
                let (a, b) = (x[0] + step * f32::from(k), x[0] + step * f32::from(k + 1));
                let (low, high) = (foot[1] - 0.1, head[0] + 0.1);
                let ends = if k % 2 == 0 {
                    ([a, low, z], [b, high, z])
                } else {
                    ([a, high, z], [b, low, z])
                };
                let web = format!("{name}/web/{k}");
                draft.site.beam(&web, Role::Beam, ends.0, ends.1, (0.24, 0.24));
            }
        }
    }
}

/// The flank along the viaduct: a blind base, tall windows between columns, and a parapet.
fn east_wall(draft: &mut Draft) {
    let wall = [-22.8, X[1]];
    for (name, z) in [
        ("south", [8.0, Z[1]]),
        ("middle", [-12.0, 8.0]),
        ("north", [-42.0, -12.0]),
        ("end", [Z[0], -42.0]),
    ] {
        for (part, role, y) in [
            ("base", Role::Wall, [PAVING, 5.4]),
            ("belt", Role::Beam, [13.4, 20.4]),
            ("top", Role::Beam, [23.4, 26.0]),
        ] {
            draft.site.carve(&format!("east/{name}/{part}"), role, wall, z, y);
        }
    }
    for i in 0..10_u8 {
        let bay = [axis(i + 1) + 0.6, axis(i) - 0.6];
        let half = (bay[1] - bay[0]) * 0.5;
        for k in 0..2_u8 {
            let start = bay[0] + half * f32::from(k);
            let z = [start + 0.2, start + half - 0.2];
            for (name, y) in [("tall", [5.4, 13.4]), ("high", [20.4, 23.4])] {
                let pane = format!("east/pane/{i}/{k}/{name}");
                draft.site.fill(&pane, Role::Trim, [-22.6, -22.5], z, y);
            }
            let mullion = [start - 0.2, start + 0.2];
            for (name, y) in [("tall", [5.4, 13.4]), ("high", [20.4, 23.4])] {
                let part = format!("east/mullion/{i}/{k}/{name}");
                draft.site.fill(&part, Role::Trim, wall, mullion, y);
            }
        }
    }
    // The sliding door of the service entrance hangs from its rail, pushed aside.
    draft
        .site
        .fill("door/rail", Role::Beam, [-23.15, -22.8], [-0.3, 7.3], [4.5, 4.8])
        .fill("door/leaf", Role::Trim, [-23.1, -22.95], [5.3, 7.2], [0.1, 4.5])
        .fill("door/jamb/north", Role::Column, [-22.7, -22.02], [0.2, 0.75], [PAVING, 5.1])
        .fill("door/jamb/south", Role::Column, [-22.7, -22.02], [5.25, 5.8], [PAVING, 5.1]);
}

/// Walls, floors, and roofs of what stays closed.
fn naves(draft: &mut Draft) {
    let tall = Style { sill: 3.0, head: 13.0, bay: 5.0 };
    let low = Style { sill: 3.0, head: 11.0, bay: 5.0 };
    let bays = |name: &'static str, x: Span| -> [Bay; 1] { [(name, x, Front::Glazed)] };
    let south = Z[1];
    draft
        .face(
            "south/0",
            (Side::South, south, [-42.0, -22.0]),
            (PAVING, 0.0, 22.0),
            tall,
            &bays("works/south-bay", [-41.4, -23.4]),
        )
        .face(
            "south/1",
            (Side::South, south, [-62.0, -42.0]),
            (PAVING, 0.0, 28.0),
            tall,
            &bays("works/middle-nave", [-61.4, -42.6]),
        )
        .face(
            "south/2",
            (Side::South, south, [-82.0, -62.0]),
            (PAVING, 0.0, 15.0),
            low,
            &bays("works/west-nave", [-81.4, -62.6]),
        )
        .face("north/0", (Side::North, Z[0], [-42.0, -22.0]), (PAVING, 0.0, 22.0), tall, &[])
        .face("north/1", (Side::North, Z[0], [-62.0, -42.0]), (PAVING, 0.0, 28.0), tall, &[])
        .face("north/2", (Side::North, Z[0], [-82.0, -62.0]), (PAVING, 0.0, 15.0), low, &[]);
    draft.site.fill("west/wall", Role::Wall, [-82.0, -81.6], [-71.6, 27.6], [PAVING, 18.0]);
    // The middle nave rises above both others and takes its light over their roofs.
    for (name, x) in [("east", [-42.2, -41.8]), ("west", [-62.2, -61.8])] {
        let y = if name == "east" { [26.0, 31.0] } else { [18.0, 31.0] };
        draft.site.fill(&format!("clerestory/{name}"), Role::Beam, x, Z, y);
    }
    let floor = [PAVING, 0.0];
    draft
        .site
        .carve("floor/middle", Role::Slab, [-61.8, -42.2], [-71.6, 27.6], floor)
        .carve("floor/west", Role::Slab, [-81.6, -62.2], [-71.6, 27.6], floor)
        .carve("floor/north", Role::Slab, [-41.8, -22.8], [-71.6, FLOOR_Z[0]], floor)
        .carve("floor/south", Role::Slab, [-41.8, -22.8], [FLOOR_Z[1], 27.6], floor)
        .carve("floor/open", Role::Slab, [-41.8, -22.8], FLOOR_Z, floor)
        .fill("wall/west", Role::Wall, [-62.2, -61.8], [-71.6, 27.6], [0.0, 6.0]);
    draft
        .room("middle-nave", [-61.4, -42.6], [-71.4, 27.4], [0.0, 28.0])
        .room("west-nave", [-81.4, -62.6], [-71.4, 27.4], [0.0, 15.0])
        .room("north-bays", [-41.4, -23.4], [-71.4, FLOOR_Z[0] - 0.4], [0.0, 22.0])
        .room("south-bay", [-41.4, -23.4], [FLOOR_Z[1] + 0.4, 27.4], [0.0, 22.0]);
}

/// What a person walks among: low partitions, the stair, and the crane.
fn open_bays(draft: &mut Draft) {
    // Above these walls the nave goes on for a hundred meters.
    draft
        .site
        .carve("wall/north", Role::Wall, [-41.8, -22.8], [-12.4, -12.0], [0.0, 6.0])
        .carve("wall/south", Role::Wall, [-41.8, -22.8], [18.0, 18.4], [0.0, 6.0])
        .carve("wall/middle", Role::Wall, [-42.2, -41.8], FLOOR_Z, [0.0, 6.0]);
    // Benches fill the depth of the outer columns, and what lies behind the stair.
    draft
        .site
        .carve("bench/east", Role::Volume, [-23.4, -22.8], FLOOR_Z, [0.0, 1.1])
        .carve("bench/west", Role::Volume, [-41.8, -41.4], FLOOR_Z, [0.0, 1.1])
        .fill("pit", Role::Volume, STAIR, [FLOOR_Z[0], HALF_LANDING[0] - 0.3], [0.0, 1.3]);

    let spine = [STAIR[0] + FLIGHT, STAIR[1] - FLIGHT];
    let top = GANTRY * 2.0;
    let run = [HALF_LANDING[1], LANDING[0]];
    draft.site.fill("stairs/spine/0", Role::Wall, spine, run, [0.0, GANTRY]).fill(
        "stairs/spine/1",
        Role::Wall,
        spine,
        run,
        [GANTRY, top + 1.0],
    );
    // Posts carry every landing. They stand outside the way.
    let guard = [STAIR[1], -36.2];
    draft
        .site
        .fill("stairs/guard", Role::Wall, guard, [FLOOR_Z[0], ARCADE[0] - 0.1], [0.0, 1.1])
        .fill("stairs/kerb", Role::Wall, [STAIR[1] - FLIGHT, STAIR[1]], [-0.1, 0.2], [0.0, 1.1])
        .fill("stairs/wall", Role::Wall, [-41.8, STAIR[0]], run, [0.0, 3.2])
        .fill("arcade/end", Role::Wall, guard, [ARCADE[1], FLOOR_Z[1]], [0.0, 1.1]);
    let posts = [
        [STAIR[0] - 0.2, HALF_LANDING[0] - 0.15],
        [STAIR[1] + 0.15, HALF_LANDING[0] - 0.15],
        [STAIR[0] - 0.2, LANDING[1] + 0.15],
        [STAIR[1] + 0.15, LANDING[0] - 0.15],
        [STAIR[1] + 0.15, LANDING[1] + 0.15],
    ];
    draft.posts("stairs/post", &posts, 0.3, [0.0, top + 1.0]);
    for (i, y) in [GANTRY * 0.5, GANTRY, GANTRY * 1.5, top].into_iter().enumerate() {
        let (z, thick) = if i % 2 == 0 { (HALF_LANDING[0], 0.3) } else { (LANDING[1], 0.4) };
        // Edge beams on the free side of each landing.
        let edge = if i % 2 == 0 { [z - 0.3, z] } else { [z, z + 0.3] };
        let x = [STAIR[0] - 0.35, STAIR[1] + 0.3];
        draft.site.fill(&format!("stairs/edge/{i}"), Role::Beam, x, edge, [y - thick - 0.2, y]);
    }
    let across = [STAIR[1] + 0.3, -22.8];
    for (name, z) in [("north", [-0.1, 0.2]), ("south", [2.6, 2.9])] {
        let beam = format!("catwalk/girder/{name}");
        draft.site.fill(&beam, Role::Beam, across, z, [top - 1.0, top]);
    }

    // The crane served the south bays. Its rails still rest on the columns.
    for (name, x, foot) in [("east", [-24.4, -23.4], -23.6), ("west", [-41.4, -40.4], -41.2)] {
        draft.site.fill(&format!("crane/rail/{name}"), Role::Beam, x, [7.4, 18.4], [12.4, 13.4]);
        for (i, z) in [8.0, 18.0].into_iter().enumerate() {
            let tip = (x[0] + x[1]) * 0.5;
            let bracket = format!("crane/bracket/{name}/{i}");
            let (a, b) = ([foot, 11.4, z], [tip, 12.5, z]);
            draft.site.beam(&bracket, Role::Bracket, a, b, (0.5, 0.5));
        }
    }
    for (name, z) in [("a", [11.0, 11.8]), ("b", [13.6, 14.4])] {
        let x = [-41.2, -23.6];
        draft.site.fill(&format!("crane/bridge/{name}"), Role::Beam, x, z, [13.4, 14.8]);
    }
    draft.site.fill("crane/cab", Role::Trim, [-31.6, -29.4], [11.4, 14.0], [14.8, 16.2]);
}

fn roofs(draft: &mut Draft) {
    let eaves = |s: Span| [s[0], s[1]];
    for (name, x, y) in [
        ("east", [-41.8, -22.0], 25.0),
        ("middle", [-62.4, -41.6], 31.0),
        ("west", [-82.0, -62.4], 18.0),
    ] {
        draft.site.fill(&format!("roof/{name}"), Role::Slab, eaves(x), Z, [y, y + 0.5]);
    }
    // Ridge lights along the outer naves.
    for (name, x, y) in [("east", [-35.0, -29.0], 25.5), ("middle", [-56.0, -48.0], 31.5)] {
        for i in 0..5_u8 {
            let z = Z[0] + 6.0 + 19.0 * f32::from(i);
            draft.site.fill(
                &format!("ridge/{name}/{i}"),
                Role::Volume,
                x,
                [z, z + 13.0],
                [y, y + 2.6],
            );
        }
    }
}
