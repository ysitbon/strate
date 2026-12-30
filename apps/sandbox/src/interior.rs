//! What stands between the rooms of a building, read from its geometry alone.
//!
//! These are facts about the world. Neither the camera nor the figure changes them. What to draw
//! of each kind is up to [`crate::partitions`].

use bevy::math::Vec3Swizzles;
use bevy::prelude::*;
use strate_core::contract::Envelope;
use strate_core::geometry::OrientedBox;
use strate_core::space::{Space, Spaces};
use strate_core::structure::{Part, Role};
use strate_core::surface::{Surface, WalkMap};

/// Distance from an outer wall to a place that is surely outside, in meters.
const OUTSIDE: f32 = 1.2;
/// Distance between points along a wall at which both of its sides are looked at, in meters.
const SPACING: f32 = 1.0;
/// Reach of the ground on both sides of a wall, in meters.
const BESIDE: f32 = 1.0;
/// Shortest stretch of a stair that makes a wall one of its own, in meters.
const ALONG: f32 = 1.2;
/// How far the walls of a stair go on beyond its ends, in meters. The camera looks at them from an
/// angle, so what stands right after the end of a landing also hides it.
const BEYOND: f32 = 1.6;
/// A wall stands on the floor whose elevation is this close to its foot, in meters.
const BEARING: f32 = 0.3;
/// Height above the floor from which a wall separates two rooms, in meters. A person looks over
/// anything lower.
const DIVIDES: f32 = 1.3;
/// Height of a storey, or of a room, from which it is more than an ordinary one, in meters.
const TALL: f32 = 3.9;
/// Two floors of one space further apart than this make a stair, in meters.
const CLIMB: f32 = 1.3;

/// What a wall stands between.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Divider {
    /// Ordinary rooms and corridors.
    Rooms,
    /// A space higher than the storey it stands in, on one side at least: an entrance hall with
    /// a gallery, an atrium.
    Void,
    /// A storey that is itself as high as a hall, such as the nave of a factory.
    Hall,
    /// A stair, or anything else that climbs from one storey to another.
    Stair,
    /// The inside and the outside.
    Outside,
}

/// A wall that tells two places apart, with the elevation of the floor it stands on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Partition {
    pub divider: Divider,
    pub floor: f32,
    /// Elevation of the landing that the stair beside it leads up to, infinite without one. From
    /// there on, the wall stands below the figure.
    pub leads_to: f32,
    /// Elevation of the landing between the flights on both sides of it, infinite without one.
    /// From there on, the lower flight is behind the figure.
    pub turns_at: f32,
}

/// A piece of a wall that borders something else than the next one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stretch {
    pub shape: OrientedBox,
    pub stair: bool,
}

/// The inside of one building.
pub struct Interior<'a> {
    pub map: &'a WalkMap,
    pub spaces: &'a Spaces,
    pub envelope: &'a Envelope,
    /// Floor and ceiling of each of its storeys.
    pub storeys: Vec<[f32; 2]>,
}

