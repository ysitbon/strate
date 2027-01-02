//! Opens the room in use at the top of its own storey.
//!
//! The height comes from the slab above this room: not from the building, nor from the distance
//! between two storeys somewhere else. Walls stand whole up to it. What lies above it leaves for
//! the wing that the room is in, and the slab itself opens over this room only, so that the next
//! rooms stay closed. Nothing here knows where the camera is.

use std::collections::{BTreeMap, BTreeSet};

use bevy::prelude::*;
use strate_core::geometry::{ConvexPolygon, OrientedBox};
use strate_core::id::SpaceId;
use strate_core::space::Space;
use strate_core::structure::{Part, Role};
use strate_core::surface::WalkMap;

use crate::study::blocks::{BlockId, Blocks, Kind};
use crate::verdict::Masses;

/// The declared height of a room stops at its lowest beam. Its slab is not lower than this under
/// it, in meters.
const SLACK: f32 = 0.1;
/// Share of a room that a slab has to cover to be its ceiling.
const COVERS: f32 = 0.15;
/// Two elevations closer than this are the same face of a slab, in meters.
const FACE: f32 = 0.05;
/// What starts this little above the ceiling is a part of it: the slab, and its paving.
const CEILING: f32 = 0.5;
/// The frame that carries the ceiling hangs at most this far under it, in meters.
const FRAME: f32 = 0.7;
/// A part that reaches into the room by less than this is beside it, in meters.
const BESIDE: f32 = 0.2;
/// The landing at the end of a flight shows once the climb left is shorter than this, in meters.
/// From further down it would stand between the camera and the figure.
const ARRIVAL: f32 = 1.5;
/// The same on the way down.
const DEPARTURE: f32 = 1.8;

/// What a part does while a room of its wing is in use.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Fate {
    Gone,
    /// Ends at this elevation.
    Cut(f32),
    /// Only the sections above the room leave.
    Opened,
}

/// The room in use, and where it is cut.
#[derive(Clone, Debug, PartialEq)]
pub struct Room {
    pub space: SpaceId,
    /// Building, then the wing of it that opens.
    pub building: BlockId,
    pub wing: BlockId,
    /// Underside of the slab above. Infinite under the last roof if it has none.
    pub ceiling: f32,
    outline: ConvexPolygon,
}

impl Room {
    pub fn of(space: &Space, map: &WalkMap, masses: &Masses, blocks: &Blocks) -> Option<Self> {
        let floors = || space.floors.iter().filter_map(|id| map.surface(*id));
        let base = floors().map(|s| s.elevation_range().0).fold(f32::MAX, f32::min);
        let area = space.outline.area();
        let lowest = base + space.height - SLACK;
        let over = |(i, part): (usize, &Part)| {
            let level = part.surface.and_then(|id| map.surface(id)).is_none_or(|s| s.is_flat());
            let wide = matches!(part.role, Role::Slab | Role::Deck | Role::Volume);
            let under = part.shape.bounds().min.y;
            if !level || !wide || under < lowest {
                return None;
            }
            let both = part.shape.footprint()?.intersection(&space.outline)?;
            Some((under, i, both.area()))
        };
        let mut above: Vec<(f32, usize, f32)> =
            masses.structure.parts().enumerate().filter_map(over).collect();
        above.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        // Several slabs side by side make one ceiling.
        let slab = (0..above.len()).find(|&n| {
            let same = above[n..].iter().take_while(|o| o.0 < above[n].0 + CEILING);
            same.map(|o| o.2).sum::<f32>() > COVERS * area
        });
        let slab = slab.map(|n| above[n]);
        let own = || floors().flat_map(|s| blocks.floor(s.id)).copied();
        let home = own().chain(slab.iter().map(|s| s.1));
        let home = home.filter_map(|i| {
            let building = blocks.building(i)?;
            let wing = blocks.of_part(i, Some(building))?;
            (blocks.get(building).kind == Kind::Building).then_some((building, wing))
        });
        let (building, wing) = home.into_iter().next()?;
        Some(Self {
            space: space.id,
            building,
            wing,
            ceiling: slab.map_or(f32::INFINITY, |s| s.0),
            outline: space.outline.clone(),
        })
    }

    /// Whether a piece of the ceiling lies over the room.
    pub fn is_under(&self, piece: &OrientedBox) -> bool {
        let inner = self.outline.offset(-BESIDE);
        let inner = inner.as_ref().unwrap_or(&self.outline);
        piece.footprint().is_some_and(|f| f.intersection(inner).is_some())
    }

    /// What every part of the wing does. Those that stay whole are left out.
    ///
    /// `kept` lists the floors in use with their rails: a flight goes on through the slab above.
    pub fn fates(
        &self,
        masses: &Masses,
        blocks: &Blocks,
        kept: &BTreeSet<usize>,
    ) -> BTreeMap<usize, Fate> {
        let assembly = &masses.assembly;
        let mut fates = BTreeMap::new();
        if self.ceiling == f32::INFINITY {
            return fates;
        }
        let parts: Vec<&Part> = masses.structure.parts().collect();
        let fate = |i: usize| {
            let (part, bounds) = (parts[i], parts[i].shape.bounds());
            if bounds.max.y <= self.ceiling + FACE {
                let frame = part.role == Role::Beam && bounds.min.y > self.ceiling - FRAME;
                let over = || {
                    let at = part.shape.center;
                    self.outline.inside_distance(Vec2::new(at.x, at.z)) > BESIDE
                };
                return (frame && over()).then_some(Fate::Opened);
            }
            if bounds.min.y < self.ceiling - FACE {
                return Some(Fate::Cut(self.ceiling));
            }
            let slab = matches!(part.role, Role::Slab | Role::Deck | Role::Volume);
            let low = bounds.min.y < self.ceiling + CEILING && bounds.max.y < self.ceiling + FRAME;
            Some(if slab && low { Fate::Opened } else { Fate::Gone })
        };
        let members = &blocks.get(self.wing).parts;
        for &i in members.iter().filter(|i| !kept.contains(i)) {
            let host = assembly.host(i);
            let fate = match fate(host) {
                _ if host == i || kept.contains(&host) => fate(i),
                Some(Fate::Gone) => Some(Fate::Gone),
                _ => fate(i),
            };
            if let Some(fate) = fate {
                fates.insert(i, fate);
            }
        }
        let gone: Vec<usize> =
            fates.iter().filter(|(_, f)| **f == Fate::Gone).map(|(i, _)| *i).collect();
        let stays = |support: usize, _| fates.get(&support) != Some(&Fate::Gone);
        let floating = assembly.left_floating(&gone, stays);
        for i in floating.into_iter().filter(|i| !kept.contains(i)) {
            fates.insert(i, Fate::Gone);
        }
        fates
    }

    /// Whether the landing at the end of a flight is close enough to show.
    pub fn shows(climb: f32, shown: bool) -> bool {
        climb < if shown { DEPARTURE } else { ARRIVAL }
    }
}
