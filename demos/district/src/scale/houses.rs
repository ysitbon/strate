//! Neighbors that hold both streets and the courtyard. They lean on each other.
//!
//! Their street floors are real rooms kept for later. Above them they are closed masses.

use strate_core::structure::Role;

use super::court;
use super::draft::{Draft, PAVING, SLAB, Side};
use super::streets::HIGH;
use crate::site::Span;

/// A closed volume above the street floor, with its own storey height.
type Mass = (Span, Span, Span, f32);

struct House {
    name: &'static str,
    era: u8,
    /// Extent of the street floor.
    plan: (Span, Span),
    /// Finished floor and top of the slab above it.
    street: Span,
    front: Side,
    cuts: &'static [f32],
    above: &'static [Mass],
}

const HOUSES: &[House] = &[
    House {
        name: "corner-house",
        era: 1,
        plan: ([24.0, 34.0], [-26.0, 0.0]),
        street: [0.0, 4.2],
        front: Side::South,
        cuts: &[29.0],
        above: &[
            ([24.0, 34.0], [-26.0, 0.0], [4.2, 13.8], 3.2),
            ([24.0, 34.0], [-26.0, -6.0], [13.8, 23.4], 3.2),
        ],
    },
    House {
        name: "quay-house",
        era: 0,
        plan: ([34.0, 45.4], [-18.0, 0.0]),
        street: [0.0, 5.2],
        front: Side::South,
        cuts: &[37.8, 41.6],
        above: &[
            ([34.0, 45.4], [-18.0, 0.0], [5.2, 12.8], 3.8),
            ([34.0, 42.0], [-18.0, -3.0], [12.8, 16.6], 3.8),
        ],
    },
    House {
        name: "east-wing",
        era: 1,
        plan: ([14.0, 30.0], [-44.0, -26.0]),
        street: [0.0, 4.4],
        front: Side::South,
        cuts: &[19.0, 24.6],
        above: &[
            ([14.0, 30.0], [-44.0, -26.0], [4.4, 14.6], 3.4),
            ([20.0, 30.0], [-44.0, -30.0], [14.6, 21.4], 3.4),
        ],
    },
    House {
        name: "kiosk-row",
        era: 2,
        plan: ([16.0, 31.0], [7.0, 20.0]),
        street: [0.0, 4.0],
        front: Side::North,
        cuts: &[20.6, 25.6],
        above: &[
            ([16.0, 31.0], [7.0, 20.0], [4.0, 7.0], 3.0),
            ([20.6, 31.0], [7.0, 20.0], [7.0, 13.0], 3.0),
            ([23.6, 31.0], [9.4, 20.0], [13.0, 19.0], 3.0),
        ],
    },
    House {
        name: "chandlery",
        era: 0,
        plan: ([31.0, 45.4], [7.0, 22.0]),
        street: [0.0, 5.0],
        front: Side::North,
        cuts: &[35.8, 40.6],
        above: &[
            ([31.0, 45.4], [7.0, 22.0], [5.0, 14.6], 4.8),
            ([33.4, 45.4], [10.0, 22.0], [14.6, 24.2], 4.8),
        ],
    },
    // South of the upper street. Their street floor is up there.
    House {
        name: "high-west",
        era: 2,
        plan: ([-14.0, -2.0], [12.8, 27.0]),
        street: [HIGH, HIGH + 3.9],
        front: Side::North,
        cuts: &[-8.6],
        above: &[
            ([-14.0, -2.0], [12.8, 27.0], [HIGH + 3.9, 27.4], 3.25),
            ([-14.0, -5.0], [16.0, 27.0], [27.4, 33.9], 3.25),
        ],
    },
    House {
        name: "high-middle",
        era: 1,
        plan: ([-2.0, 5.0], [12.8, 26.0]),
        street: [HIGH, HIGH + 4.2],
        front: Side::North,
        cuts: &[1.4],
        above: &[([-2.0, 5.0], [14.6, 26.0], [HIGH + 4.2, 24.2], 3.0)],
    },
    House {
        name: "yard-house",
        era: 1,
        plan: ([5.0, 16.0], [15.0, 27.0]),
        street: [0.0, 4.4],
        front: Side::North,
        cuts: &[10.4],
        above: &[([5.0, 16.0], [15.0, 27.0], [4.4, 10.4], 3.0)],
    },
];

