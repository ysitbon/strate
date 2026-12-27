//! The city beyond the section: the ground it stands on, a canal, and what shows past the roofs.

use strate_core::structure::Role;

use super::court;
use super::draft::{Draft, PAVING};
use crate::site::{Span, vary};

const DEEP: f32 = -30.0;
/// Bed of the canal at the end of the lower street.
const WATER: f32 = -9.0;
const QUAY: f32 = 46.0;

/// Plan, height, and height of a second volume set back on top of the first.
type Block = (&'static str, Span, Span, f32, f32);

const BLOCKS: &[Block] = &[
    ("north-1", [-40.0, -16.0], [-92.0, -76.0], 32.0, 44.0),
    ("north-2", [-12.0, 8.0], [-86.0, -64.0], 24.0, 38.0),
    ("north-3", [10.0, 30.0], [-90.0, -64.0], 41.0, 52.0),
    ("north-4", [34.0, 45.4], [-62.0, -44.0], 19.0, 28.0),
    ("north-5", [-70.0, -44.0], [-96.0, -78.0], 22.0, 30.0),
    ("back-1", [34.0, 45.4], [-40.0, -18.0], 21.0, 27.0),
    ("west-1", [-108.0, -86.0], [-70.0, -40.0], 28.0, 40.0),
    ("west-2", [-110.0, -86.0], [-36.0, -8.0], 20.0, 31.0),
    ("west-3", [-106.0, -86.0], [-4.0, 26.0], 26.0, 34.0),
    ("south-1", [-80.0, -52.0], [32.0, 52.0], 15.0, 22.0),
    ("south-2", [-48.0, -18.0], [32.0, 50.0], 19.0, 24.0),
    ("south-3", [-14.0, 12.0], [30.0, 48.0], 14.0, 20.0),
    ("south-4", [16.0, 44.0], [26.0, 46.0], 12.0, 17.0),
    ("quay-1", [62.0, 82.0], [-60.0, -34.0], 18.0, 29.0),
    ("quay-2", [62.0, 80.0], [-30.0, -6.0], 13.0, 21.0),
    ("quay-3", [62.0, 84.0], [8.0, 34.0], 10.0, 16.0),
];

pub fn build(draft: &mut Draft) {
    let site = &mut draft.owner("ground", 0).site;
    // The courtyard is dug into the made ground.
    let pit = [court::Z[0] - 16.4, court::BANK];
    for (name, x, z, top) in [
        ("west", [-120.0, -14.0], [-100.0, 60.0], PAVING),
        ("south", [-14.0, QUAY], [pit[1], 60.0], PAVING),
        ("court", [-14.0, 14.0], pit, court::BED),
        ("east", [14.0, QUAY], [-60.0, pit[1]], PAVING),
        ("north", [-14.0, QUAY], [-100.0, pit[0]], PAVING),
        ("canal", [QUAY, 60.0], [-100.0, 60.0], WATER),
        ("far", [60.0, 100.0], [-100.0, 60.0], PAVING),
    ] {
        // Bare ground shows wherever a building has left the view.
        site.fill(name, Role::Foundation, x, z, [DEEP, top - 0.1]).fill(
            &format!("{name}/surface"),
            Role::Slab,
            x,
            z,
            [top - 0.1, top],
        );
    }
    site.fill("track", Role::Slab, [-22.0, -14.0], [-46.0, court::BANK], [PAVING, 0.0])
        .fill("track/turn", Role::Slab, [-22.0, -18.4], court::TERRACE.1, [PAVING, 0.0])
        .fill("quay/kerb", Role::Trim, [QUAY - 0.5, QUAY], [-60.0, -0.2], [PAVING, 0.4]);
    for i in 0..9_u8 {
        let z = -56.0 + 12.0 * f32::from(i);
        let pier = format!("quay/buttress/{i}");
        site.fill(&pier, Role::Volume, [QUAY, QUAY + 0.8], [z - 0.6, z + 0.6], [WATER, -1.2]);
    }
    for &(name, x, z, high, peak) in BLOCKS {
        block(draft, name, x, z, high, peak);
    }
}

fn block(draft: &mut Draft, name: &str, x: Span, z: Span, high: f32, peak: f32) {
    let owner = format!("skyline/{name}");
    let pick = |what: &str| vary(&format!("{owner}/{what}"));
    let storey = 3.2 + 1.4 * pick("storey");
    let inset = |s: Span, a: f32, b: f32| {
        let length = s[1] - s[0];
        [s[0] + length * a, s[1] - length * b]
    };
    let upper = (
        inset(x, 0.08 + 0.2 * pick("a"), 0.08 + 0.2 * pick("b")),
        inset(z, 0.06 + 0.2 * pick("c"), 0.08 + 0.2 * pick("d")),
    );
    draft.owner(&owner, 0).mass("mass/0", x, z, [PAVING, high], storey).mass(
        "mass/1",
        upper.0,
        upper.1,
        [high, peak],
        storey * 0.9,
    );
}
