//! North of the Sink: the rim houses, the hill behind the court, and the mill.

use strate_core::structure::Role;

use super::levels::{CLIMB, ROCK, ROOF, UPPER_COURT};
use crate::scale::draft::Draft;
use crate::site::opening;

pub const NAME: &str = "mill";

/// Top of the hill behind the court.
pub const HILL: f32 = 1.2;

pub fn build(draft: &mut Draft) {
    hill(draft);
    perch(draft);
    rim(draft);
    mill(draft);
    boathouse(draft);
}

/// Retaining walls. They follow the court on its side, and plot lines on the other.
fn hill(draft: &mut Draft) {
    let site = &mut draft.owner("hill", 0).site;
    let back = -130.0;
    site.fill("west/0", Role::Volume, [-44.0, -39.0], [back, -97.3], [ROCK, HILL])
        .front(
            "west/lip",
            Role::Volume,
            ([-39.0, -97.3], [-38.2, -101.6]),
            0.9,
            [ROCK, HILL],
            &[opening(2.2, 1.6, [-5.6, -2.2], 0.25)],
        )
        .front(
            "north/lip",
            Role::Volume,
            ([-35.4, -101.2], [-38.2, -101.6]),
            -1.0,
            [ROCK, 0.1],
            &[opening(1.4, 1.2, [-5.6, -2.6], 0.25)],
        )
        .fill("west/1", Role::Volume, [-39.0, -35.4], [back, -101.7], [ROCK, 0.1])
        .fill("west/2", Role::Volume, [-35.4, -32.9], [back, -101.2], [ROCK, -0.9])
        .front(
            "bend/0",
            Role::Volume,
            ([-32.9, -104.6], [-30.2, -108.8]),
            2.3,
            [ROCK, -0.4],
            &[opening(1.3, 1.5, [-4.1, -1.4], 0.25), opening(3.6, 1.8, [-4.1, -1.1], 0.25)],
        )
        .front(
            "bend/1",
            Role::Volume,
            ([-30.2, -108.8], [-26.8, -108.0]),
            1.0,
            [ROCK, HILL],
            &[opening(1.8, 1.9, [-4.1, -0.6], 0.25)],
        )
        .fill("north/0", Role::Volume, [-32.9, -15.5], [back, -108.8], [ROCK, HILL])
        .fill("north/1", Role::Volume, [-18.5, -15.5], [-108.8, -108.0], [ROCK, HILL])
        // Old arches hold the hill along the ramp. Each one is as high as the ground was then.
        .front(
            "north/arches",
            Role::Volume,
            ([-26.8, -108.0], [-18.5, -108.0]),
            0.8,
            [ROCK, HILL],
            &[
                opening(1.4, 1.6, [-4.1, -1.2], 0.25),
                opening(3.9, 1.6, [-3.9, -0.5], 0.25),
                opening(6.5, 1.9, [-3.5, -0.3], 0.25),
            ],
        )
        .front(
            "north/2",
            Role::Volume,
            ([-18.5, -108.0], [-15.5, -107.6]),
            0.6,
            [ROCK, HILL],
            &[opening(1.5, 1.3, [-2.9, -0.2], 0.25)],
        )
        // What the ramp and the steps leave around the pier of the viaduct.
        .fill("island/0", Role::Volume, [-26.8, -18.5], [-105.2, -102.9], [ROCK, -1.7])
        .fill("island/1", Role::Volume, [-26.8, -24.7], [-102.9, -101.4], [ROCK, -1.7])
        .flank("island/2", Role::Volume, ([-24.7, -102.0], [-18.5, -102.9]), 0.9, [ROCK, -1.7]);
}

/// A house on top of the retaining wall. Its front leans out over the ramp, on brackets.
fn perch(draft: &mut Draft) {
    draft.owner("perch", 0);
    draft.mass("mass/0", [-25.9, -22.5], [-113.2, -107.4], [HILL, 5.3], 3.7);
    for (i, x) in [-25.4, -23.0].into_iter().enumerate() {
        let (x, y) = ([x - 0.15, x + 0.15], [HILL - 0.6, HILL]);
        draft.site.fill(&format!("bracket/{i}"), Role::Bracket, x, [-108.0, -107.5], y);
    }
}