impl Interior<'_> {
    /// What a part of this building divides, when it is a wall that stands on a storey.
    pub fn partition(&self, part: &Part) -> Option<Partition> {
        if part.role != Role::Wall {
            return None;
        }
        let bounds = part.shape.bounds();
        let (foot, top) = (bounds.min.y, bounds.max.y);
        let stands = |[floor, _]: &&[f32; 2]| (floor - foot).abs() < BEARING;
        let Some([floor, ceiling]) = self.storeys.iter().find(stands).copied() else {
            // In a hall, a stair climbs past landings that make no storey.
            let turn =
                self.in_hall(foot) && top > foot + DIVIDES && self.parts_flights(&part.shape);
            let leads_to = self.leads_to(&part.shape, foot);
            let turns_at = self.turns_at(&part.shape, foot);
            let divider = Divider::Stair;
            return turn.then_some(Partition { divider, floor: foot, leads_to, turns_at });
        };
        if top < floor + DIVIDES {
            return None;
        }
        let divider = if self.faces_outside(&part.shape) {
            Divider::Outside
        } else if self.bounds_stair(&part.shape)
            && (!self.in_hall(foot) || self.parts_flights(&part.shape))
        {
            Divider::Stair
        } else if ceiling - floor > TALL {
            Divider::Hall
        } else if self.bounds_void(&part.shape, floor) {
            Divider::Void
        } else {
            Divider::Rooms
        };
        let stair = divider == Divider::Stair;
        let leads_to = if stair { self.leads_to(&part.shape, floor) } else { f32::INFINITY };
        let turns_at = if stair { self.turns_at(&part.shape, floor) } else { f32::INFINITY };
        Some(Partition { divider, floor, leads_to, turns_at })
    }

    /// Whether an elevation lies inside a storey as high as a hall, below its roof.
    fn in_hall(&self, level: f32) -> bool {
        self.storeys.iter().any(|[floor, top]| {
            top.is_finite() && top - floor > TALL && level > floor - BEARING && level < *top
        })
    }

    /// Whether a wall has a flight on both sides. In a hall, the one behind a stair closes the hall.
    fn parts_flights(&self, shape: &OrientedBox) -> bool {
        let Some((_, across)) = level_axes(shape) else { return false };
        let side = |floor: &Surface| across.dot(floor.boundary.center() - shape.center.xz());
        let sides = self.flights_beside(shape).map(side);
        let (low, high) = sides.fold((0.0_f32, 0.0_f32), |(a, b), s| (a.min(s), b.max(s)));
        low < 0.0 && high > 0.0
    }

    fn flights_beside(&self, shape: &OrientedBox) -> impl Iterator<Item = &Surface> {
        let floors = self.climbs_near(shape).flat_map(|space| &space.floors);
        let flights = floors.filter_map(|id| self.map.surface(*id)).filter(|f| !f.is_flat());
        flights.filter(move |floor| shared(shape, floor).next().is_some())
    }

    /// Where the first flight beside a wall that starts above its floor does so.
    fn turns_at(&self, shape: &OrientedBox, floor: f32) -> f32 {
        let feet = self.flights_beside(shape).map(|flight| flight.elevation_range().0);
        feet.filter(|foot| *foot > floor + BEARING).fold(f32::INFINITY, f32::min)
    }

    /// Where the stairs beside a wall end, when they go on above the floor it stands on.
    fn leads_to(&self, shape: &OrientedBox, floor: f32) -> f32 {
        let beside = |space: &&Space| self.sides(space, shape).next().is_some();
        let ends = self.climbs_near(shape).filter(beside).map(|space| self.levels(space)[1]);
        ends.filter(|end| *end > floor + BEARING).reduce(f32::max).unwrap_or(f32::INFINITY)
    }

    /// The pieces of a wall that runs along a stair for a part of its length only. Empty when it
    /// borders the same thing all along, or when both would follow the same rules.
    pub fn stretches(&self, part: &Part) -> Vec<Stretch> {
        let shape = &part.shape;
        let foot = shape.bounds().min.y;
        let divider = self.partition(part).map(|wall| wall.divider);
        if divider != Some(Divider::Stair) || self.in_hall(foot) {
            return Vec::new();
        }
        let level = (0..3).filter(|&k| shape.axes()[k].y.abs() < 0.5);
        let Some(k) = level.max_by(|&a, &b| shape.half[a].total_cmp(&shape.half[b])) else {
            return Vec::new();
        };
        let (axis, half) = (shape.axes()[k], shape.half[k]);
        let along = |p: Vec2| (p - shape.center.xz()).dot(axis.xz());
        let mut beside: Vec<[f32; 2]> = self
            .beside_stairs(shape)
            .map(|ends| ends.map(along))
            .map(|[a, b]| [a.min(b) - BEYOND, a.max(b) + BEYOND])
            .collect();
        beside.sort_by(|a, b| a[0].total_cmp(&b[0]));
        // What is too short to read as a wall goes with the stair next to it.
        let mut stairs: Vec<[f32; 2]> = Vec::new();
        for [start, end] in beside {
            let start = if start < ALONG - half { -half } else { start };
            let end = if end > half - ALONG { half } else { end };
            match stairs.last_mut() {
                Some(last) if start < last[1] + ALONG => last[1] = last[1].max(end),
                _ => stairs.push([start, end]),
            }
        }
        let piece = |start: f32, end: f32, stair| {
            let mut shape = *shape;
            shape.center += axis * start.midpoint(end);
            shape.half[k] = (end - start) * 0.5;
            Stretch { shape, stair }
        };
        let mut out = Vec::new();
        let mut from = -half;
        for [start, end] in stairs {
            if start > from {
                out.push(piece(from, start, false));
            }
            out.push(piece(start, end, true));
            from = end;
        }
        if from < half {
            out.push(piece(from, half, false));
        }
        if out.len() > 1 { out } else { Vec::new() }
    }

    /// Whether one of both faces of a wall looks out of the building.
    pub fn faces_outside(&self, shape: &OrientedBox) -> bool {
        let Some((along, across)) = level_axes(shape) else { return false };
        let steps = (2.0 * along.length() / SPACING).ceil().max(1.0) as usize;
        let mut spots = (0..=steps).map(|i| 0.9 * (2.0 * i as f32 / steps as f32 - 1.0));
        let middle = shape.center;
        let away = across.normalize_or_zero() * (across.length() + OUTSIDE);
        spots.any(|share| {
            let at = middle.xz() + along * share;
            [away, -away].iter().any(|side| !self.envelope.holds(at + side, middle.y, 0.0))
        })
    }

    /// Whether a part runs along a side of a stair for more than its own end.
    fn bounds_stair(&self, shape: &OrientedBox) -> bool {
        self.beside_stairs(shape).next().is_some()
    }

    /// Both ends of every side of a stair, as far as a part runs along it.
    fn beside_stairs(&self, shape: &OrientedBox) -> impl Iterator<Item = [Vec2; 2]> {
        self.climbs_near(shape).flat_map(move |space| self.sides(space, shape))
    }

    fn sides(&self, space: &Space, shape: &OrientedBox) -> impl Iterator<Item = [Vec2; 2]> {
        let floors = space.floors.iter().filter_map(|id| self.map.surface(*id));
        floors.flat_map(move |floor| shared(shape, floor))
    }

    /// Elevations of the lowest and of the highest floor of a space.
    fn levels(&self, space: &Space) -> [f32; 2] {
        let floors = space.floors.iter().filter_map(|id| self.map.surface(*id));
        let ranges = floors.map(Surface::elevation_range);
        ranges.fold([f32::MAX, f32::MIN], |[a, b], (low, high)| [a.min(low), b.max(high)])
    }

    /// Stairs that a part may stand beside, by its elevation alone.
    fn climbs_near(&self, shape: &OrientedBox) -> impl Iterator<Item = &Space> {
        let bounds = shape.bounds();
        self.spaces.iter().filter(move |space| {
            let [low, high] = self.levels(space);
            // The walls around its last landing stand on the next storey.
            let beside = bounds.max.y > low + DIVIDES && bounds.min.y < high + BEARING;
            high - low > CLIMB && beside
        })
    }

    /// Whether a space next to a part goes on above the ceiling of the storey.
    fn bounds_void(&self, shape: &OrientedBox, floor: f32) -> bool {
        let Some(print) = shape.footprint() else { return false };
        let near = |space: &&Space| {
            let stands = space.floor_at(self.map, shape.center.xz()).map(|(_, level)| level);
            stands.is_some_and(|level| (level - floor).abs() < BEARING)
                && space.outline.gap(&print) < BESIDE
        };
        self.spaces.iter().filter(near).any(|space| space.height.is_finite() && space.height > TALL)
    }
}

