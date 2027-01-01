//! The south block, caught between the street and the viaduct. The crossing lands on its roof,
//! and the service stair uses what was left around a pier.

use strate_core::structure::Role;

use super::levels::{ROCK, ROOF, SERVICE};
use super::skyline::raised;
use crate::scale::draft::Draft;
use crate::site::opening;

pub const NAME: &str = "cooperage";

/// Underside of the rooms over the alley.
const COVER: f32 = SERVICE[2] + 2.75;

pub fn build(draft: &mut Draft) {
    draft.owner(NAME, 1).envelope(&[
        ([-22.6, -9.6], [-78.0, -60.0], [ROCK, 7.4]),
        ([-13.9, -10.4], [-64.2, -60.0], [7.4, 11.6]),
    ]);
    let (foot, roof) = (ROCK, ROOF - 0.5);
    draft
        .site
        // On both sides of the alley, then the rooms that bridge it. To the west the quay is only as
        // high as a parapet, so that the lane shows from the crossing.
        .fill("quay/east", Role::Volume, [-14.6, -10.4], [-77.0, -74.6], [foot, COVER])
        .fill("quay/west", Role::Volume, [-17.9, -14.6], [-78.0, -74.6], [foot, SERVICE[2] + 1.1])
        .fill("alley/south", Role::Volume, [-14.6, -10.4], [-72.1, -70.0], [foot, COVER])
        .fill("rooms", Role::Volume, [-14.6, -10.4], [-77.0, -70.0], [COVER, roof])
        // The middle of the stair. The pier of the viaduct is inside it.
        .fill("core/0", Role::Volume, [-17.9, -14.6], [-72.1, -69.0], [foot, 0.7])
        .fill("core/1", Role::Volume, [-18.0, -13.7], [-69.0, -66.6], [foot, 0.7])
        .fill("core/2", Role::Volume, [-14.6, -13.7], [-70.0, -69.0], [foot, 0.7])
        .fill("wall/street", Role::Volume, [-11.2, -10.4], [-70.0, -64.2], [foot, 4.9])
        .fill("wall/west", Role::Volume, [-22.6, -20.5], [-72.0, -64.2], [foot, 2.7]);
    raised(draft, "house", ([-22.6, -10.4], [-64.2, -60.0]), [-0.5, 6.8], 3.2);
    draft.mass("loft", [-13.6, -10.4], [-64.2, -60.0], [6.8, 11.0], 2.9);

    // Walls that follow the street, not the house behind them.
    draft
        .site
        .front(
            "front/0",
            Role::Volume,
            ([-9.0, -60.0], [-9.6, -67.4]),
            1.5,
            [foot, 3.1],
            &[
                opening(2.2, 1.3, [-2.3, 0.5], 0.25),
                opening(4.5, 0.9, [-0.6, 0.9], 0.2),
                opening(6.2, 1.5, [-2.7, 0.2], 0.25),
            ],
        )
        .front(
            "front/1",
            Role::Volume,
            ([-9.6, -67.4], [-10.4, -72.0]),
            0.9,
            [foot, 2.2],
            &[opening(1.5, 1.1, [-3.0, -0.2], 0.25), opening(3.3, 0.8, [-0.9, 0.6], 0.2)],
        );
}
