//! Where the area of a storey goes. Every point is counted once.

use crate::contract::clearance::cells;
use crate::contract::envelope::{Envelope, Purpose, Reserve};
use crate::structure::Structure;
use crate::surface::WalkMap;

/// Areas of one storey, in square meters. The parts add up to the gross area.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Account {
    /// Area inside the outline of the building.
    pub gross: f32,
    /// Walls, columns, and solid masses.
    pub structure: f32,
    /// Floors that can be reached on foot today.
    pub walkable: f32,
    /// Interiors kept for later.
    pub reserved: f32,
    pub shafts: f32,
    pub voids: f32,
    /// Neither used nor promised.
    pub unassigned: f32,
}

/// Counts the area of a storey between two finished floors. A point belongs to what is found
/// at `cut` above its floor, as in an architect's plan: solids first, then walkways, then
/// reserved volumes.
#[must_use]
pub fn account(
    envelope: &Envelope,
    (floor, next): (f32, f32),
    cut: f32,
    structure: &Structure,
    map: &WalkMap,
    reserves: &[Reserve],
    spacing: f32,
) -> Account {
    let mut out = Account::default();
    let level = floor + cut;
    for outline in envelope.plan_at(level) {
        let points = cells(outline, spacing);
        let share = outline.area() / points.len().max(1) as f32;
        for p in points {
            out.gross += share;
            let walked = map.surfaces().iter().any(|s| {
                let y = s.height_at(p);
                (floor - 0.05..next - 0.05).contains(&y) && s.boundary.contains(p, 0.0)
            });
            let solid = structure.solids().blocks_body(p, 0.01, level - 0.01, level + 0.01);
            let kept = reserves
                .iter()
                .find(|r| r.base <= level && level < r.top() && r.outline.contains(p, 0.0));
            // A flight that passes the level of the cut is a stair, not a wall.
            let bin = match (walked, solid, kept.map(|r| r.purpose)) {
                (true, ..) => &mut out.walkable,
                (_, true, _) => &mut out.structure,
                (_, _, Some(Purpose::Interior)) => &mut out.reserved,
                (_, _, Some(Purpose::Shaft)) => &mut out.shafts,
                (_, _, Some(Purpose::Void)) => &mut out.voids,
                _ => &mut out.unassigned,
            };
            *bin += share;
        }
    }
    out
}
