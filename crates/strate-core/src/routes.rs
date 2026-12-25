//! Graph queries over open portals.

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet, BinaryHeap};

use glam::{Vec3, Vec3Swizzles};

use crate::id::SurfaceId;
use crate::surface::{Portal, WalkMap};

/// A walk from one surface to another.
#[derive(Clone, Debug, PartialEq)]
pub struct Route {
    pub surfaces: Vec<SurfaceId>,
    /// Start, the middle of each portal, then the end.
    pub waypoints: Vec<Vec3>,
    pub length: f32,
}

/// Shortest route between surface centers using open portals accepted by `allowed`.
/// Ties are broken by stable identity.
#[must_use]
pub fn shortest_route(
    map: &WalkMap,
    from: SurfaceId,
    to: SurfaceId,
    allowed: impl Fn(&Portal) -> bool,
) -> Option<Route> {
    let start = map.surface(from)?.center();
    let end = map.surface(to)?.center();
    // Millimeters keep the queue totally ordered without comparing floats.
    let cost = |a: Vec3, b: Vec3| (a.distance(b) * 1000.0) as u64;
    let mut best = BTreeMap::from([(from, (0_u64, None::<SurfaceId>, start))]);
    let mut queue = BinaryHeap::from([Reverse((0_u64, from))]);
    let mut settled = BTreeSet::new();
    while let Some(Reverse((distance, surface))) = queue.pop() {
        if !settled.insert(surface) {
            continue;
        }
        if surface == to {
            break;
        }
        let entered = best[&surface].2;
        for portal in map.exits(surface).filter(|p| allowed(p)) {
            let next = portal.other(surface);
            let total = distance + cost(entered, portal.middle());
            if best.get(&next).is_none_or(|(known, ..)| total < *known) {
                best.insert(next, (total, Some(surface), portal.middle()));
                queue.push(Reverse((total, next)));
            }
        }
    }
    let mut surfaces = vec![to];
    let mut waypoints = vec![end];
    let mut cursor = to;
    while cursor != from {
        let (_, previous, entered) = best.get(&cursor)?;
        waypoints.push(*entered);
        cursor = (*previous)?;
        surfaces.push(cursor);
    }
    waypoints.push(start);
    surfaces.reverse();
    waypoints.reverse();
    let length = waypoints.windows(2).map(|w| w[0].distance(w[1])).sum();
    Some(Route {
        surfaces,
        waypoints,
        length,
    })
}

/// Surfaces reachable through open portals accepted by `allowed`.
#[must_use]
pub fn reachable(
    map: &WalkMap,
    from: SurfaceId,
    allowed: impl Fn(&Portal) -> bool,
) -> BTreeSet<SurfaceId> {
    let mut seen = BTreeSet::from([from]);
    let mut stack = vec![from];
    while let Some(surface) = stack.pop() {
        for portal in map.exits(surface).filter(|p| allowed(p)) {
            let next = portal.other(surface);
            if seen.insert(next) {
                stack.push(next);
            }
        }
    }
    seen
}

/// An unbranched chain of surfaces between two retained ones.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Chain {
    pub ends: [SurfaceId; 2],
    pub interior: Vec<SurfaceId>,
}

/// Collapses the open graph into chains between `keep`.
///
/// Dead ends are ignored. A branching surface missing from `keep` is returned as an error,
/// because collapsing it would hide a junction.
pub fn reduce(
    map: &WalkMap,
    within: &BTreeSet<SurfaceId>,
    keep: &BTreeSet<SurfaceId>,
) -> Result<Vec<Chain>, SurfaceId> {
    let mut links: BTreeMap<SurfaceId, BTreeSet<SurfaceId>> = within
        .iter()
        .map(|&s| {
            let near = map
                .exits(s)
                .map(|p| p.other(s))
                .filter(|n| within.contains(n));
            (s, near.collect())
        })
        .collect();
    while let Some(leaf) = links
        .iter()
        .find(|(s, near)| near.len() <= 1 && !keep.contains(s))
        .map(|(s, _)| *s)
    {
        links.remove(&leaf);
        for near in links.values_mut() {
            near.remove(&leaf);
        }
    }
    if let Some((junction, _)) = links
        .iter()
        .find(|(s, near)| near.len() > 2 && !keep.contains(s))
    {
        return Err(*junction);
    }
    let mut chains = BTreeSet::new();
    for &start in keep {
        for &first in links.get(&start).into_iter().flatten() {
            let (mut previous, mut current) = (start, first);
            let mut interior = Vec::new();
            while !keep.contains(&current) {
                interior.push(current);
                let next = links[&current].iter().find(|&&n| n != previous);
                let Some(&next) = next else { break };
                (previous, current) = (current, next);
            }
            if start > current {
                interior.reverse();
            }
            chains.insert(Chain {
                ends: [start.min(current), start.max(current)],
                interior,
            });
        }
    }
    Ok(chains.into_iter().collect())
}

/// Plan distance covered by a polyline.
#[must_use]
pub fn plan_length(points: &[Vec3]) -> f32 {
    points
        .windows(2)
        .map(|w| w[0].xz().distance(w[1].xz()))
        .sum()
}