pub fn build(draft: &mut Draft) {
    for house in HOUSES {
        raise(draft, house);
    }
    south_row(draft);
    north_block(draft);
}

fn raise(draft: &mut Draft, house: &House) {
    let (x, z) = house.plan;
    let [floor, ceiling] = house.street;
    let top = |above: &[Mass]| above.iter().map(|m| m.2[1]).fold(ceiling, f32::max);
    let mut tiers = vec![(x, z, [PAVING, ceiling])];
    tiers.extend(house.above.iter().map(|&(x, z, y, _)| (x, z, y)));
    if let Some(last) = tiers.last_mut() {
        last.2[1] = top(house.above) + 0.6;
    }
    draft.owner(house.name, house.era).envelope(&tiers);
    // Whatever stands below the upper street belongs to the slope of the old embankment.
    let bottom = if floor > 0.0 {
        let y = [PAVING, floor - 0.5];
        draft.site.fill("base", Role::Volume, x, z, y).facade("base/skin", x, z, y, 3.0, 4.2);
        floor - 0.5
    } else {
        PAVING
    };
    draft.row("street", (x, z), (bottom, floor, ceiling), house.cuts, house.front);
    for (i, &(x, z, y, storey)) in house.above.iter().enumerate() {
        draft.mass(&format!("mass/{i}"), x, z, y, storey);
    }
}

/// The row that carries the upper street on its roofs.
fn south_row(draft: &mut Draft) {
    for (name, x, cuts) in
        [("south-row/west", [-14.0, -4.0], [-9.2]), ("south-row/east", [-4.0, 5.0], [0.4])]
    {
        let z = [7.0, 12.8];
        draft.owner(name, 0).envelope(&[(x, z, [PAVING, HIGH + 1.1])]);
        draft.row("street", (x, z), (PAVING, 0.0, 4.2), &cuts, Side::North);
        let skin = [HIGH - 1.3, HIGH - 0.5];
        draft.site.fill("mass", Role::Volume, x, [7.0, 12.8], [4.2, HIGH - 0.5]).fill(
            "cornice",
            Role::Trim,
            x,
            [6.7, 7.0],
            skin,
        );
        let bays = ((x[1] - x[0]) / 3.0) as u8;
        for i in 0..bays {
            let bay = x[0] + (x[1] - x[0]) * (f32::from(i) + 0.5) / f32::from(bays);
            let column = [bay - 0.25, bay + 0.25];
            let part = format!("pilaster/{i}");
            draft.site.fill(&part, Role::Trim, column, [6.8, 7.0], [4.2, HIGH - 1.3]);
        }
    }
}

/// Closes the courtyard to the north, and lets a way out through its ground floor.
fn north_block(draft: &mut Draft) {
    let z = [-60.0, -44.0];
    let arch = court::ARCH;
    let head = court::FLOOR + 3.6;
    // The plinth meets the paving. The masses above stand back by the depth of their facade.
    let foot = [z[0], court::Z[0]];
    draft
        .owner("north-house", 1)
        .envelope(&[([-14.0, 6.0], z, [court::BED, 21.0]), ([-14.0, 0.0], z, [21.0, 27.8])]);
    draft.site.fill("base/west", Role::Volume, [-14.0, arch[0]], foot, [court::BED, head]).fill(
        "base/east",
        Role::Volume,
        [arch[1], 6.0],
        foot,
        [court::BED, head],
    );
    draft.mass("mass/0", [-14.0, 6.0], z, [head, 20.4], 3.4).mass(
        "mass/1",
        [-14.0, 0.0],
        [-60.0, -46.4],
        [20.4, 27.2],
        3.4,
    );
    draft
        .owner("north-tower", 2)
        .envelope(&[([6.0, 28.0], z, [court::BED, 24.0]), ([9.0, 24.0], z, [24.0, 37.6])]);
    draft.site.fill("base", Role::Volume, [6.0, 28.0], z, [court::BED, 2.0]);
    draft.mass("mass/0", [6.0, 28.0], z, [2.0, 24.0 - SLAB], 3.6).mass(
        "mass/1",
        [9.0, 24.0],
        [-60.0, -47.0],
        [24.0 - SLAB, 37.0],
        3.3,
    );
}
