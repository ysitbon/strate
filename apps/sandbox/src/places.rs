//! The places a person has to understand: where they stand, and where a few steps lead.
//!
//! A place is the room above a floor. Places are found by walking: from the feet, through open
//! portals, along slopes and stairs. One that cannot be reached is never one of them, however
//! close it is, and the next flight of a stair counts like the next room. Nothing here knows
//! where the camera is.

use std::collections::BTreeMap;

use bevy::math::Vec3Swizzles;
use bevy::prelude::*;
use strate_core::geometry::{ConvexPolygon, closest_on_segment, perp};
use strate_core::id::{SpaceId, SurfaceId};
use strate_core::prism::Prism;
use strate_core::space::{Space, Spaces};
use strate_core::surface::{Footing, Surface, WalkMap};

/// Places shown at the same time, those on their way out included. Shared with the shader.
pub const PLACES: usize = 16;
/// Sides of the outline of a place. Shared with the shader.
pub const SIDES: usize = 12;

/// Height left standing along open ground, in meters.
const CURB: f32 = 0.3;
/// Height from which the room above a floor starts. What is lower is the ground itself.
const GROUND: f32 = 0.12;
/// Highest point of a room to keep in view, above its floor.
const TALL: f32 = 5.0;
/// The same above open ground: a person and some air.
const OUTDOORS: f32 = 2.4;
/// Distance kept from the faces of the walls, so that they are never part of the room.
const INSET: f32 = 0.04;
/// Distance from a portal to the side of a floor that it leads through.
const DOORSTEP: f32 = 0.5;
/// Distance added before a place that was shown is left out again.
const LEAVE: f32 = 1.0;
/// Half width of the room kept in sight around the body, and its height. The feet and the
/// ground they touch belong to it.
const BODY: f32 = 1.0;
const BODY_TALL: f32 = 1.95;
/// Distance from the middle of the body to what may stand in front of it.
pub const GIRTH: f32 = 0.05;
/// Samples of the body itself. They come first, before the ground around the feet.
pub const FIGURE: usize = 5;
/// Samples of one doorway, and the most doorways looked at in one room.
pub const WAY: usize = 6;
pub const WAYS: usize = 64 / WAY;
/// Height from which that room starts. What is lower is the ground itself.
const ANKLE: f32 = 0.15;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum PlaceId {
    /// The figure itself. It comes before any other.
    Body,
    /// All floors of a level room.
    Space(SpaceId),
    /// One flight, one landing, or open ground.
    Floor(SurfaceId),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Place {
    pub id: PlaceId,
    pub prism: Prism,
    /// Height of the base of the prism above the floor.
    pub foot: f32,
    pub floors: Vec<SurfaceId>,
    /// Points of the ground, to tell how much of the place is hidden.
    pub samples: Vec<Vec3>,
    /// Distance walked from the feet.
    pub away: f32,
    /// Sides of the floor that no open way leads through. A wall along one of them closes it.
    pub closed: Vec<[Vec2; 2]>,
    /// Openings that lead out of a room.
    pub ways: Vec<Way>,
}

/// A doorway, seen from the room that it leads out of.
#[derive(Clone, Debug, PartialEq)]
pub struct Way {
    /// Points of the opening, between the knees and the head of a person.
    pub samples: [Vec3; WAY],
    /// Direction into the room.
    pub inward: Vec2,
}

/// How far to look, in meters.
#[derive(Clone, Copy, Debug)]
pub struct Reach {
    /// Distance walked to a place that still shows.
    pub walk: f32,
    /// Half side of the open ground shown around the feet.
    pub ground: f32,
    /// Height left standing of what surrounds a room: enough to read a wall, low enough to look
    /// over.
    pub foot: f32,
}

pub fn around(
    map: &WalkMap,
    spaces: &Spaces,
    footing: Footing,
    reach: Reach,
    was_shown: impl Fn(PlaceId) -> bool,
) -> Vec<Place> {
    let feet = footing.position;
    let slope = map.surface(footing.surface).map_or(Vec2::ZERO, Surface::gradient);
    let mut out = vec![body(feet, slope)];
    for (floor, away) in floors_within(map, footing, reach.walk + LEAVE) {
        let space = spaces.of_floor(floor);
        let Some(surface) = map.surface(floor) else { continue };
        let whole = space.filter(|space| is_level(map, space));
        let id = whole.map_or(PlaceId::Floor(floor), |space| PlaceId::Space(space.id));
        if out.iter().any(|p| p.id == id) || out.len() == PLACES / 2 {
            continue;
        }
        if away > reach.walk && !was_shown(id) {
            continue;
        }
        let border = whole.map_or(&surface.boundary, |space| &space.outline);
        let (outline, floors, foot, height) = match (whole, space) {
            (Some(space), _) => {
                (Some(space.outline.clone()), space.floors.clone(), reach.foot, space.height)
            }
            (None, Some(space)) => {
                (Some(surface.boundary.clone()), vec![floor], reach.foot, space.height)
            }
            (None, None) => {
                let near = around_feet(surface, feet.xz(), reach.ground);
                (near.intersection(&surface.boundary), vec![floor], CURB, OUTDOORS)
            }
        };
        let height = if height.is_finite() { height.min(TALL) } else { OUTDOORS };
        let Some(outline) =
            outline.and_then(|o| o.offset(-INSET)).filter(|o| o.points().len() <= SIDES)
        else {
            continue;
        };
        let slope = surface.gradient();
        let level = surface.height_at(Vec2::ZERO);
        let samples = ground(&outline, |p| surface.at(p));
        let outline_center = outline.center();
        let mut prism = Prism::new(outline, slope, level + GROUND, height - GROUND - INSET);
        prism.foot = foot - GROUND;
        let closed = closed_sides(map, border, &floors);
        let ways =
            if space.is_some() { ways_out(map, outline_center, &floors) } else { Vec::new() };
        out.push(Place { id, prism, foot: GROUND, floors, samples, away, closed, ways });
    }
    out
}

/// The room a body takes up, over ground that may slope.
pub fn body(feet: Vec3, slope: Vec2) -> Place {
    let outline = ConvexPolygon::rect(feet.xz() - BODY, feet.xz() + BODY);
    let level = feet.y - slope.dot(feet.xz());
    let prism = Prism::new(outline, slope, level + ANKLE, BODY_TALL - ANKLE);
    // The ground around the feet counts as much as the body.
    let ground = [Vec3::X, Vec3::Z, Vec3::NEG_X, Vec3::NEG_Z]
        .map(|side| side * 0.45 + Vec3::Y * (slope.dot(side.xz()) * 0.45 + 0.1));
    let figure: [Vec3; FIGURE] = [0.2, 0.55, 0.9, 1.3, 1.7].map(|up| Vec3::Y * up);
    let samples = figure.into_iter().chain(ground).map(|offset| feet + offset).collect();
    Place {
        id: PlaceId::Body,
        prism,
        foot: ANKLE,
        floors: Vec::new(),
        samples,
        away: 0.0,
        closed: Vec::new(),
        ways: Vec::new(),
    }
}

/// Open portals that lead out of a room, in the order of its floors.
fn ways_out(map: &WalkMap, center: Vec2, floors: &[SurfaceId]) -> Vec<Way> {
    let exits = floors.iter().flat_map(|id| map.exits(*id).map(move |portal| (*id, portal)));
    let ways = exits.filter(|(id, portal)| !floors.contains(&portal.other(*id))).map(|(_, p)| {
        let [a, b] = p.ends;
        let side = perp((b - a).xz().normalize_or_zero());
        let inward = if side.dot(center - a.xz()) < 0.0 { -side } else { side };
        let at = |across: f32, up: f32| a.lerp(b, across) + Vec3::Y * up;
        let samples = [
            at(0.25, 0.5),
            at(0.75, 0.5),
            at(0.25, 1.1),
            at(0.75, 1.1),
            at(0.25, 1.7),
            at(0.75, 1.7),
        ];
        Way { samples, inward }
    });
    ways.take(WAYS).collect()
}

/// Sides of a floor, or of a room, without an open portal to somewhere else.
fn closed_sides(map: &WalkMap, border: &ConvexPolygon, floors: &[SurfaceId]) -> Vec<[Vec2; 2]> {
    let exits = floors.iter().flat_map(|id| map.exits(*id).map(move |portal| (*id, portal)));
    let ways: Vec<Vec2> = exits
        .filter(|(id, portal)| !floors.contains(&portal.other(*id)))
        .map(|(_, portal)| portal.middle().xz())
        .collect();
    let is_closed = |a: Vec2, b: Vec2| {
        !ways.iter().any(|way| closest_on_segment(*way, a, b).0.distance(*way) < DOORSTEP)
    };
    border.edges().filter(|(a, b)| is_closed(*a, *b)).map(|(a, b)| [a, b]).collect()
}

/// Floors in the order of the distance walked to them, the one under the feet first.
fn floors_within(map: &WalkMap, from: Footing, reach: f32) -> Vec<(SurfaceId, f32)> {
    let mut open: BTreeMap<SurfaceId, (f32, Vec3)> =
        BTreeMap::from([(from.surface, (0.0, from.position))]);
    let mut done: Vec<(SurfaceId, f32)> = Vec::new();
    while let Some((floor, (away, at))) =
        open.iter().min_by(|a, b| a.1.0.total_cmp(&b.1.0).then(a.0.cmp(b.0))).map(|(k, v)| (*k, *v))
    {
        open.remove(&floor);
        done.push((floor, away));
        for portal in map.exits(floor) {
            let beyond = portal.other(floor);
            if done.iter().any(|(id, _)| *id == beyond) {
                continue;
            }
            let [a, b] = portal.ends;
            let (_, share) = closest_on_segment(at.xz(), a.xz(), b.xz());
            let gate = a.lerp(b, share);
            let away = away + gate.distance(at);
            if away <= reach && open.get(&beyond).is_none_or(|(known, _)| away < *known) {
                // Past the first threshold the way on starts in its middle. From the closest
                // point, a step to the side on a landing would change every distance beyond.
                let start = if floor == from.surface { gate } else { portal.middle() };
                open.insert(beyond, (away, start));
            }
        }
    }
    done
}

/// Whether all floors of a space lie at one elevation.
fn is_level(map: &WalkMap, space: &Space) -> bool {
    let mut floors = space.floors.iter().filter_map(|id| map.surface(*id));
    let first = floors.next().filter(|s| s.is_flat()).map(|s| s.center().y);
    first.is_some_and(|y| floors.all(|s| s.is_flat() && (s.center().y - y).abs() < 0.05))
}

/// A square around the feet, turned like the floor so that its sides follow the street.
fn around_feet(surface: &Surface, feet: Vec2, half: f32) -> ConvexPolygon {
    let edges = surface.boundary.edges().map(|(a, b)| b - a);
    let along = edges.max_by(|a, b| a.length_squared().total_cmp(&b.length_squared()));
    let u = along.unwrap_or(Vec2::X).normalize_or(Vec2::X) * half;
    let v = perp(u);
    ConvexPolygon::new(vec![feet - u - v, feet + u - v, feet + u + v, feet - u + v])
        .unwrap_or_else(|| ConvexPolygon::rect(feet - half, feet + half))
}

/// Enough points to measure a share, on the finest grid that stays affordable.
fn ground(outline: &ConvexPolygon, at: impl Fn(Vec2) -> Vec3) -> Vec<Vec3> {
    let grids = (0..12).map(|i| outline.grid(0.7 + 0.35 * i as f32));
    let points = grids.into_iter().find(|g| g.len() <= 48).unwrap_or_default();
    let points = if points.is_empty() { vec![outline.center()] } else { points };
    points.into_iter().map(|p| at(p) + Vec3::Y * 0.1).collect()
}
