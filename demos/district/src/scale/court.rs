//! The courtyard: half a storey below the street, closed by four masses, seen from three levels.

use strate_core::structure::Role;

use super::draft::{Draft, PAVING, SKY};
use crate::program::PUBLIC;
use crate::site::Span;
use crate::ways::{Edging, Ways};

/// Elevation of its floor: half a residential storey under the lower street.
pub const FLOOR: f32 = -1.7;
/// Top of the ground under its paving.
pub const BED: f32 = FLOOR + PAVING;
pub const X: Span = [-13.6, 13.6];
pub const Z: Span = [-43.6, -29.9];
/// Head of the bank between the terrace and the floor.
pub const BANK: f32 = -27.2;
pub const TERRACE: (Span, Span) = ([-14.0, 14.0], [BANK, -24.0]);
const STEPS: Span = [-6.0, -1.0];
/// Way out to the north, through the ground floor of the block there.
pub const ARCH: Span = [-9.0, -5.0];
/// The boiler house takes the east side.
const BOILER: Span = [5.8, 13.6];

pub fn lay_out(ways: &mut Ways) {
    ways.plate("court/terrace", TERRACE.0, TERRACE.1, 0.0, Edging::Parapet);
    ways.plate("court/floor", [X[0], BOILER[0]], Z, FLOOR, Edging::None);
    ways.plate("court/arch", ARCH, [-48.0, Z[0]], FLOOR, Edging::None).clear = 3.4;
    let middle = (STEPS[0] + STEPS[1]) * 0.5;
    ways.strip(
        "court/steps",
        ("court/terrace", "court/floor"),
        [middle, 0.0, TERRACE.1[0]],
        [middle, FLOOR, Z[1]],
        STEPS[1] - STEPS[0],
        Edging::Rail,
    );
    ways.plan.link("court/floor", "court/arch");
}

pub fn build(draft: &mut Draft) {
    draft.owner("court", 0);
    draft
        .void("light", [X[0], BOILER[0]], Z, [FLOOR, SKY])
        .void("well", [16.6, 23.8], [-25.4, -15.6], [0.0, SKY])
        .void("to-north", ARCH, [-60.0, -48.6], [FLOOR, FLOOR + 3.4]);
    // Planted banks on both sides of the steps.
    let bank = [Z[1], TERRACE.1[0]];
    draft
        .site
        .fill("bank/west", Role::Volume, [-14.0, STEPS[0] - 0.3], bank, [BED, -0.6])
        .fill("bank/east", Role::Volume, [STEPS[1] + 0.3, 14.0], bank, [BED, -0.6])
        .fill("edge/west", Role::Wall, [-14.0, X[0]], Z, [BED, 0.5])
        .fill("well/paving", Role::Slab, [16.0, 24.0], [-26.0, -15.0], [PAVING, 0.0])
        .fill("arch/gate", Role::Trim, ARCH, [-48.3, -48.15], [FLOOR, FLOOR + 3.4]);

    // It heated the whole block. The stack is the landmark of the courtyard.
    draft
        .owner("boiler", 0)
        .envelope(&[(BOILER, Z, [BED, 2.2]), ([7.8, 12.2], [-40.4, -36.0], [2.2, 38.0])]);
    draft
        .site
        .fill("house", Role::Volume, [BOILER[0], 13.6], [-43.6, -29.9], [BED, 1.6])
        .fill("cornice", Role::Slab, [BOILER[0], 13.6], [-43.6, -29.7], [1.6, 2.0])
        .fill("stack/base", Role::Volume, [8.0, 12.0], [-40.2, -36.2], [2.0, 5.4])
        .drum("stack", Role::Volume, (10.0, -38.2), 1.6, [5.4, 36.4])
        .drum("stack/ring", Role::Trim, (10.0, -38.2), 1.9, [30.0, 30.7])
        .drum("stack/lip", Role::Trim, (10.0, -38.2), 1.9, [36.4, 37.2]);
    for (i, z) in [-42.4, -34.6, -31.6].into_iter().enumerate() {
        let vent = format!("vent/{i}");
        draft.site.fill(&vent, Role::Volume, [7.2, 9.0], [z, z + 1.0], [2.0, 2.9]);
    }
    draft.owner("court", 0).entrance("north", ["court/floor", "court/arch"], PUBLIC).entrance(
        "steps",
        ["court/terrace", "court/steps"],
        PUBLIC,
    );
}