/// Half extents of a box in plan, the longer one first.
fn level_axes(shape: &OrientedBox) -> Option<(Vec2, Vec2)> {
    let sides = shape.axes().into_iter().zip(shape.half.to_array());
    let mut level: Vec<Vec2> =
        sides.filter(|(axis, _)| axis.y.abs() < 0.5).map(|(axis, half)| axis.xz() * half).collect();
    level.sort_by(|a, b| b.length().total_cmp(&a.length()));
    Some((*level.first()?, *level.get(1)?))
}

/// The stretches of the edges of a floor that a part follows in plan, right beside them.
fn shared(shape: &OrientedBox, floor: &Surface) -> impl Iterator<Item = [Vec2; 2]> {
    let corners = shape.corners();
    floor.boundary.edges().filter_map(move |(a, b)| {
        let along = (b - a).normalize_or_zero();
        let mut outward = along.perp();
        if outward.dot(floor.boundary.center() - a) > 0.0 {
            outward = -outward;
        }
        let span = |axis: Vec2| {
            let reach = corners.iter().map(|p| axis.dot(p.xz() - a));
            reach.fold((f32::MAX, f32::MIN), |(low, high), at| (low.min(at), high.max(at)))
        };
        let ((near, _), (start, end)) = (span(outward), span(along));
        let (start, end) = (start.max(0.0), end.min(a.distance(b)));
        let follows = (-0.1..BESIDE).contains(&near) && end - start >= ALONG;
        follows.then(|| [a + along * start, a + along * end])
    })
}

#[cfg(test)]
mod tests {
    use district_demo::{District, Layout};
    use strate_core::id::PartId;

    use super::*;
    use crate::verdict::Masses;

