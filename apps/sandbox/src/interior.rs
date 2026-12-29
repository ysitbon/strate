//! What stands between the rooms of a building, read from its geometry alone.
//!
//! These are facts about the world. Neither the camera nor the figure changes them. What to draw
//! of each kind is up to [`crate::partitions`].

use bevy::math::Vec3Swizzles;
use bevy::prelude::*;
use strate_core::contract::Envelope;
use strate_core::geometry::OrientedBox;
use strate_core::space::Spaces;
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
        let [floor, ceiling] = *self.storeys.iter().find(stands)?;
        if top < floor + DIVIDES {
            return None;
        }
        let divider = if self.faces_outside(&part.shape) {
            Divider::Outside
        } else if self.bounds_stair(&part.shape) {
            Divider::Stair
        } else if ceiling - floor > TALL {
            Divider::Hall
        } else if self.bounds_void(&part.shape, floor) {
            Divider::Void
        } else {
            Divider::Rooms
        };
        Some(Partition { divider, floor })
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
        let bounds = shape.bounds();
        self.spaces.iter().any(|space| {
            let floors = || space.floors.iter().filter_map(|id| self.map.surface(*id));
            let ranges = floors().map(Surface::elevation_range);
            let (low, high) =
                ranges.fold((f32::MAX, f32::MIN), |(a, b), (low, high)| (a.min(low), b.max(high)));
            // The walls around its last landing stand on the next storey.
            let beside = bounds.max.y > low + DIVIDES && bounds.min.y < high + BEARING;
            high - low > CLIMB && beside && floors().any(|floor| runs_along(shape, floor))
        })
    }

    /// Whether a space next to a part goes on above the ceiling of the storey.
    fn bounds_void(&self, shape: &OrientedBox, floor: f32) -> bool {
        let Some(print) = shape.footprint() else { return false };
        let near = |space: &&strate_core::space::Space| {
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

/// Whether a part follows an edge of a floor in plan, right beside it.
fn runs_along(shape: &OrientedBox, floor: &Surface) -> bool {
    let corners = shape.corners();
    floor.boundary.edges().any(|(a, b)| {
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
        let shared = end.min(a.distance(b)) - start.max(0.0);
        (-0.1..BESIDE).contains(&near) && shared >= ALONG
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
        let masses = masses.with_partitions(&district.structure, &district.map, &district.spaces);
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

    /// The piece above a doorway goes with the wall on both sides of it.
    #[test]
    fn a_wall_includes_what_stands_on_it() {
        let district = District::of(Layout::Scale);
        let masses = Masses::of(&district.structure, &district.program.envelopes);
        let masses = masses.with_partitions(&district.structure, &district.map, &district.spaces);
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