/// A row on the very edge, as deep as the rock allowed. One plot stayed empty.
fn rim(draft: &mut Draft) {
    draft.owner("rim-row", 1).envelope(&[([-35.4, -23.6], [-98.3, -94.0], [ROCK, 3.0])]);
    let site = &mut draft.site;
    site.fill("west/0", Role::Volume, [-35.4, -32.9], [-98.3, -94.0], [ROCK, -0.8])
        .fill("west/1", Role::Volume, [-32.9, -29.5], [-98.2, -94.0], [ROCK, -0.8])
        .fill("west/roof", Role::Slab, [-34.8, -29.5], [-98.4, -93.8], [-0.8, -0.5])
        .fill("middle", Role::Volume, [-29.5, -23.6], [-98.2, -94.6], [ROCK, -4.0])
        .front(
            "middle/arches",
            Role::Volume,
            ([-29.5, -94.0], [-23.6, -94.0]),
            0.6,
            [ROCK, -4.0],
            &[opening(1.5, 1.3, [-9.6, -6.1], 0.4), opening(4.3, 1.5, [-12.8, -6.9], 0.4)],
        );
    draft.mass("house", [-29.5, -23.6], [-98.2, -94.0], [-4.0, 2.4], 3.2);
    draft
        .owner("rim-wall", 0)
        .site
        .fill("gap", Role::Volume, [-23.6, -18.5], [-98.2, -94.6], [ROCK, UPPER_COURT + 1.05])
        .front(
            "gap/arches",
            Role::Volume,
            ([-23.6, -94.0], [-18.5, -94.0]),
            0.6,
            [ROCK, UPPER_COURT + 1.05],
            &[opening(1.3, 1.3, [-12.0, -5.5], 0.4), opening(3.3, 1.6, [-14.5, -4.4], 0.4)],
        )
        .flank(
            "lookout",
            Role::Volume,
            ([-18.5, -95.4], [-13.6, -94.3]),
            -0.9,
            [ROCK, UPPER_COURT - 0.3],
        );
}

fn mill(draft: &mut Draft) {
    let roof = ROOF - 0.5;
    let head = UPPER_COURT + 3.0;
    draft.owner(NAME, 1).envelope(&[
        ([-15.5, -0.9], [-110.0, -94.6], [ROCK, 6.2]),
        ([-15.5, -9.4], [-110.0, -104.9], [6.2, 9.4]),
    ]);
    draft
        .site
        .fill("base/0", Role::Volume, [-15.0, -6.6], [-104.9, -98.2], [ROCK, roof])
        .front(
            "base/front",
            Role::Volume,
            ([-15.5, -98.2], [-15.5, -104.9]),
            -0.5,
            [ROCK, roof],
            &[
                opening(1.6, 1.4, [-2.9, -0.1], 0.25),
                opening(4.0, 0.9, [-1.4, 0.2], 0.2),
                opening(5.6, 0.7, [-1.4, 0.6], 0.2),
            ],
        )
        // Both sides of the abutment of the flume, and the room behind it.
        .fill("base/1", Role::Volume, [-13.6, -6.6], [-98.2, -95.9], [ROCK, roof])
        .fill("base/2", Role::Volume, [-13.6, -11.9], [-95.9, -94.6], [ROCK, roof])
        .fill("base/3", Role::Volume, [-8.3, -6.6], [-95.9, -94.6], [ROCK, roof])
        .fill("north", Role::Volume, [-15.5, -0.9], [-110.0, -107.6], [ROCK, head])
        .fill("gate/head", Role::Slab, [-15.5, -9.4], [-110.0, -104.9], [head, head + 0.5])
        .fill("north/upper", Role::Volume, [-9.4, -0.9], [-110.0, -107.6], [head, 4.4])
        // The flights turn around what is left of a chimney.
        .fill("chimney", Role::Volume, [-6.6, -3.4], [-104.9, -101.1], [ROCK, 5.2]);
    draft.mass("rooms", [-15.5, -9.4], [-110.0, -104.9], [head + 0.5, 8.8], 3.2);
    draft.site.fill("annex/foot", Role::Volume, [-6.6, -0.9], [-98.6, -94.6], [ROCK, CLIMB[1]]);
    draft.site.fill("annex", Role::Volume, [-6.35, -1.05], [-98.45, -94.75], [CLIMB[1], 5.2]).fill(
        "annex/roof",
        Role::Slab,
        [-6.45, -0.95],
        [-98.5, -94.65],
        [5.2, 5.5],
    );
}

/// Low roofs at the head of the Sink, where goods once came up.
fn boathouse(draft: &mut Draft) {
    draft.owner("boathouse", 0).envelope(&[
        ([-10.4, -4.0], [-94.6, -82.6], [ROCK, 2.4]),
        ([-4.0, 2.0], [-94.6, -82.6], [ROCK, 5.2]),
    ]);
    draft
        .site
        .fill("low", Role::Volume, [-9.4, -4.0], [-94.6, -86.4], [ROCK, -1.4])
        .fill("low/roof", Role::Slab, [-9.6, -4.0], [-94.6, -86.4], [-1.4, -1.0])
        .fill("front", Role::Volume, [-9.4, -4.0], [-86.4, -82.6], [ROCK, 1.0])
        .fill("front/roof", Role::Slab, [-9.6, -4.0], [-86.6, -82.6], [1.0, 1.4])
        .fill("high/foot", Role::Volume, [-4.0, 2.0], [-94.6, -82.6], [ROCK, 0.2]);
    draft.mass("high", [-4.0, 2.0], [-94.0, -83.2], [0.2, 3.9], 3.1);
}
