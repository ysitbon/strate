//! Where the figure would go next if it kept walking.
//!
//! The preview uses the same movement function as the figure itself, so it stops at closed
//! gates, walls, and drops, follows slopes, and never leaves the current level by mistake.

use bevy::math::Vec3Swizzles;
use bevy::prelude::*;
use strate_core::id::{PortalId, SurfaceId};
use strate_core::solids::SolidIndex;
use strate_core::surface::{Footing, Portal, WalkMap};
use strate_core::walk::{Body, walk};

/// Points of a previewed path, the feet included.
pub const NODES: usize = 6;
/// Distance walked between two looks at the surroundings.
const STRIDE: f32 = 0.5;
/// A stride that advances less than this share of its length has met something.
const STALLED: f32 = 0.3;
/// Corners followed in one preview.
const TURNS: usize = 3;
/// A choice is shown from this far on the near side of its threshold, in meters. The wall around
/// a doorway then only gives way when it stands in front.
pub const NEAR_SIDE: f32 = 0.6;
/// A portal leading further back than this is a return, not a turn.
const BEHIND: f32 = -0.5;

/// Ground ahead, at equal walking distances. A path cut short repeats its last point.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Path {
    pub nodes: [Vec3; NODES],
}

impl Path {
    /// Largest gap between two paths at the same walking distance.
    pub fn apart(&self, other: &Self) -> f32 {
        let pairs = self.nodes.iter().zip(&other.nodes);
        pairs.map(|(a, b)| a.distance(*b)).fold(0.0, f32::max)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Preview {
    pub path: Path,
    /// Thresholds beside the path, open or closed, nearest first. They show that a choice
    /// exists. What lies behind them stays covered.
    pub thresholds: Vec<(PortalId, Vec3)>,
    /// Floors connected to the feet within a few steps or crossed by the path, sorted.
    pub floors: Vec<SurfaceId>,
}

/// Follows `heading` for up to `reach` meters of walking.
pub fn look_ahead(
    map: &WalkMap,
    solids: &SolidIndex,
    body: &Body,
    from: Footing,
    heading: Vec2,
    reach: f32,
) -> Preview {
    let mut here = from;
    let mut trail = vec![(0.0, here)];
    let onward = |from: Footing, step: Vec2| walk(map, solids, body, from, step).footing;
    let mut visited = vec![here.surface];
    let mut crossed: Vec<PortalId> = Vec::new();
    let mut direction = heading.normalize_or_zero();
    let mut corner: Option<(Vec2, Vec2)> = None;
    let (mut walked, mut turns) = (0.0, 0);
    while walked < reach && direction != Vec2::ZERO {
        if let Some((gate, beyond)) = corner {
            let offset = gate - here.position.xz();
            if offset.length() < body.radius {
                (direction, corner) = (beyond, None);
            } else {
                direction = offset.normalize();
            }
        }
        let stride = STRIDE.min(reach - walked);
        let next = onward(here, direction * stride);
        let advance = next.position.xz().distance(here.position.xz());
        if next.surface != here.surface {
            crossed.extend(
                map.exits(here.surface)
                    .find(|p| p.other(here.surface) == next.surface)
                    .map(|p| p.id),
            );
            visited.push(next.surface);
        }
        here = next;
        walked += advance;
        trail.push((walked, here));
        if advance >= stride * STALLED {
            continue;
        }
        // Something is in the way. Take the turn only when the ground offers a single one.
        turns += 1;
        match only_turn(map, here, direction, &crossed) {
            Some(turn) if corner.is_none() && turns <= TURNS => corner = Some(turn),
            _ => break,
        }
    }
    let thresholds = thresholds(map, from, &visited, &crossed, reach);
    let path = resample(&trail, reach, onward);
    Preview { path, thresholds, floors: connected(map, from, visited) }
}

/// Adds the floors within two open portals of the feet.
fn connected(map: &WalkMap, from: Footing, mut floors: Vec<SurfaceId>) -> Vec<SurfaceId> {
    for near in map.exits(from.surface).map(|p| p.other(from.surface)) {
        floors.push(near);
        floors.extend(map.exits(near).map(|p| p.other(near)));
    }
    floors.sort_unstable();
    floors.dedup();
    floors
}

/// The middle of the next portal and the direction through it.
fn only_turn(
    map: &WalkMap,
    here: Footing,
    direction: Vec2,
    crossed: &[PortalId],
) -> Option<(Vec2, Vec2)> {
    let inside = map.surface(here.surface)?.boundary.center();
    let mut options =
        map.exits(here.surface).filter(|p| !crossed.contains(&p.id)).filter_map(|p| {
            let gate = p.middle().xz();
            let across = (p.ends[1] - p.ends[0]).xz().perp().normalize();
            let outward = if across.dot(gate - inside) < 0.0 { -across } else { across };
            (outward.dot(direction) > BEHIND).then_some((gate, outward))
        });
    let turn = options.next()?;
    options.next().is_none().then_some(turn)
}

fn thresholds(
    map: &WalkMap,
    from: Footing,
    visited: &[SurfaceId],
    crossed: &[PortalId],
    reach: f32,
) -> Vec<(PortalId, Vec3)> {
    let near = |portal: &&Portal| {
        (visited.contains(&portal.a) || visited.contains(&portal.b))
            && !crossed.contains(&portal.id)
            && portal.middle().distance(from.position) < reach
    };
    let mut found: Vec<_> =
        map.portals().iter().filter(near).map(|p| (p.id, near_side(map, p, visited))).collect();
    let distance = |at: Vec3| at.distance_squared(from.position);
    found.sort_by(|a, b| distance(a.1).total_cmp(&distance(b.1)).then(a.0.cmp(&b.0)));
    found
}

/// Ground just before a portal, on the floor it is seen from.
fn near_side(map: &WalkMap, portal: &Portal, visited: &[SurfaceId]) -> Vec3 {
    let middle = portal.middle();
    let first = visited.iter().find(|id| **id == portal.a || **id == portal.b);
    let Some(floor) = first.and_then(|id| map.surface(*id)) else { return middle };
    let across = (portal.ends[1] - portal.ends[0]).xz().perp().normalize_or_zero();
    let inward = across * across.dot(floor.boundary.center() - middle.xz()).signum();
    let at = middle.xz() + inward * NEAR_SIDE;
    if floor.boundary.contains(at, 0.0) { floor.at(at) } else { middle }
}

/// Cuts the trail into equal lengths. The points between two looks are walked as well: a
/// straight line between them would cut the corners that the body goes around.
fn resample(
    trail: &[(f32, Footing)],
    reach: f32,
    onward: impl Fn(Footing, Vec2) -> Footing,
) -> Path {
    let spacing = reach / (NODES - 1) as f32;
    let nodes = std::array::from_fn(|i| {
        let wanted = spacing * i as f32;
        let after = trail.partition_point(|(walked, _)| *walked < wanted);
        let Some(&(end, to)) = trail.get(after) else {
            return trail[trail.len() - 1].1.position;
        };
        let (start, from) = trail[after.saturating_sub(1)];
        if end - wanted < 1e-4 {
            return to.position;
        }
        let share = (wanted - start) / (end - start);
        onward(from, (to.position - from.position).xz() * share).position
    });
    Path { nodes }
}

#[cfg(test)]
mod tests {
    use strate_core::geometry::ConvexPolygon;
    use strate_core::id::PassageId;
    use strate_core::surface::{Access, Surface, WalkPlan};

    use super::*;

    const BODY: Body = Body { radius: 0.35, height: 1.8, step: 0.35 };

    fn floor(name: &str, x: (f32, f32), z: (f32, f32), level: f32) -> Surface {
        let boundary = ConvexPolygon::rect(Vec2::new(x.0, z.0), Vec2::new(x.1, z.1));
        Surface::flat(name, boundary, level)
    }

    /// A corridor along +X that turns toward +Z, then climbs. A deck crosses 6 m above.
    fn corridor() -> WalkMap {
        let mut plan = WalkPlan::default();
        plan.add(floor("corridor", (0.0, 10.0), (0.0, 2.0), 0.0));
        plan.add(floor("corner", (10.0, 12.0), (0.0, 2.0), 0.0));
        plan.add(Surface::ramp(
            "flight",
            Vec3::new(11.0, 0.0, 2.0),
            Vec3::new(11.0, 3.0, 8.0),
            2.0,
        ));
        plan.add(floor("deck", (-5.0, 20.0), (-5.0, 10.0), 6.0));
        plan.link("corridor", "corner");
        plan.link("corner", "flight");
        plan.passage("gate", &[("corridor", "corner")], &[]);
        plan.build().unwrap()
    }

    fn look(map: &WalkMap, from: (&str, f32, f32), heading: Vec2, reach: f32) -> Preview {
        let surface = map.surface_named(from.0).unwrap();
        let position = surface.at(Vec2::new(from.1, from.2));
        let footing = Footing { surface: surface.id, position };
        look_ahead(map, &SolidIndex::default(), &BODY, footing, heading, reach)
    }

    #[test]
    fn a_straight_path_covers_the_whole_reach() {
        let preview = look(&corridor(), ("corridor", 1.0, 1.0), Vec2::X, 5.0);
        for (i, node) in preview.path.nodes.iter().enumerate() {
            assert!(node.distance(Vec3::new(1.0 + i as f32, 0.0, 1.0)) < 0.02, "{i}: {node}");
        }
    }

    #[test]
    fn a_path_bends_around_a_landing_and_climbs_the_stairs() {
        let preview = look(&corridor(), ("corridor", 8.0, 1.0), Vec2::X, 7.0);
        let end = preview.path.nodes[NODES - 1];
        assert!(end.z > 3.5 && end.x > 10.3, "{end}");
        assert!((end.y - (end.z - 2.0) * 0.5).abs() < 0.02, "on the slope: {end}");
        assert!(preview.path.nodes.iter().all(|n| n.y < 3.0), "never on the deck above");
    }

    #[test]
    fn a_closed_gate_ends_the_path_and_stays_worth_showing() {
        let mut map = corridor();
        let gate = PassageId::from_name("gate");
        map.set_access(gate, Access::Closed, &[], BODY.radius).unwrap();
        let preview = look(&map, ("corridor", 8.0, 1.0), Vec2::X, 7.0);
        assert!(preview.path.nodes.iter().all(|n| n.x <= 10.0), "{:?}", preview.path);
        assert_eq!(preview.thresholds.len(), 1);
        assert_eq!(preview.thresholds[0].1.x, 10.0 - NEAR_SIDE, "seen from the corridor");
    }

    #[test]
    fn a_fork_shows_its_thresholds_without_choosing() {
        let mut plan = WalkPlan::default();
        plan.add(floor("stem", (0.0, 4.0), (0.0, 2.0), 0.0));
        plan.add(floor("left", (2.0, 4.0), (-6.0, 0.0), 0.0));
        plan.add(floor("right", (2.0, 4.0), (2.0, 8.0), 0.0));
        plan.link("stem", "left");
        plan.link("stem", "right");
        let preview = look(&plan.build().unwrap(), ("stem", 1.0, 1.0), Vec2::X, 5.0);
        assert_eq!(preview.thresholds.len(), 2);
        assert!(preview.path.nodes.iter().all(|n| (0.0..=2.0).contains(&n.z)));
    }

    #[test]
    fn no_heading_means_no_path() {
        let preview = look(&corridor(), ("corridor", 1.0, 1.0), Vec2::ZERO, 5.0);
        assert!(preview.path.nodes.iter().all(|n| *n == preview.path.nodes[0]));
    }
}
