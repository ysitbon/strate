//! Walls that say where a place ends, and what may lower them.
//!
//! A player found rooms without a boundary: next to a corridor, around a landing, above a stair
//! that goes down, and along a terrace. Each case here also checks the opposite: the same kind of
//! wall still gives way once it hides the place or the next steps.

use std::collections::BTreeMap;

use bevy::math::Vec3Swizzles;
use bevy::prelude::*;
use district_demo::Layout;
use strate_core::id::PartId;

use crate::climb::drawn;
use crate::coherence::{Look, Place};
use crate::comparison::DYNAMIC;
use crate::focus::Claim;
use crate::headless::footing;
use crate::partitions::{InteriorWalls, Policy};
use crate::steady::{Moves, RATES, Tour, Walk, name};

/// Differences smaller than this go unnoticed, in meters.
const SEEN: f32 = 0.05;
/// Height left of a wall in front of the figure, in meters.
const LOW: f32 = 0.8;
/// The same for everything that is cut by default.
const COMMON: f32 = 1.8;
/// Height left of the walls of a storey of the residence, in meters.
const STOREY: f32 = 2.35;
/// Both policies under which a wall between two rooms may not be opened from next door, with the
/// height that it keeps.
const KEPT: [(InteriorWalls, f32); 2] =
    [(DYNAMIC, STOREY), (InteriorWalls { policy: Policy::FixedLow, low: 1.8 }, 1.8)];

/// Top of what is left of a part, `None` when nothing is.
fn top(place: &Place, look: &Look, surface: &str, at: [f32; 2], part: &str) -> Option<f32> {
    let i = place.masses.assembly.index(PartId::from_name(part)).expect(part);
    let bounds = place.bounds(i);
    let middle = bounds.min.midpoint(bounds.max).xz();
    place.judge(place.at(surface, at), look, |scene, _| place.top(scene, look, i, middle))
}

/// Judges a place without any past, and gives the tops of some parts above an elevation.
fn tops(place: &Place, surface: &str, at: [f32; 2], parts: &[&str]) -> Vec<Option<f32>> {
    let look = place.look(place.at(surface, at), &Look::default());
    parts.iter().map(|part| top(place, &look, surface, at, part)).collect()
}

fn is(top: Option<f32>, expected: f32) -> bool {
    top.is_some_and(|top| (top - expected).abs() < SEEN)
}

/// The room next door is in view, and no wall between the two moves for it.
#[test]
fn a_neighbor_room_does_not_open_the_walls_of_this_one() {
    let policies = KEPT.map(|(walls, height)| (Place::of(Layout::Scale).with_walls(walls), height));
    let walls = ["residence/0/party/1", "residence/0/wall/south/1", "residence/0/wall/north/2"];
    for (surface, at, next_door) in [
        ("residence/hall", [5.5, -9.0], false),
        ("residence/hall", [4.2, -11.8], true),
        ("residence/first/0", [3.6, -16.8], true),
    ] {
        for (place, height) in &policies {
            let look = place.look(place.at(surface, at), &Look::default());
            let around = look.focus.patches.iter().any(|p| p.claim == Claim::Surroundings);
            assert_eq!(around, next_door, "from {surface} {at:?}");
            for (wall, top) in walls.iter().zip(tops(place, surface, at, &walls)) {
                assert!(is(top, *height), "{wall} from {surface} {at:?}: {top:?}, not {height}");
            }
        }
    }
}

