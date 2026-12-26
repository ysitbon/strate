//! S6: thresholds, access, and shells agree before and after a rebuild.

use glam::Vec2;

use crate::contract::cover::{remove, stretches};
use crate::contract::envelope::Envelope;
use crate::geometry::OrientedBox;
use crate::id::{PartId, PassageId, PortalId, SurfaceId};
use crate::structure::Structure;
use crate::surface::{Access, WalkMap};

/// Something that a person would notice after a rebuild.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Drift {
    /// The floor is gone, or was renamed.
    LostFloor(SurfaceId),
    LostThreshold(PortalId),
    /// Farthest move of an end of the threshold, in meters.
    MovedThreshold(PortalId, f32),
    /// A passage opened, closed, or disappeared.
    Access(PassageId, Option<Access>),
}

/// Compares two states of one world. Additions are not reported.
#[must_use]
pub fn drifts(before: &WalkMap, after: &WalkMap, tolerance: f32) -> Vec<Drift> {
    let floors = before.surfaces().iter().map(|s| s.id);
    let mut out: Vec<Drift> =
        floors.filter(|id| after.surface(*id).is_none()).map(Drift::LostFloor).collect();
    for portal in before.portals() {
        let Some(now) = after.portal(portal.id) else {
            out.push(Drift::LostThreshold(portal.id));
            continue;
        };
        // The two sides of a portal carry no order, so neither do its ends.
        let apart = |ends: [glam::Vec3; 2]| {
            ends[0].distance(portal.ends[0]).max(ends[1].distance(portal.ends[1]))
        };
        let moved = apart(now.ends).min(apart([now.ends[1], now.ends[0]]));
        if moved > tolerance {
            out.push(Drift::MovedThreshold(portal.id, moved));
        }
    }
    for passage in before.passages() {
        let now = after.passage_access(passage.id);
        if now != before.passage_access(passage.id) {
            out.push(Drift::Access(passage.id, now));
        }
    }
    out
}

/// A part that leaves the volume its building claims.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Overhang {
    pub part: PartId,
    /// Farthest distance to the envelope in plan, in meters. Infinite above or below it.
    pub reach: f32,
}

/// Parts of a building that stick out of its envelope by more than `projection`, the room left
/// for cornices, balconies, and brackets.
#[must_use]
pub fn overhangs(structure: &Structure, envelope: &Envelope, projection: f32) -> Vec<Overhang> {
    let owned = structure.parts().filter(|p| p.group == envelope.owner() && p.surface.is_none());
    owned
        .filter_map(|part| {
            Some(Overhang { part: part.id, reach: reach(&part.shape, envelope, projection)? })
        })
        .collect()
}

/// How far a solid leaves an envelope, if that is more than `projection`.
fn reach(shape: &OrientedBox, envelope: &Envelope, projection: f32) -> Option<f32> {
    /// Less than a millimeter is rounding.
    const HAIR: f32 = 1e-3;
    let bounds = shape.bounds();
    let spans = envelope.tiers.iter().map(|t| (t.base - projection, t.top + projection, t));
    let levels = spans.clone().flat_map(|(base, top, _)| [base, top]).collect();
    let mut farthest: Option<f32> = None;
    for (low, high) in stretches(levels, (bounds.min.y, bounds.max.y)) {
        let Some(slice) = shape.footprint_between(low, high) else { continue };
        let middle = (low + high) * 0.5;
        let tiers = spans.clone().filter(|(base, top, _)| *base <= middle && middle <= *top);
        let tiers: Vec<_> = tiers.map(|(.., tier)| &tier.outline).collect();
        let away = |p: Vec2| tiers.iter().map(|t| t.distance(p)).fold(f32::INFINITY, f32::min);
        let corners = slice.points().iter().map(|p| away(*p)).fold(0.0, f32::max);
        // Both ends of a part may lie inside while its middle crosses a missing corner.
        let mut left = vec![slice];
        for tier in tiers.iter().filter_map(|t| t.offset(projection + HAIR)) {
            remove(&mut left, &tier);
        }
        let across = left.iter().map(|p| away(p.center())).fold(0.0, f32::max);
        let found = corners.max(across);
        if found > projection + HAIR {
            farthest = Some(farthest.unwrap_or(0.0).max(found));
        }
    }
    farthest
}
