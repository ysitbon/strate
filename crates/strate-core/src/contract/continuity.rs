//! S6: thresholds, access, and shells agree before and after a rebuild.

use glam::Vec3Swizzles;

use crate::contract::clearance::cells;
use crate::contract::envelope::Envelope;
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
    let reach = |part: &crate::structure::Part| {
        let bounds = part.shape.bounds();
        let middle = bounds.min.lerp(bounds.max, 0.5);
        let levels = [bounds.min.y + 0.05, middle.y, bounds.max.y - 0.05];
        let mut points = part.shape.footprint().map_or(Vec::new(), |f| {
            let mut points = cells(&f, 1.0);
            points.extend(f.points());
            points
        });
        points.push(middle.xz());
        let distance = |p: glam::Vec2, y: f32| {
            let level = envelope
                .tiers
                .iter()
                .filter(|t| t.base - projection <= y && y <= t.top + projection);
            level.map(|t| t.outline.distance(p)).fold(f32::INFINITY, f32::min)
        };
        let all = points.iter().flat_map(|p| levels.map(|y| distance(*p, y)));
        all.fold(0.0, f32::max)
    };
    owned
        .map(|part| Overhang { part: part.id, reach: reach(part) })
        .filter(|o| o.reach > projection + 1e-3)
        .collect()
}
