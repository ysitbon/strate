//! Both public streets, and the viaduct that carries the upper one.
//!
//! Trains no longer run. The deck joined the roofs of the south row, and became a street.

use strate_core::structure::Role;

use super::court;
use super::draft::{Draft, PAVING, SKY, SLAB, Side, WALL};
use crate::site::Span;
use crate::ways::{Edging, Ways};

/// Elevation of the upper street. The lower one is at zero.
pub const HIGH: f32 = 17.0;
/// The viaduct, along the flank of the hall.
pub const LINE: Span = [-22.0, -14.0];
/// Center of each row of piers. The gap in the middle is the lower street.
const PIERS: [f32; 7] = [-45.0, -34.0, -23.0, -12.0, -1.0, 8.0, 13.8];
const NORTH_END: f32 = -46.0;
const SOUTH_END: f32 = 14.4;
/// Where the south row stops, and the upper street goes on as a bridge over a yard.
pub const YARD: (Span, Span) = ([5.0, 16.0], [7.0, 15.0]);
/// Steel posts at the far end of the bridge.
const POSTS: Span = [15.5, 16.0];
/// Clear width of the passage behind the residence.
const LANE: Span = [-18.4, -15.2];
const KIOSK: (Span, Span) = ([16.0, 20.0], [3.8, 7.0]);

pub fn lay_out(ways: &mut Ways) {
    let open = Edging::None;
    ways.plate("low/under", LINE, [0.0, 7.0], 0.0, open).clear = 4.8;
    ways.plate("low/street", [-14.0, 16.0], [0.0, 7.0], 0.0, open);
    ways.plate("low/narrow", [16.0, 20.0], [0.0, 3.6], 0.0, open);
    ways.plate("low/east", [20.0, 46.0], [0.0, 7.0], 0.0, Edging::Rail);
    ways.plate("low/yard", [YARD.0[0], POSTS[0]], [7.0, 14.6], 0.0, open);
    ways.plate("low/passage", LANE, [-24.0, 0.0], 0.0, open);
    ways.plate("low/turn", [LANE[0], LINE[1]], court::TERRACE.1, 0.0, Edging::Parapet);

    let mut deck = |name: &str, x: Span, z: Span| {
        ways.plate(name, x, z, HIGH, Edging::Parapet);
    };
    deck("high/north", LINE, [NORTH_END + 2.0, -24.0]);
    deck("high/forecourt", LINE, [-24.0, -12.0]);
    deck("high/passage", [-21.4, -14.6], [-12.0, -4.0]);
    deck("high/crossing", LINE, [-4.0, SOUTH_END - 0.4]);
    deck("high/south", [-14.0, YARD.0[0]], [7.4, 12.4]);
    deck("high/belvedere", YARD.0, [7.4, 12.4]);
    for pair in [
        ["low/under", "low/street"],
        ["low/street", "low/narrow"],
        ["low/street", "low/yard"],
        ["low/narrow", "low/east"],
        ["low/under", "low/passage"],
        ["low/passage", "low/turn"],
        ["low/turn", "court/terrace"],
        ["high/north", "high/forecourt"],
        ["high/forecourt", "high/passage"],
        ["high/passage", "high/crossing"],
        ["high/crossing", "high/south"],
        ["high/south", "high/belvedere"],
    ] {
        ways.plan.link(pair[0], pair[1]);
    }
}

pub fn build(draft: &mut Draft) {
    viaduct(draft);
    lofts(draft);
    gatehouse(draft);
    bridge(draft);
    kiosk(draft);
    // What has to stay open, and where the district will go on. The streets are measured
    // between the cornices and pilasters, not between the walls behind them.
    draft
        .owner("streets", 0)
        .void("low/west", [-13.7, 15.8], [1.6, 6.7], [0.0, SKY])
        .void("low/yard", [5.4, 15.3], [7.2, 14.8], [0.0, HIGH - 1.7])
        .void("low/east", [24.2, 46.0], [0.4, 6.8], [0.0, SKY])
        .void("high", [-13.8, 16.0], [7.5, 12.3], [HIGH, SKY])
        .void("to-north", [LINE[0] + 0.2, LINE[1] - 0.2], [-60.0, NORTH_END], [HIGH, HIGH + 5.0])
        .void("to-east", [16.4, 23.2], [7.4, 12.4], [HIGH, HIGH + 5.0])
        .void("to-quay", [47.0, 60.0], [0.0, 7.0], [0.0, 5.0]);
}