/// Coming from the hall, the walls that were in the way there or at the door stand again.
#[test]
fn the_corridor_looks_the_same_from_the_hall_and_from_the_stairs() {
    let policies = KEPT.map(|(walls, height)| (Place::of(Layout::Scale).with_walls(walls), height));
    let end = [3.5, -16.3];
    let walls = ["residence/0/party/2", "residence/0/wall/south/1", "residence/0/wall/south/2"];
    let ways: [(&str, &[[f32; 2]]); 3] = [
        ("residence/hall", &[[7.9, -11.9], end]),
        ("residence/hall", &[[3.5, -11.9], end]),
        ("residence/first/0", &[[3.0, -17.6], end]),
    ];
    for (from, points) in ways {
        for (place, height) in &policies {
            let (_, look) = place.walk(from, points);
            for wall in walls {
                let top = top(place, &look, "residence/first/foot", end, wall);
                assert!(is(top, *height), "{wall} from {from} {:?}: {top:?}", points[0]);
            }
        }
    }
}

/// The same walls, seen from the side that they hide, when they follow the figure.
#[test]
fn a_wall_right_in_front_of_the_figure_is_low() {
    let place = Place::of(Layout::Scale).with_walls(DYNAMIC);
    let hall = tops(&place, "residence/hall", [5.5, -9.0], &["residence/0/party/2"]);
    assert!(is(hall[0], LOW), "it hides a third of the hall: {hall:?}");
    let wall = ["residence/0/wall/south/1"];
    for x in [-9.0, -5.0, -1.0] {
        let near = tops(&place, "residence/corridor", [x, -14.3], &wall);
        assert!(is(near[0], LOW), "{x}: {near:?}");
    }
}

/// On the landing above a stair that goes down, the walls around stand on their own floor and
/// never end below it, from whichever side one arrives.
#[test]
fn a_landing_keeps_its_walls_above_a_stair_that_goes_down() {
    let place = Place::of(Layout::Scale);
    let end = [3.4, -17.9];
    let ways: [(&str, &[[f32; 2]]); 3] = [
        ("residence/first/2/half", &[[4.7, -22.4], [4.7, -18.0], end]),
        ("residence/first/3", &[[2.4, -17.7], [-7.0, -17.6], [2.4, -17.7], end]),
        ("residence/first/3", &[[2.4, -18.2], end]),
    ];
    let floor = place.at("residence/first/3", end).position.y;
    for (from, points) in ways {
        let (_, look) = place.walk(from, points);
        for wall in ["residence/3/wall/north", "residence/3/core/east"] {
            let top = top(&place, &look, "residence/first/3", end, wall);
            assert!(top.is_some_and(|top| top > floor + LOW - SEEN), "{wall}: {top:?}");
        }
    }
}

/// On the last steps up to that floor, the same wall is between the figure and the camera. One
/// that follows the figure waits.
#[test]
fn a_wall_of_the_next_floor_waits_until_one_gets_there() {
    let place = Place::of(Layout::Scale).with_walls(DYNAMIC);
    let (_, look) = place.walk("residence/first/1/on", &[[5.2, -21.2], [5.2, -19.2]]);
    let wall = "residence/2/core/east";
    let on = top(&place, &look, "residence/first/1/on", [5.2, -19.2], wall);
    assert_eq!(on, None, "it would hide the feet");
    let arrived = tops(&place, "residence/first/2", [5.2, -17.6], &[wall]);
    assert!(arrived[0].is_some_and(|top| top > 6.8 + LOW - SEEN), "{arrived:?}");
}

/// By default, a stair looks the same from the other end of the floor and from its own steps. Only
/// the wall behind the second flight goes up to the next storey.
#[test]
fn a_stair_does_not_open_on_the_way_to_it() {
    let place = Place::of(Layout::Scale);
    let walls = ["residence/3/second/east/1", "residence/second/spine/3"];
    for (surface, at) in [
        ("residence/first/3", [3.4, -17.9]),
        ("residence/wash-house", [-7.6, -17.6]),
        ("residence/second/3", [-12.4, -17.6]),
        ("residence/second/3/up", [-12.4, -20.0]),
        ("residence/second/3/half", [-11.0, -22.4]),
        ("residence/second/3/on", [-9.8, -20.6]),
    ] {
        for (wall, top) in walls.iter().zip(tops(&place, surface, at, &walls)) {
            let behind = surface.ends_with("/on") && wall.contains("spine");
            let end = if behind { 13.6 } else { 10.2 + COMMON };
            assert!(is(top, end), "{wall} from {surface}: {top:?}");
        }
    }
}

