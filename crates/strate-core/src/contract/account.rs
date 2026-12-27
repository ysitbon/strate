//! Where the area of a storey goes. Every point is counted once.
//!
//! An account cuts a whole storey at one level and divides what it finds. A
//! [`Capacity`](crate::contract::Capacity) looks at one reserved room from its floor up to its
//! ceiling. The two agree only as long as nothing in a room ends below the cut: a low bench
//! takes usable area but does not appear in the account.

use std::iter::Sum;

use crate::contract::capacity::{between, section, total};
use crate::contract::cover::{parts_over, remove};
use crate::contract::envelope::{Envelope, Purpose, Reserve};
use crate::geometry::ConvexPolygon;
use crate::structure::Structure;
use crate::surface::WalkMap;

/// Areas of one storey in square meters. The categories exclude each other, in the order in
/// which they are listed here after the gross area, and add up to it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Account {
    /// Area inside the outline of the building, up to the outer faces of its walls.
    pub gross: f32,
    /// Walkways between this floor and the next, flights and landings included.
    pub walkable: f32,
    /// Walls, columns, and solid masses at the level of the cut.
    pub structure: f32,
    /// Interiors kept for later, without the solids in them.
    pub reserved: f32,
    /// Shafts, without the flights and landings in them.
    pub shafts: f32,
    /// Volumes that have to stay empty.
    pub voids: f32,
    /// Neither used nor promised, such as the depth between a wall and the room behind it.
    pub unassigned: f32,
}

impl Account {
    /// Sum of every category. It equals the gross area up to rounding.
    #[must_use]
    pub fn divided(&self) -> f32 {
        self.walkable + self.structure + self.reserved + self.shafts + self.voids + self.unassigned
    }
}

impl Sum for Account {
    fn sum<I: Iterator<Item = Self>>(accounts: I) -> Self {
        accounts.fold(Self::default(), |a, b| Self {
            gross: a.gross + b.gross,
            walkable: a.walkable + b.walkable,
            structure: a.structure + b.structure,
            reserved: a.reserved + b.reserved,
            shafts: a.shafts + b.shafts,
            voids: a.voids + b.voids,
            unassigned: a.unassigned + b.unassigned,
        })
    }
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