fn viaduct(draft: &mut Draft) {
    let foot = [PAVING, HIGH - 2.1];
    draft.owner("viaduct", 0).envelope(&[(LINE, [NORTH_END, SOUTH_END], [PAVING, HIGH + 1.1])]);
    let sides = [[LINE[0], LINE[0] + 1.2], [LINE[1] - 1.2, LINE[1]]];
    for (i, z) in PIERS.into_iter().enumerate() {
        let depth = [z - 0.6, z + 0.6];
        for (side, x) in ["west", "east"].into_iter().zip(sides) {
            draft.site.fill(&format!("pier/{side}/{i}"), Role::Column, x, depth, foot);
        }
        let head = [HIGH - 2.1, HIGH - 1.1];
        draft.site.fill(&format!("crosshead/{i}"), Role::Beam, LINE, depth, head);
    }
    for (i, ends) in PIERS.windows(2).enumerate() {
        let first = if i == 0 { NORTH_END } else { ends[0] };
        let last = if i + 2 == PIERS.len() { SOUTH_END } else { ends[1] };
        for (k, x) in [-21.4, -18.0, -14.6].into_iter().enumerate() {
            let across = [x - 0.3, x + 0.3];
            let y = [HIGH - 1.1, HIGH - 0.5];
            draft.site.fill(&format!("girder/{i}/{k}"), Role::Beam, across, [first, last], y);
        }
    }
    // The end of the line, closed for now.
    draft
        .site
        .fill("end/north", Role::Deck, LINE, [NORTH_END, NORTH_END + 2.0], [HIGH - 0.5, HIGH])
        .fill("abutment", Role::Volume, [-20.8, -15.2], [7.4, SOUTH_END], [PAVING, HIGH - 2.1]);
}

/// The upper street over the yard. The row gave way here so that carts could turn.
fn bridge(draft: &mut Draft) {
    let (x, z) = (YARD.0, [7.0, 12.8]);
    let head = [HIGH - 1.7, HIGH - 1.1];
    draft
        .owner("bridge", 2)
        .envelope(&[(POSTS, [z[0], 14.8], [PAVING, head[0]]), (x, z, [head[0], HIGH + 1.1])]);
    for (i, z) in [[7.0, 7.5], [12.3, 12.8]].into_iter().enumerate() {
        let foot = [PAVING, head[0]];
        draft.site.fill(&format!("post/{i}"), Role::Column, POSTS, z, foot);
        // Both girders enter the end wall of the row.
        let (along, y) = ([x[0], x[1]], [head[1], HIGH - 0.5]);
        draft.site.fill(&format!("girder/{i}"), Role::Beam, along, z, y);
    }
    draft.site.fill("crosshead", Role::Beam, POSTS, z, head);
    // Bins fill the strip between the yard and the next house.
    for (i, z) in [[7.5, 12.3], [12.8, 14.8]].into_iter().enumerate() {
        draft.site.fill(&format!("bins/{i}"), Role::Volume, POSTS, z, [PAVING, 1.1]);
    }
    for (i, x) in [7.6, 10.4, 13.2].into_iter().enumerate() {
        let across = [x - 0.15, x + 0.15];
        let y = [HIGH - 0.9, HIGH - 0.5];
        draft.site.fill(&format!("joist/{i}"), Role::Beam, across, [7.5, 12.3], y);
    }
}

/// Workshops under the arches, along the passage to the courtyard.
fn lofts(draft: &mut Draft) {
    let depth = [-24.0, 0.0];
    let front = [LANE[0] - WALL, LANE[0]];
    let (floor, ceiling) = (0.0, 3.0);
    draft
        .site
        .fill("booth/front", Role::Wall, front, depth, [PAVING, 1.0])
        .fill("booth/lintel", Role::Beam, front, depth, [2.3, ceiling])
        .fill("booth/floor", Role::Slab, [LINE[0], front[0]], depth, [PAVING, floor])
        .fill("booth/roof", Role::Slab, [LINE[0], LINE[1]], depth, [ceiling, ceiling + 0.35])
        .fill("lane/wall", Role::Wall, [LANE[1], LINE[1]], depth, [PAVING, 1.1]);
    let cuts = [-24.0, -18.0, -12.0, -6.0, 0.0];
    for (i, z) in cuts.into_iter().enumerate() {
        let wall = if i == 4 { [z - 0.3, z] } else { [z, z + 0.3] };
        let x = [LINE[0], front[1]];
        draft.site.fill(&format!("booth/wall/{i}"), Role::Wall, x, wall, [floor, ceiling]);
    }
    for (i, z) in cuts.windows(2).enumerate() {
        let end = if i == 3 { z[1] - 0.3 } else { z[1] };
        draft.room(&format!("booth/{i}"), [LINE[0], front[0]], [z[0] + 0.3, end], [floor, ceiling]);
        // Folding shutters between the counter and the lintel.
        let part = format!("booth/shutter/{i}");
        let pane = [LANE[0] - 0.26, LANE[0] - 0.18];
        draft.site.fill(&part, Role::Trim, pane, [z[0] + 0.3, end], [1.0, 2.3]);
    }
}