    /// The engine reads the geometry, never these names.
    #[test]
    fn walls_are_told_apart_by_what_lies_on_both_sides() {
        let district = District::of(Layout::Scale);
        let masses = Masses::of(&district.structure, &district.program.envelopes);
        let masses = masses.with_partitions(&district.map, &district.spaces);
        let divider = |name: &str| masses.partition(PartId::from_name(name)).map(|w| w.divider);
        for (name, expected) in [
            // Around the corridor, the flat and the closed rooms.
            ("residence/0/wall/north/3", Divider::Rooms),
            ("residence/0/rear/wall", Divider::Rooms),
            ("residence/1/flat/wall/1", Divider::Rooms),
            ("residence/3/wall/south", Divider::Rooms),
            // The entrance hall takes two storeys.
            ("residence/0/party/1", Divider::Void),
            ("residence/0/wall/south/1", Divider::Void),
            // Around the stairs, their last landing included, and between two flights.
            ("residence/0/core/east", Divider::Stair),
            ("residence/first/spine/1", Divider::Stair),
            ("residence/3/core/east", Divider::Stair),
            ("residence/4/wall/north", Divider::Stair),
            // The same wall two storeys further up no longer meets a stair.
            ("residence/6/wall/north", Divider::Rooms),
            ("works/wall/north", Divider::Hall),
            ("kiosk/wall/back", Divider::Outside),
        ] {
            assert_eq!(divider(name), Some(expected), "{name}");
        }
        for name in ["residence/0/slab", "residence/0/south/head", "plate/residence/hall"] {
            assert_eq!(divider(name), None, "{name}");
        }
    }

    /// A corridor wall that meets a stair borders it over a few meters, and rooms further on. The
    /// pieces fill the wall exactly, and the part of the world stays one.
    #[test]
    fn a_long_wall_belongs_to_a_stair_only_beside_it() {
        let district = District::of(Layout::Scale);
        let masses = Masses::of(&district.structure, &district.program.envelopes);
        let masses = masses.with_partitions(&district.map, &district.spaces);
        assert!(masses.describes(&district.structure));
        let rooms = Divider::Rooms;
        for (wall, stairs, expected) in [
            ("residence/2/wall/north", vec!["first/2"], vec![rooms, Divider::Stair, rooms]),
            (
                "residence/3/wall/north",
                vec!["first/3", "second/3"],
                vec![Divider::Stair, rooms, Divider::Stair, rooms],
            ),
            ("residence/4/wall/north", vec!["second/4"], vec![Divider::Stair, rooms]),
            ("residence/5/wall/north", vec!["second/5"], vec![Divider::Stair, rooms]),
        ] {
            let whole = district.structure.part_named(wall).unwrap();
            let pieces = masses.structure.parts().filter(|p| masses.whole(p.id) == whole.id);
            let mut pieces: Vec<&Part> = pieces.collect();
            pieces.sort_by(|a, b| a.shape.center.x.total_cmp(&b.shape.center.x));
            let dividers = pieces.iter().map(|p| masses.partition(p.id).unwrap().divider);
            assert_eq!(dividers.collect::<Vec<_>>(), expected, "{wall}");
            let (all, mut reached) = (whole.shape.bounds(), whole.shape.bounds().min.x);
            for piece in &pieces {
                let own = piece.shape.bounds();
                assert!((own.min.x - reached).abs() < 1e-3, "{wall}: {own:?} after {reached}");
                assert!((own.min.yz() - all.min.yz()).length() < 1e-3);
                assert!((own.max.yz() - all.max.yz()).length() < 1e-3);
                reached = own.max.x;
            }
            assert!((reached - all.max.x).abs() < 1e-3, "{wall}");
            // Every landing keeps the wall in front of it, and a little more.
            for stair in stairs {
                let floor = district.map.surface_named(&format!("residence/{stair}")).unwrap();
                let (min, max) = floor.boundary.bounds();
                let holds = |p: &&&Part| {
                    let own = p.shape.bounds();
                    own.min.x <= (min.x - 1.0).max(all.min.x) && own.max.x >= max.x + 1.0
                };
                let own = pieces.iter().find(holds).map(|p| masses.partition(p.id).unwrap());
                assert_eq!(own.map(|w| w.divider), Some(Divider::Stair), "{wall}, {stair}");
            }
        }
        // Every other wall is judged as it was built.
        assert_eq!(masses.structure.parts().len(), district.structure.parts().len() + 7);
        let plain = Masses::of(&district.structure, &[]);
        let plain = plain.with_partitions(&district.map, &district.spaces);
        assert_eq!(plain.structure.parts().len(), district.structure.parts().len());
    }

    /// The piece above a doorway goes with the wall on both sides of it.
    #[test]
    fn a_wall_includes_what_stands_on_it() {
        let district = District::of(Layout::Scale);
        let masses = Masses::of(&district.structure, &district.program.envelopes);
        let masses = masses.with_partitions(&district.map, &district.spaces);
        let wall =
            |k: u8| masses.partition(PartId::from_name(&format!("residence/1/flat/wall/{k}")));
        assert!(wall(0).is_some());
        assert_eq!(wall(0), wall(1));
        // A beam of the frame is no wall, although some touch it.
        let beam = |name: &str| masses.partition(PartId::from_name(name));
        assert!(beam("viaduct/booth/lintel").is_some());
        assert_eq!(beam("residence/1/south/head"), None);
        assert_eq!(beam("viaduct/crosshead"), None);
    }
}
