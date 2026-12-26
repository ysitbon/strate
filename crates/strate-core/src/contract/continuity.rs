//! S6: thresholds, access, and shells agree before and after a rebuild.

use std::collections::BTreeSet;

use glam::{Vec2, Vec3};

use crate::contract::cover::{remove, stretches};
use crate::contract::envelope::Envelope;
use crate::geometry::OrientedBox;
use crate::id::{PartId, PassageId, PortalId, SurfaceId};
use crate::structure::Structure;
use crate::surface::{Access, Portal, WalkMap};

/// Something that a person would notice after a rebuild.
#[derive(Clone, Debug, PartialEq)]
pub enum Drift {
    /// The floor is gone, or was renamed.
    LostFloor(SurfaceId),
    LostThreshold(PortalId),
    /// The threshold kept its identity but joins other floors.
    Rejoined {
        portal: PortalId,
        before: [SurfaceId; 2],
        after: [SurfaceId; 2],
    },
    /// Farthest move of an end of the threshold, in meters.
    MovedThreshold(PortalId, f32),
    /// The passage opens and closes other thresholds than before.
    Rewired {
        passage: PassageId,
        lost: Vec<PortalId>,
        gained: Vec<PortalId>,
    },
    /// The passage encloses other floors than before.
    Enclosed {
        passage: PassageId,
        lost: Vec<SurfaceId>,
        gained: Vec<SurfaceId>,
    },
    /// A passage opened, closed, or disappeared.
    Access(PassageId, Option<Access>),
    /// A single threshold opened or closed, and the access of its passage does not explain it.
    Switched(PortalId, Access),
}

impl Drift {
    /// One sentence with the names that the two maps know. Identities alone are hashes.
    #[must_use]
    pub fn describe(&self, before: &WalkMap, after: &WalkMap) -> String {
        let maps = [before, after];
        let floor = |id: &SurfaceId| {
            let known = maps.iter().find_map(|m| m.surface(*id));
            known.map_or_else(|| format!("{id:?}"), |s| s.name.clone())
        };
        let joint = |[a, b]: [SurfaceId; 2]| format!("{} | {}", floor(&a), floor(&b));
        let threshold = |id: &PortalId| {
            let known = maps.iter().find_map(|m| m.portal(*id));
            known.map_or_else(|| format!("{id:?}"), |p| joint(sides(p)))
        };
        let passage = |id: &PassageId| {
            let known = maps.iter().flat_map(|m| m.passages()).find(|p| p.id == *id);
            known.map_or_else(|| format!("{id:?}"), |p| p.name.clone())
        };
        let thresholds = |ids: &[PortalId]| ids.iter().map(threshold).collect::<Vec<_>>();
        let floors = |ids: &[SurfaceId]| ids.iter().map(floor).collect::<Vec<_>>();
        match self {
            Self::LostFloor(id) => format!("floor {} is gone", floor(id)),
            Self::LostThreshold(id) => format!("threshold {} is gone", threshold(id)),
            Self::Rejoined { before, after, .. } => {
                format!("threshold {} now joins {}", joint(*before), joint(*after))
            }
            Self::MovedThreshold(id, by) => format!("threshold {} moved by {by} m", threshold(id)),
            Self::Rewired { passage: id, lost, gained } => {
                let (lost, gained) = (thresholds(lost), thresholds(gained));
                format!("passage {} lost {lost:?} and gained {gained:?}", passage(id))
            }
            Self::Enclosed { passage: id, lost, gained } => {
                let (lost, gained) = (floors(lost), floors(gained));
                format!("passage {} no longer encloses {lost:?} but {gained:?}", passage(id))
            }
            Self::Access(id, Some(access)) => format!("passage {} is now {access:?}", passage(id)),
            Self::Access(id, None) => format!("passage {} is gone", passage(id)),
            Self::Switched(id, access) => format!("threshold {} is now {access:?}", threshold(id)),
        }
    }
}

