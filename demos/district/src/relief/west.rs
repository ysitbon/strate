//! The tannery over the covered passage, and the house over the conduit that fed it.

use strate_core::structure::Role;

use super::levels::{CONDUIT, LIP, MOUTH, NICHE, PIER, ROCK, SERVICE};
use crate::scale::draft::Draft;
use crate::site::opening;

pub const NAME: &str = "tannery";

pub fn build(draft: &mut Draft) {
    tannery(draft);
    conduit(draft);
}

fn tannery(draft: &mut Draft) {
    // The ceiling follows the floor of the passage, one bay after the other.
    let heads = [MOUTH + 3.1, NICHE + 2.75, LIP + 2.7];
    debug_assert!(heads[0] > PIER + 2.6);
    draft.owner(NAME, 1).envelope(&[
        ([-44.0, -34.9], [-97.3, -78.8], [ROCK, 6.4]),
        ([-44.0, -38.4], [-93.0, -81.0], [6.4, 13.0]),
    ]);
    let (west, east) = (-44.0, -34.9);
    draft
        .site
        .fill("west/0", Role::Volume, [west, -40.6], [-84.0, -78.8], [ROCK, heads[0]])
        .fill("west/1", Role::Volume, [west, -40.4], [-89.0, -84.0], [ROCK, heads[0]])
        .fill("west/2", Role::Volume, [west, -40.4], [-92.6, -89.0], [ROCK, heads[1]])
        .flank("west/jog", Role::Volume, ([-40.4, -89.0], [-38.6, -92.6]), 1.7, [ROCK, heads[1]])
        .fill("west/3", Role::Volume, [west, -38.6], [-95.2, -92.6], [ROCK, heads[1]])
        .fill("west/4", Role::Volume, [west, -38.6], [-97.3, -95.2], [ROCK, heads[2]])
        // The pier that the passage goes around stands between it and the Sink.
        .fill("pier", Role::Volume, [-37.4, east - 0.6], [-89.0, -84.0], [ROCK, heads[0]])
        .front(
            "pier/front",
            Role::Volume,
            ([east, -84.0], [east, -89.0]),
            0.6,
            [ROCK, heads[0]],
            &[opening(1.5, 1.2, [-14.0, -8.6], 0.4), opening(3.6, 1.4, [-16.0, -9.8], 0.4)],
        )
        .flank("east/jog", Role::Volume, ([-37.4, -89.0], [-35.8, -92.6]), -1.4, [ROCK, heads[1]])
        .fill("east/0", Role::Volume, [-35.8, east], [-92.6, -89.0], [ROCK, heads[1]])
        .fill("east/sill", Role::Volume, [-35.8, east], [-95.2, -92.6], [ROCK, NICHE - 0.3])
        .fill("east/1", Role::Volume, [-35.9, east], [-97.3, -95.2], [ROCK, heads[2]])
        .fill("bay/0", Role::Slab, [west, east], [-89.0, -78.8], [heads[0], -3.4])
        .fill("bay/1", Role::Slab, [west, east], [-95.2, -89.0], [heads[1], -3.4])
        .fill("bay/2", Role::Slab, [west, east], [-97.3, -95.2], [heads[2], -2.0]);
    draft.mass("body", [west, east], [-95.2, -78.8], [-3.4, 5.8], 3.0);
    draft.mass("attic", [west, -38.4], [-93.0, -81.0], [5.8, 12.4], 3.3);
    draft.mass("wing", [west, east], [-97.3, -95.2], [-2.0, 1.5], 3.4);
}

fn conduit(draft: &mut Draft) {
    let low = CONDUIT[0] + 2.85;
    let high = SERVICE[2] + 2.85;
    let head = MOUTH + 3.0;
    let z = [-75.5, -72.0];
    draft.owner("conduit-house", 1).envelope(&[
        ([-44.0, -29.6], [-78.8, -72.0], [ROCK, 4.2]),
        ([-29.6, -20.5], [-79.6, -72.0], [ROCK, 5.2]),
    ]);
    draft
        .site
        .fill("west", Role::Volume, [-44.0, -39.8], [-78.8, -72.0], [ROCK, head])
        .fill("south/0", Role::Volume, [-39.8, -37.2], z, [ROCK, head])
        .fill("north/0", Role::Volume, [-37.2, -34.9], [-78.8, -78.0], [ROCK, low])
        .fill("south/1", Role::Volume, [-37.2, -29.6], z, [ROCK, low])
        .fill("south/2", Role::Volume, [-29.6, -20.5], z, [ROCK, high])
        .fill("vault/0", Role::Slab, [-44.0, -37.2], [-78.8, -72.0], [head, -2.0])
        .fill("vault/1", Role::Slab, [-37.2, -29.6], [-78.8, -72.0], [low, -2.0])
        .fill("vault/2", Role::Slab, [-29.6, -22.0], [-79.6, -72.0], [high, 1.0]);
    draft.mass("low", [-41.6, -29.6], [-78.0, -72.4], [-2.0, 3.6], 2.8);
    draft.mass("high", [-28.8, -24.2], [-79.2, -73.2], [1.0, 4.6], 3.6);
}