/// Rooms across the upper street, on their own posts.
fn gatehouse(draft: &mut Draft) {
    let (x, z) = (LINE, [-12.0, -4.0]);
    let base = HIGH + 3.4;
    draft.owner("gatehouse", 2).envelope(&[(x, z, [HIGH, 28.2])]);
    for (i, x) in [[-22.0, -21.4], [-14.6, -14.0]].into_iter().enumerate() {
        for (k, z) in [[-12.0, -11.4], [-8.3, -7.7], [-4.6, -4.0]].into_iter().enumerate() {
            let name = format!("post/{i}/{k}");
            draft.site.fill(&name, Role::Column, x, z, [HIGH - 0.5, base]);
        }
    }
    for (i, z) in [[-12.0, -11.4], [-8.3, -7.7], [-4.6, -4.0]].into_iter().enumerate() {
        draft.site.fill(&format!("beam/{i}"), Role::Beam, x, z, [base, base + 0.5]);
    }
    let floors = [base + 0.9, base + 3.9, base + 6.9];
    draft.site.fill("floor/0", Role::Slab, x, z, [base + 0.5, floors[0]]);
    for k in 0..2 {
        let (floor, top) = (floors[k], floors[k + 1] - SLAB);
        let (inner, deep) = ([x[0] + WALL, x[1] - WALL], [z[0] + WALL, z[1] - WALL]);
        let room = format!("gatehouse/room/{k}");
        draft.room(&format!("room/{k}"), inner, deep, [floor, top]);
        let style = super::draft::FLAT;
        let levels = (floor, floor, top);
        for (name, side, line, span, bay) in [
            ("south", Side::South, z[1], x, inner),
            ("north", Side::North, z[0], x, inner),
            ("east", Side::East, x[1], deep, deep),
        ] {
            let bays = [(room.as_str(), bay, super::draft::Front::Glazed)];
            draft.face(&format!("{k}/{name}"), (side, line, span), levels, style, &bays);
        }
        draft.face(&format!("{k}/west"), (Side::West, x[0], deep), levels, style, &[]);
        if k == 0 {
            draft.site.fill("floor/1", Role::Slab, x, z, [top, floors[1]]);
        }
    }
    let corners = [[-21.73, -11.73], [-14.27, -11.73], [-21.73, -4.27], [-14.27, -4.27]];
    draft.posts("corner", &corners, 0.5, [floors[0], floors[2] - SLAB]);
    draft.roof("roof", x, z, floors[2], 0.6);
}

fn kiosk(draft: &mut Draft) {
    let (x, z) = KIOSK;
    draft.owner("kiosk", 3).envelope(&[(x, z, [PAVING, 3.1])]);
    let y = [0.0, 2.7];
    draft
        .site
        .fill("floor", Role::Slab, x, z, [PAVING, 0.0])
        .fill("wall/west", Role::Wall, [x[0], x[0] + 0.15], z, y)
        .fill("wall/east", Role::Wall, [x[1] - 0.15, x[1]], z, y)
        .fill("counter", Role::Wall, [x[0] + 0.15, x[1] - 0.15], [z[0], z[0] + 0.4], [0.0, 1.05])
        .fill("wall/back", Role::Wall, [x[0] + 0.15, x[1] - 0.15], [z[1] - 0.15, z[1]], y)
        .fill("roof", Role::Slab, [x[0] - 0.1, x[1] + 0.1], [z[0] - 0.7, z[1]], [2.7, 2.86])
        .fill("sign", Role::Trim, [x[0] + 0.6, x[1] - 0.6], [z[0] - 0.7, z[0] - 0.6], [2.86, 3.3]);
    draft.room("stall", [x[0] + 0.15, x[1] - 0.15], [z[0] + 0.4, z[1] - 0.15], y);
}
