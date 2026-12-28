//! Floor within a short walk of a place, across every surface it is connected to.
//!
//! A stair, its landings, and the corridor that leads to it are several surfaces, and one
//! continuous place to a person. Distances are measured along the ground, through open portals,
//! so they change smoothly from one surface to the next. A room behind a wall is as far away as
//! its door, and a floor right above is as far away as its stair.

use std::cmp::Reverse;
use std::collections::{BTreeMap, BinaryHeap};

use glam::{Vec3, Vec3Swizzles};

use crate::geometry::closest_on_segment;
use crate::id::SurfaceId;
use crate::surface::{Footing, Portal, WalkMap};

/// How a floor is reached.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Entry {
    /// First point of the floor on the way, or the feet themselves.
    pub at: Vec3,
    /// Length of the walk up to it, in meters.
    pub distance: f32,
}

/// Connected floors around the feet.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Vicinity {
    entries: BTreeMap<SurfaceId, Entry>,
}

/// A place on the ground, and the walk that leads there.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spot {
    pub floor: SurfaceId,
    pub at: Vec3,
    pub distance: f32,
}

impl Vicinity {
    /// Floors whose nearest point is within `reach`, through portals accepted by `allowed`.
    #[must_use]
    pub fn around(
        map: &WalkMap,
        footing: Footing,
        reach: f32,
        allowed: impl Fn(&Portal) -> bool,
    ) -> Self {
        // Millimeters keep the queue totally ordered without comparing floats.
        let key = |distance: f32| (distance * 1000.0) as u64;
        let start = Entry { at: footing.position, distance: 0.0 };
        let mut best = BTreeMap::from([(footing.surface, start)]);
        let mut queue = BinaryHeap::from([Reverse((0, footing.surface))]);
        while let Some(Reverse((distance, floor))) = queue.pop() {
            let from = best[&floor];
            if key(from.distance) < distance {
                continue;
            }
            for portal in map.exits(floor).filter(|p| allowed(p)) {
                let entry = through(from, portal);
                let next = portal.other(floor);
                let closer =
                    best.get(&next).is_none_or(|known| key(entry.distance) < key(known.distance));
                if entry.distance <= reach && closer {
                    best.insert(next, entry);
                    queue.push(Reverse((key(entry.distance), next)));
                }
            }
        }
        Self { entries: best }
    }

    /// The floors, in stable identity order.
    pub fn floors(&self) -> impl Iterator<Item = (SurfaceId, Entry)> + '_ {
        self.entries.iter().map(|(floor, entry)| (*floor, *entry))
    }

    #[must_use]
    pub fn entry(&self, floor: SurfaceId) -> Option<Entry> {
        self.entries.get(&floor).copied()
    }

    /// Points of a grid within a walk of `reach`, the feet first. The grid is anchored to the
    /// world, so that it does not move along with the feet.
    pub fn spots<'a>(
        &'a self,
        map: &'a WalkMap,
        spacing: f32,
        reach: f32,
    ) -> impl Iterator<Item = Spot> + 'a {
        let feet = self.floors().find(|(_, e)| e.distance == 0.0);
        let feet = feet.map(|(floor, e)| Spot { floor, at: e.at, distance: 0.0 });
        let others = self.floors().filter(move |(_, e)| e.distance <= reach);
        let others = others.filter_map(|(id, entry)| Some((map.surface(id)?, entry)));
        feet.into_iter().chain(others.flat_map(move |(floor, entry)| {
            let grid = floor.boundary.grid(spacing).into_iter().map(|p| floor.at(p));
            let walk = move |at: Vec3| entry.distance + entry.at.distance(at);
            grid.map(move |at| Spot { floor: floor.id, at, distance: walk(at) })
                .filter(move |spot| spot.distance <= reach)
        }))
    }
}

fn through(from: Entry, portal: &Portal) -> Entry {
    let [a, b] = portal.ends;
    let share = closest_on_segment(from.at.xz(), a.xz(), b.xz()).1;
    let at = a.lerp(b, share);
    Entry { at, distance: from.distance + from.at.distance(at) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::ConvexPolygon;
    use crate::surface::{Surface, WalkPlan};
    use glam::Vec2;

    fn rect(x: [f32; 2], z: [f32; 2]) -> ConvexPolygon {
        ConvexPolygon::rect(Vec2::new(x[0], z[0]), Vec2::new(x[1], z[1]))
    }

    /// Two flights side by side joined by a landing, and a closet that shares a wall with the
    /// first one without any door between them.
    fn map() -> WalkMap {
        let mut plan = WalkPlan::default();
        plan.add(Surface::ramp("up", Vec3::new(1.0, 0.0, 6.0), Vec3::new(1.0, 2.0, 2.0), 2.0));
        plan.add(Surface::flat("turn", rect([0.0, 4.0], [0.0, 2.0]), 2.0));
        plan.add(Surface::ramp("on", Vec3::new(3.0, 2.0, 2.0), Vec3::new(3.0, 4.0, 6.0), 2.0));
        plan.add(Surface::flat("closet", rect([-2.0, 0.0], [2.0, 6.0]), 0.0));
        plan.link("up", "turn");
        plan.link("turn", "on");
        plan.build().unwrap()
    }

    fn around(map: &WalkMap, floor: &str, x: f32, z: f32, reach: f32) -> Vicinity {
        let floor = map.surface_named(floor).unwrap();
        let footing = Footing { surface: floor.id, position: floor.at(Vec2::new(x, z)) };
        Vicinity::around(map, footing, reach, |_| true)
    }

    #[test]
    fn a_floor_is_as_far_as_the_walk_to_it() {
        let map = map();
        let id = SurfaceId::from_name;
        let near = around(&map, "up", 1.0, 3.0, 10.0);
        let far = |name: &str| near.entry(id(name)).map(|e| e.distance);
        assert_eq!(far("up"), Some(0.0));
        assert!((far("turn").unwrap() - 1.25_f32.sqrt()).abs() < 1e-3, "one step along the slope");
        // The other flight starts 1 m to the side of the way in.
        assert!((far("on").unwrap() - far("turn").unwrap() - 1.0).abs() < 1e-3);
        assert_eq!(far("closet"), None, "no way there, however close");
        assert_eq!(around(&map, "up", 1.0, 3.0, 1.5).floors().count(), 2);
    }

    #[test]
    fn distances_do_not_jump_from_one_surface_to_the_next() {
        let map = map();
        let on = SurfaceId::from_name("on");
        let before = around(&map, "up", 1.0, 2.01, 10.0).entry(on).unwrap().distance;
        let after = around(&map, "turn", 1.0, 1.99, 10.0).entry(on).unwrap().distance;
        assert!((before - after).abs() < 0.05, "{before} {after}");
    }

    #[test]
    fn spots_stay_in_place_and_within_the_walk() {
        let map = map();
        let near = around(&map, "turn", 1.6, 1.5, 3.0);
        let spots: Vec<Spot> = near.spots(&map, 0.5, 1.0).collect();
        assert_eq!(spots[0].at, Vec3::new(1.6, 2.0, 1.5));
        assert!(spots.iter().all(|s| s.distance <= 1.0 && s.at.distance(spots[0].at) <= 1.001));
        assert!(spots.iter().any(|s| s.floor == SurfaceId::from_name("up")));
        let moved = around(&map, "turn", 1.7, 1.5, 3.0);
        let kept =
            moved.spots(&map, 0.5, 1.0).skip(1).filter(|s| spots[1..].iter().any(|t| t.at == s.at));
        assert!(kept.count() * 2 > spots.len());
    }
}
