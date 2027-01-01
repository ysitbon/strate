//! What closes the view: the old corner house on the street, and blocks on the hill and beyond.

use strate_core::structure::Role;

use super::levels::ROCK;
use super::north::HILL;
use crate::scale::draft::{Draft, PAVING};
use crate::site::{Span, opening};

/// A closed mass on its own foot, which goes down to the rock.
pub fn raised(draft: &mut Draft, name: &str, (x, z): (Span, Span), y: Span, storey: f32) {
    draft.site.fill(&format!("{name}/foot"), Role::Volume, x, z, [ROCK, y[0]]);
    draft.mass(name, x, z, y, storey);
}

/// Owner, plan, foot, and the tops of two volumes with the plan of the second one.
type Block = (&'static str, (Span, Span), f32, f32, Option<((Span, Span), f32)>, f32);

const BLOCKS: &[Block] = &[
    (
        "granary",
        ([-0.9, 14.0], [-112.0, -94.6]),
        -0.5,
        22.0,
        Some((([2.4, 12.0], [-112.0, -99.0]), 33.5)),
        3.5,
    ),
    (
        "east-works",
        ([6.0, 24.0], [-92.0, -62.0]),
        PAVING,
        13.5,
        Some((([12.0, 24.0], [-90.0, -72.0]), 20.0)),
        4.1,
    ),
    ("east-stores", ([28.0, 45.4], [-96.0, -66.0]), PAVING, 17.0, None, 3.8),
    (
        "hill-west",
        ([-58.0, -46.0], [-98.0, -74.0]),
        PAVING,
        17.5,
        Some((([-58.0, -49.0], [-96.0, -80.0]), 26.0)),
        3.6,
    ),
    (
        "hill-corner",
        ([-58.0, -41.0], [-126.0, -106.0]),
        HILL,
        12.6,
        Some((([-55.0, -45.0], [-126.0, -110.0]), 19.0)),
        3.1,
    ),
    ("hill-middle", ([-36.8, -26.2], [-126.0, -112.4]), HILL, 9.4, None, 2.9),
    (
        "hill-east",
        ([-13.4, -1.6], [-128.0, -113.2]),
        HILL,
        15.8,
        Some((([-13.4, -6.0], [-128.0, -116.0]), 21.0)),
        3.3,
    ),
];

pub fn build(draft: &mut Draft) {
    // A workaround for the view, not a rule of the architecture. Above its third storey, this house
    // stands back by 3.2 m from the lane, because the player camera passes through its wall. P1.7D
    // has to make the former house work, then give it back: without these lines down to the corner
    // house, `no_house_passes_right_in_front_of_the_camera_of_the_lane` fails.
    draft.withdraw("north-house/mass");
    draft
        .owner("north-house", 1)
        .mass("mass/0", [-14.0, 6.0], [-60.0, -44.0], [1.9, 12.1], 3.4)
        .mass("mass/1", [-14.0, 6.0], [-56.8, -44.0], [12.1, 20.4], 3.4)
        .mass("mass/2", [-14.0, 0.0], [-56.8, -46.4], [20.4, 27.2], 3.4);
    corner_house(draft);
    for &(name, plan, foot, high, upper, storey) in BLOCKS {
        draft.owner(name, 0);
        raised(draft, "mass/0", plan, [foot, high], storey);
        if let Some(((x, z), peak)) = upper {
            draft.mass("mass/1", x, z, [high, peak], storey * 0.94);
        }
    }
    // The line enters a tower at the top of the hill.
    draft.owner("terminus", 0);
    raised(draft, "mass/0", ([-27.0, -10.6], [-142.0, -122.0]), [HILL, 27.0], 4.2);
    draft.mass("mass/1", [-24.0, -12.0], [-140.0, -124.0], [27.0, 43.0], 3.9);
    draft.owner("far-hill", 0).site.fill(
        "ground",
        Role::Foundation,
        [-120.0, 46.0],
        [-170.0, -130.0],
        [ROCK, HILL],
    );
    draft.mass("mass/0", [-58.0, -34.0], [-160.0, -138.0], [HILL, 31.0], 4.0);
    draft.mass("mass/1", [0.0, 24.0], [-158.0, -134.0], [HILL, 38.0], 4.4);
}

/// Older than the street. Each stretch of its front dates from another plot.
fn corner_house(draft: &mut Draft) {
    draft.owner("corner", 0).envelope(&[
        ([-6.6, 3.0], [-82.6, -60.0], [ROCK, 8.2]),
        ([-3.4, 3.0], [-82.6, -60.0], [8.2, 12.0]),
    ]);
    draft
        .site
        // From south to north, the house is on the right.
        .front(
            "front/0",
            Role::Volume,
            ([-5.0, -60.0], [-4.2, -65.6]),
            -1.9,
            [ROCK, 5.7],
            &[opening(1.2, 0.9, [0.2, 1.9], 0.2), opening(3.2, 1.4, [-2.5, 0.4], 0.25)],
        )
        .front(
            "front/1",
            Role::Volume,
            ([-4.2, -65.6], [-6.6, -72.0]),
            -2.8,
            [ROCK, 4.9],
            &[opening(1.5, 1.2, [-2.9, -0.3], 0.25), opening(3.6, 2.0, [-3.2, 0.6], 0.25)],
        )
        .fill("front/2", Role::Volume, [-6.6, -3.4], [-75.92, -72.0], [ROCK, 2.6])
        .front(
            "front/3",
            Role::Volume,
            ([-6.6, -75.92], [-5.4, -79.0]),
            -2.6,
            [ROCK, 4.1],
            &[opening(1.7, 1.2, [-4.1, -1.5], 0.25)],
        )
        .front(
            "front/4",
            Role::Volume,
            ([-5.4, -79.0], [-6.6, -82.6]),
            -3.0,
            [ROCK, 3.3],
            &[opening(1.1, 0.9, [-2.6, -1.2], 0.2), opening(2.7, 1.0, [-4.1, -1.8], 0.25)],
        );
    // Behind the corner where both fronts turn away.
    draft.site.fill("joint", Role::Volume, [-4.6, -3.4], [-80.5, -77.5], [ROCK, 3.2]);
    raised(draft, "back", ([-3.4, 3.0], [-82.6, -60.0]), [-0.5, 7.4], 3.4);
}
