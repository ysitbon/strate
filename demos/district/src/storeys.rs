//! The storeys of a building and where their area goes.

use strate_core::contract::{Account, Envelope, Purpose, account};
use strate_core::surface::Surface;

use crate::district::District;

/// Height above a floor at which its plan is drawn and its area is divided.
pub const CUT: f32 = 1.2;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Storey {
    pub floor: f32,
    pub account: Account,
}

impl District {
    /// Storeys of a building from the ground up, each one up to the next floor. A bridge has
    /// none of its own.
    #[must_use]
    pub fn storeys(&self, envelope: &Envelope) -> Vec<Storey> {
        if envelope.name == "bridge" {
            return Vec::new();
        }
        let floors = self.floors(envelope);
        let top = envelope.tiers.iter().map(|t| t.top).fold(f32::MIN, f32::max);
        let nexts = floors.iter().skip(1).copied().chain([top]);
        let storey = |(&floor, next)| {
            let (structure, reserves) = (&self.structure, &self.program.reserves);
            let account = account(envelope, (floor, next), CUT, structure, &self.map, reserves);
            Storey { floor, account }
        };
        floors.iter().zip(nexts).map(storey).collect()
    }

    /// Finished floors of a building: its reserved rooms, and every flat room one can enter.
    fn floors(&self, envelope: &Envelope) -> Vec<f32> {
        let kept = self.program.reserves.iter().filter(|r| {
            r.purpose == Purpose::Interior && r.owner.as_deref() == Some(envelope.name.as_str())
        });
        // Landings and catwalks are no storeys.
        let least = 0.03 * envelope.tiers[0].outline.area();
        let rooms = self.map.surfaces().iter().filter(|s| {
            let landing = s.name.ends_with("/half");
            s.is_flat() && !landing && s.boundary.area() > least && stands_in(envelope, s)
        });
        let rooms = rooms.map(|s| s.elevation_range().0);
        let mut out: Vec<f32> = kept.map(|r| r.base).chain(rooms).collect();
        out.sort_by(f32::total_cmp);
        out.dedup_by(|a, b| (*a - *b).abs() < 0.5);
        out
    }
}

/// Whether a floor lies mostly inside a building. A long street through it counts as well.
#[must_use]
pub fn stands_in(envelope: &Envelope, surface: &Surface) -> bool {
    let level = surface.center().y + 0.5;
    let shared = |outline| surface.boundary.intersection(outline).map_or(0.0, |s| s.area());
    envelope.plan_at(level).map(shared).sum::<f32>() > 0.5 * surface.boundary.area().min(40.0)
}