/// Compares two states of a world that was meant to stay the same.
///
/// It looks at the shape of every threshold, and also at what it joins and which passage
/// closes it: a door can keep its name and its place in a list while it closes another route.
/// The order of floors, sides, and thresholds carries no meaning. Portals have no direction,
/// so there is none to compare.
///
/// Additions are not reported. An edit that is meant to change a connection reports exactly
/// that change, and it is up to the caller to expect it.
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
        let (joined, joins) = (sides(portal), sides(now));
        if joined != joins {
            out.push(Drift::Rejoined { portal: portal.id, before: joined, after: joins });
        }
        // The two sides of a portal carry no order, so neither do its ends.
        let apart = |ends: [Vec3; 2]| {
            ends[0].distance(portal.ends[0]).max(ends[1].distance(portal.ends[1]))
        };
        let moved = apart(now.ends).min(apart([now.ends[1], now.ends[0]]));
        if moved > tolerance {
            out.push(Drift::MovedThreshold(portal.id, moved));
        }
    }
    // Thresholds of a passage whose access is already reported.
    let mut explained: BTreeSet<PortalId> = BTreeSet::new();
    for passage in before.passages() {
        let id = passage.id;
        let access = after.passage_access(id);
        if access != before.passage_access(id) {
            out.push(Drift::Access(id, access));
            explained.extend(&passage.portals);
        }
        let Some(now) = after.passages().iter().find(|p| p.id == id) else { continue };
        if let Some((lost, gained)) = exchanged(&passage.portals, &now.portals) {
            out.push(Drift::Rewired { passage: id, lost, gained });
        }
        if let Some((lost, gained)) = exchanged(&passage.interior, &now.interior) {
            out.push(Drift::Enclosed { passage: id, lost, gained });
        }
    }
    for id in before.portals().iter().map(|p| p.id).filter(|id| !explained.contains(id)) {
        let now = after.is_open(id);
        if after.portal(id).is_some() && now != before.is_open(id) {
            out.push(Drift::Switched(id, if now { Access::Open } else { Access::Closed }));
        }
    }
    out
}

fn sides(portal: &Portal) -> [SurfaceId; 2] {
    [portal.a.min(portal.b), portal.a.max(portal.b)]
}

/// What one list has and the other lacks, whatever their order. `None` if they agree.
fn exchanged<T: Ord + Copy>(before: &[T], after: &[T]) -> Option<(Vec<T>, Vec<T>)> {
    let (before, after) = (BTreeSet::from_iter(before), BTreeSet::from_iter(after));
    let lost: Vec<T> = before.difference(&after).map(|id| **id).collect();
    let gained: Vec<T> = after.difference(&before).map(|id| **id).collect();
    (!lost.is_empty() || !gained.is_empty()).then_some((lost, gained))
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::ConvexPolygon;
    use crate::surface::Surface;

    /// A plan derives the identity of a portal from its floors, so only a map from elsewhere,
    /// such as a stored one, can bring this.
    #[test]
    fn a_threshold_that_joins_other_floors_is_reported() {
        let floor = |name: &str, x: f32| {
            let corner = Vec2::new(x, 0.0);
            Surface::flat(name, ConvexPolygon::rect(corner, corner + Vec2::splat(4.0)), 0.0)
        };
        let id = PortalId::from_name("threshold");
        let map = |a: &str, b: &str| {
            let mut floors = vec![floor("a", 0.0), floor("b", 4.0), floor("c", 4.0)];
            floors.sort_by_key(|s| s.id);
            let ends = [Vec3::new(4.0, 0.0, 0.0), Vec3::new(4.0, 0.0, 4.0)];
            let (a, b) = (SurfaceId::from_name(a), SurfaceId::from_name(b));
            WalkMap::assemble(floors, vec![Portal { id, a, b, ends }], vec![])
        };
        assert_eq!(drifts(&map("a", "b"), &map("b", "a"), 0.01), [], "sides have no order");
        let found = drifts(&map("a", "b"), &map("a", "c"), 0.01);
        assert!(matches!(found[..], [Drift::Rejoined { portal, .. }] if portal == id), "{found:?}");
    }
}
