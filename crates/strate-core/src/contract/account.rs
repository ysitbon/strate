//! Where the area of a storey goes. Every point is counted once.

use crate::contract::capacity::{between, section, total};
use crate::contract::cover::{parts_over, remove};
use crate::contract::envelope::{Envelope, Purpose, Reserve};
use crate::geometry::ConvexPolygon;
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

/// Divides the area of a storey between two finished floors. A place belongs to what is found
/// at `cut` above its floor, as in an architect's plan: walkways first, then solids, then
/// reserved volumes.
///
/// Shapes are cut out of the outline one after the other, so nothing is counted twice and the
/// result depends on no grid.
#[must_use]
pub fn account(
    envelope: &Envelope,
    (floor, next): (f32, f32),
    cut: f32,
    structure: &Structure,
    map: &WalkMap,
    reserves: &[Reserve],
) -> Account {
    let mut out = Account::default();
    let level = floor + cut;
    for outline in envelope.plan_at(level) {
        out.gross += outline.area();
        let mut left = vec![outline.clone()];
        let mut take = |shapes: &mut dyn Iterator<Item = ConvexPolygon>| {
            let before = total(&left);
            shapes.for_each(|shape| remove(&mut left, &shape));
            before - total(&left)
        };
        // A flight that passes the level of the cut is a stair, not a wall.
        let storey = (floor - 0.05, next - 0.05);
        let walked = map.surfaces().iter();
        out.walkable += take(&mut walked.filter_map(|s| between(s, s.boundary.clone(), storey)));
        let near = parts_over(structure, outline, (level - 0.01, level + 0.01));
        out.structure += take(&mut near.filter_map(|p| section(p, level)));
        let kept = |purpose: Purpose| {
            let here = reserves.iter().filter(move |r| r.purpose == purpose);
            here.filter(|r| r.base <= level && level < r.top()).map(|r| r.outline.clone())
        };
        out.reserved += take(&mut kept(Purpose::Interior));
        out.shafts += take(&mut kept(Purpose::Shaft));
        out.voids += take(&mut kept(Purpose::Void));
        out.unassigned += total(&left);
    }
    out
}