/// When walls follow the figure, a stair at the other end of the floor keeps those around its
/// flight. The one on this side gives way once the figure is on that flight.
#[test]
fn a_stair_further_away_stays_enclosed() {
    let place = Place::of(Layout::Scale).with_walls(DYNAMIC);
    let walls = ["residence/3/second/east/1", "residence/second/spine/3"];
    let far = tops(&place, "residence/first/3", [3.4, -17.9], &walls);
    let flight = place.district.map.surface_named("residence/second/3/on").unwrap();
    for (wall, top) in walls.iter().zip(far) {
        let whole = place.masses.assembly.index(PartId::from_name(wall)).unwrap();
        let whole = place.bounds(whole).max.y.min(flight.elevation_range().1);
        assert!(top.is_some_and(|top| top > whole - 0.45), "{wall}: {top:?} of {whole}");
    }
    let center = flight.boundary.center();
    let on = tops(&place, "residence/second/3/on", center.to_array(), &walls[..1]);
    assert!(on[0].is_none_or(|top| top < far_top(&place, walls[0]) - SEEN), "{on:?}");
}

fn far_top(place: &Place, wall: &str) -> f32 {
    place.bounds(place.masses.assembly.index(PartId::from_name(wall)).unwrap()).max.y
}

const REAR: &str = "residence/4/north/head";
const LANDING: &str = "plate/residence/second/5";

/// From one landing to the next, the wall behind the stair and the wall of the corridor stay. The
/// next landing shows as soon as it covers nothing.
#[test]
fn a_climb_keeps_the_wall_behind_it_and_shows_where_it_leads() {
    let policies = KEPT.map(|(walls, height)| (Place::of(Layout::Scale).with_walls(walls), height));
    let way = [[-12.1, -18.5], [-12.4, -20.5], [-12.3, -22.1]];
    let stops = || 1..=way.len();
    for ((place, height), n) in policies.iter().flat_map(|p| stops().map(move |n| (p, n))) {
        let (at, look) = place.walk("residence/second/4", &way[..n]);
        let surface = &place.district.map.surface(at.surface).unwrap().name;
        let here = at.position.xz().to_array();
        let rear = top(place, &look, surface, here, REAR);
        assert!(is(rear, far_top(place, REAR)), "from {surface}: {rear:?}");
        // In front of the first landing, the wall of the corridor is low when walls follow the
        // figure. Further up it hides nothing of the way.
        let wall = top(place, &look, surface, here, "residence/4/wall/north");
        let expected = 13.6 + if n == 1 && *height != COMMON { LOW } else { *height };
        assert!(is(wall, expected), "from {surface}: {wall:?}");
        // On the flight, the landing above is between the figure and the camera.
        let landing = top(place, &look, surface, here, LANDING);
        if n == 2 {
            assert_eq!(landing, None, "from {surface}");
        } else if n == 3 {
            assert!(landing.is_some(), "from {surface}");
        }
    }
}

