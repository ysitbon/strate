//! A house eight meters wide between two larger ones, with its own floor heights.
//!
//! It has no west wall: it leans on the residence.

use strate_core::structure::Role;

use super::draft::{Bay, Draft, Front, PAVING, SLAB, Side, Style, WALL};
use crate::program::PRIVATE;
use crate::site::Span;
use crate::ways::{Edging, Ways};

const X: Span = [16.0, 24.0];
const Z: Span = [-15.0, 0.0];
/// Floors. The shop is higher than the rooms above it.
const FLOORS: [f32; 6] = [0.0, 3.9, 6.9, 9.9, 12.9, 15.9];
const SHOP_Z: Span = [-9.0, -0.4];

pub fn lay_out(ways: &mut Ways) {
    let door = ways.plate("infill/door", [18.6, 19.8], [-0.4, 0.0], 0.0, Edging::None);
    door.clear = PRIVATE.height + 0.05;
    ways.plate("infill/shop", [16.6, 23.6], SHOP_Z, 0.0, Edging::None);
    ways.plan.link("low/narrow", "infill/door");
    ways.plan.link("infill/door", "infill/shop");
}

pub fn build(draft: &mut Draft) {
    draft
        .owner("infill", 1)
        .envelope(&[(X, Z, [PAVING, 3.5]), (X, [Z[0], Z[1] + 0.8], [3.5, FLOORS[5] + 1.0])]);
    draft.entrance("shop", ["low/narrow", "infill/door"], PRIVATE);
    let inner = [X[0], X[1] - WALL];
    let style = Style { sill: 0.8, head: 2.3, bay: 1.9 };
    for k in 0..5 {
        let (floor, top) = (FLOORS[k], FLOORS[k + 1] - SLAB);
        let bottom = if k == 0 { PAVING } else { floor - SLAB };
        let levels = (bottom, floor, top);
        // Upper rooms lean out over the street on three brackets.
        let front = if k == 0 { Z[1] } else { Z[1] + 0.8 };
        let (front_room, rear) = (format!("infill/{k}/front"), format!("infill/{k}/rear"));
        let room = if k == 0 { "infill/shop" } else { front_room.as_str() };
        let bays: [Bay; 1] = match k {
            0 => [(room, [20.4, 23.6], Front::Clear)],
            _ => [(room, [16.5, 23.5], Front::Glazed)],
        };
        let sill = if k == 0 { bottom } else { floor };
        let front_levels = (sill, floor, top);
        draft.face(&format!("{k}/south"), (Side::South, front, X), front_levels, style, &bays);
        let bays: [Bay; 1] = [(&rear, [16.6, 23.4], Front::Glazed)];
        draft.face(&format!("{k}/north"), (Side::North, Z[0], X), levels, style, &bays);
        let side = [Z[0] + WALL, front - WALL];
        draft.site.carve(&format!("{k}/east"), Role::Wall, [23.6, 24.0], side, [bottom, top]);
        let depth = if k == 0 { side } else { [side[0], front] };
        draft.site.carve(&format!("{k}/slab"), Role::Slab, inner, depth, [bottom, floor]);
        draft.site.fill(&format!("{k}/wall"), Role::Wall, inner, [-9.4, -9.0], [floor, top]);
        // Stairs and services at the back, one room to the street.
        draft.room(&format!("{k}/rear"), inner, [Z[0] + WALL, -9.4], [floor, top]);
        if k > 0 {
            draft.room(&format!("{k}/front"), inner, [-9.0, front - WALL], [floor, top]);
        }
    }
    draft.site.fill("0/shelves", Role::Volume, [16.0, 16.55], SHOP_Z, [0.0, 1.1]);
    for (i, x) in [16.4, 20.0, 23.6].into_iter().enumerate() {
        let (a, b) = ([x, 2.9, -0.1], [x, 3.5, 0.7]);
        draft.site.beam(&format!("bracket/{i}"), Role::Bracket, a, b, (0.24, 0.3));
    }
    let corners = [[16.2, -0.2], [23.8, -0.2], [16.2, -14.8], [23.8, -14.8]];
    let mut levels = FLOORS.map(|y| y - SLAB);
    levels[0] = PAVING;
    draft.stacked("post", &corners, 0.38, &levels);
    let front = [[16.2, 0.6], [23.8, 0.6]];
    draft.posts("front-post", &front, 0.38, [FLOORS[1] + 0.1, FLOORS[5] - SLAB]);
    draft.roof("roof", [16.15, 24.0], [Z[0], Z[1] + 0.8], FLOORS[5], 0.8);
    draft.site.fill("roof/tank", Role::Volume, [20.4, 22.8], [-13.0, -10.4], [15.9, 16.8]);
}