/// The house beside a terrace leaves down to the common height above the terrace, although a court
/// further away lies lower. Its door stays open.
#[test]
fn a_terrace_keeps_its_edge_and_its_opening() {
    let place = Place::of(Layout::Scale);
    let sills = ["residence/0/north/sill/0/0", "residence/0/north/sill/0/1"];
    for x in [-10.0, -6.8, -2.0, 3.0] {
        for (sill, top) in sills.iter().zip(tops(&place, "court/terrace", [x, -25.4], &sills)) {
            assert!(is(top, 0.9), "{sill} is no higher than that, from {x}: {top:?}");
        }
        let piers = ["residence/0/north/pier/1", "residence/0/north/pier/3"];
        for (pier, top) in piers.iter().zip(tops(&place, "court/terrace", [x, -25.4], &piers)) {
            assert!(is(top, 1.8), "{pier} from {x}: {top:?}");
        }
    }
    // The opening between the two is a real one.
    let bounds =
        |part: &str| place.bounds(place.masses.assembly.index(PartId::from_name(part)).unwrap());
    let (west, east) = (bounds(sills[0]), bounds(sills[1]));
    let door = [0.5 * (west.max.x + east.min.x), 0.5 * (west.min.z + west.max.z)];
    assert!(east.min.x - west.max.x > 1.0);
    let at = place.at("court/terrace", [-6.8, -25.4]);
    let fills = place.judge(at, &Look::default(), |scene, look| {
        let count = place.masses.assembly.parts().len();
        let filled = (0..count).filter(|&i| {
            let own = place.bounds(i);
            let there = own.min.x < door[0] && own.max.x > door[0];
            let there = there && own.min.z < door[1] && own.max.z > door[1];
            let stands = own.min.y < 0.7 && own.max.y > 0.3;
            there && stands && place.top(scene, &look, i, door.into()).is_some_and(|t| t > 0.3)
        });
        filled.count()
    });
    assert_eq!(fills, 0, "something stands in the doorway");
}

/// Tops of everything drawn, by part.
fn view(app: &mut App) -> BTreeMap<PartId, f32> {
    let mut out: BTreeMap<PartId, f32> = BTreeMap::new();
    for piece in drawn(app).into_iter().filter(|p| p.height > SEEN) {
        let top = out.entry(piece.part).or_insert(f32::MIN);
        *top = top.max(piece.foot + piece.height);
    }
    out
}

/// The four walks between the places above: there, a stop, back, and there again. Parts move a
/// few times at most, rest while the figure does, and end the same both times.
#[test]
fn walks_between_these_places_are_steady() {
    let walks: [Tour; 4] = [
        ("residence/second/4", [-12.1, -18.5], &[[-12.4, -20.5], [-12.3, -22.1]]),
        ("residence/first/3", [1.4, -17.7], &[[3.4, -17.6], [2.4, -18.2], [4.7, -18.0]]),
        ("residence/hall", [5.5, -9.0], &[[3.6, -12.6], [3.4, -15.0], [3.6, -16.8]]),
        ("court/terrace", [-11.0, -25.4], &[[-6.8, -25.4], [2.0, -25.4]]),
    ];
    for rate in RATES {
        for (surface, start, points) in walks {
            let mut walk = Walk::starting(rate, surface, start);
            let mut back: Vec<[f32; 2]> = points.iter().rev().skip(1).copied().collect();
            back.push(start);
            let mut ends = Vec::new();
            for way in [points, &back, points] {
                let mut moves = Moves::default();
                walk.along(way, |app| moves.watch(app));
                walk.wait(0.6, |app| moves.watch(app));
                let most = moves.most().map(|(part, n)| (name(&walk.app, part), n));
                assert!(most.as_ref().is_none_or(|m| m.1 <= 2), "{rate} Hz, {surface}: {most:?}");
                let mut rest = Moves::default();
                walk.wait(0.5, |app| rest.watch(app));
                assert_eq!(rest.most(), None, "{rate} Hz, {surface}: it moves at rest");
                ends.push(view(&mut walk.app));
            }
            let same = |part: &PartId| {
                let top = |k: usize| ends[k].get(part).copied().unwrap_or(f32::MIN);
                (top(0) - top(2)).abs() < SEEN
            };
            let other = ends[0].keys().chain(ends[2].keys()).find(|part| !same(part));
            let other = other.map(|part| name(&walk.app, *part));
            let at = footing(&mut walk.app).position;
            assert_eq!(other, None, "{rate} Hz, {surface}: another view at {at:?}");
        }
    }
}
