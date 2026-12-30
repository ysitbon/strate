//! Walls around a stair stand still while someone uses it.
//!
//! A stair used to follow the figure: the wall between two flights went up and down with each
//! landing, the one at the back rose after a few steps, and the walls around the entrance opened
//! from a few meters away. What is left of them now depends on the storey and on the direction of
//! the camera. These checks visit every place of a storey, then walk.

use std::collections::BTreeMap;
use std::f32::consts::TAU;

use bevy::math::Vec3Swizzles;
use bevy::prelude::*;
use district_demo::Layout;
use strate_core::geometry::OrientedBox;
use strate_core::id::PartId;
use strate_core::structure::Role;

use crate::coherence::{Look, Place, gather};
use crate::reveal::Reveal;
use crate::steady::{Moves, RATES, Tour, Walk, name};
use crate::verdict::Treatment;

/// Height shared by everything that is cut, in meters above the floor in use.
const COMMON: f32 = 1.8;
/// Differences smaller than this go unnoticed, in meters.
const SEEN: f32 = 0.05;
/// Distance from an edge that a body keeps, in meters.
const BODY: f32 = 0.3;

/// Landings of the stair of the works, in meters.
const HALF: f32 = 4.25;
const GANTRY: f32 = 8.5;
const HEAD: f32 = 17.0;

/// Up and down every stair, with a stop at each landing.
fn on_stairs(place: &Place, stair: &str) -> Vec<strate_core::surface::Footing> {
    let map = &place.district.map;
    let spots = place.spots(0.6).into_iter().filter(|spot| {
        let floor = map.surface(spot.surface).unwrap();
        floor.name.contains(stair) && floor.boundary.contains(spot.position.xz(), -BODY)
    });
    spots.collect()
}

/// The place of the figure on a storey says nothing about the height of its walls, from every
/// side the camera may look from.
#[test]
fn the_walls_of_a_storey_have_one_height_wherever_the_figure_is() {
    let mut place = Place::of(Layout::Scale);
    let spots = on_stairs(&place, "residence/");
    for k in 0..8 {
        place.turn = TAU * k as f32 / 8.0;
        let ends = gather(&spots, |spot| {
            place.judge(*spot, &Look::default(), |scene, look| {
                let parts = place.masses.assembly.parts().iter().enumerate();
                let own = parts.filter_map(|(i, part)| {
                    let building = place.masses.building(*part)?;
                    let storey = look.storeys.get(&building)?;
                    place.masses.partition(*part)?;
                    let bounds = place.bounds(i);
                    let top = place.top(scene, &look, i, bounds.min.midpoint(bounds.max).xz());
                    Some(((*part, (storey.floor * 100.0) as i32), top.unwrap_or(f32::MIN)))
                });
                own.collect()
            })
        });
        let mut heights: BTreeMap<_, [f32; 2]> = BTreeMap::new();
        for (wall, top) in ends {
            let [low, high] = heights.entry(wall).or_insert([top; 2]);
            (*low, *high) = (low.min(top), high.max(top));
        }
        assert!(heights.len() > 300, "{}", heights.len());
        let moved = heights.iter().filter(|(_, [low, high])| high - low > SEEN);
        let moved: Vec<_> = moved
            .map(|((part, floor), ends)| {
                let name = &place.masses.structure.part(*part).unwrap().name;
                format!("{name} at {ends:?} from the storey at {floor} cm")
            })
            .collect();
        assert!(moved.is_empty(), "turned by {k}/8: {moved:#?}");
    }
}

/// An open stair in a hall has no storeys around it. The wall between its flights is whole behind
/// the flight in use, and cut above the flight it would hide. The turn above waits, and the one
/// below stands.
#[test]
fn the_wall_of_an_open_stair_is_cut_for_the_flight_it_hides_only() {
    let mut place = Place::of(Layout::Scale);
    let spots = on_stairs(&place, "works/");
    let wall = |k: u8| {
        let part = PartId::from_name(&format!("works/stairs/spine/{k}"));
        place.masses.assembly.index(part).unwrap()
    };
    let walls = [wall(0), wall(1)];
    for k in 0..8 {
        place.turn = TAU * k as f32 / 8.0;
        // Along the wall, the camera sees both flights in front of it.
        let across = place.eye(Vec3::ZERO).normalize().x;
        let (first_hides, second_hides) = (across > 0.01, across < -0.01);
        let wrong = gather(&spots, |spot| {
            place.judge(*spot, &Look::default(), |scene, look| {
                let tops = walls.map(|i| {
                    let bounds = place.bounds(i);
                    place.top(scene, &look, i, bounds.min.midpoint(bounds.max).xz())
                });
                let name = &place.district.map.surface(spot.surface).unwrap().name;
                let turn = if spot.position.y < GANTRY - 0.5 { 0.0 } else { GANTRY };
                let climbed = spot.position.y - turn;
                let within = |foot: f32| climbed > foot + 0.3 && climbed < foot + HALF - 0.3;
                let own = if climbed >= GANTRY - 0.5 {
                    None
                } else if name.ends_with("/up") {
                    (first_hides || !within(0.0)).then_some(COMMON)
                } else if name.ends_with("/on") && climbed > 0.0 && !second_hides {
                    (!within(HALF)).then_some(COMMON)
                } else if climbed > HALF - 0.01 && second_hides {
                    Some(HALF + COMMON)
                } else {
                    Some(COMMON)
                };
                let expected = if turn == 0.0 {
                    [Some(own.unwrap_or(GANTRY)), None]
                } else {
                    [Some(GANTRY), Some(own.map_or(HEAD + 1.0, |own| GANTRY + own))]
                };
                let same = |(a, b): (Option<f32>, Option<f32>)| {
                    a.is_some() == b.is_some() && (a.unwrap_or(0.0) - b.unwrap_or(0.0)).abs() < SEEN
                };
                let right = tops.into_iter().zip(expected).all(same);
                let report = || format!("{name} {:?}: {tops:?} for {expected:?}", spot.position);
                (!right).then(report).into_iter().collect()
            })
        });
        assert!(wrong.is_empty(), "turned by {k}/8: {} {:?}", wrong.len(), wrong[0]);
    }
}

/// Toward a stair, onto it, a stop on the way, back, around the half landing, and away again,
/// without reaching the next storey.
const WITHIN: [Tour; 4] = [
    (
        "residence/corridor",
        [-1.0, -15.2],
        &[
            [3.4, -15.4],
            [2.2, -17.6],
            [2.2, -20.4],
            [2.2, -18.0],
            [2.2, -22.5],
            [4.7, -22.5],
            [4.7, -20.8],
            [4.7, -22.5],
            [2.2, -22.5],
            [2.2, -17.6],
            [3.4, -15.4],
            [-1.0, -15.2],
        ],
    ),
    (
        "residence/first/2",
        [3.4, -17.4],
        &[[2.2, -17.6], [2.2, -22.5], [4.7, -22.5], [4.7, -20.8], [2.2, -22.5], [2.2, -17.6]],
    ),
    (
        "residence/wash-house",
        [-2.0, -18.0],
        &[
            [-8.0, -17.6],
            [-12.4, -17.6],
            [-12.4, -22.5],
            [-9.9, -22.5],
            [-9.9, -20.8],
            [-9.9, -22.5],
            [-12.4, -22.5],
            [-12.4, -17.6],
            [-2.0, -18.0],
        ],
    ),
    (
        "works/floor",
        [-30.0, 5.0],
        &[
            [-38.0, 5.0],
            [-40.2, 1.2],
            [-40.2, -7.8],
            [-37.7, -7.8],
            [-37.7, -6.3],
            [-37.7, -7.8],
            [-40.2, -7.8],
            [-40.2, 1.2],
            [-38.0, 5.0],
            [-30.0, 5.0],
        ],
    ),
];

/// Moves of what a stair is made of: walls, posts, beams and floors of the building in use.
fn moves_of(walk: &Walk, moves: &Moves, owner: &str) -> Vec<(String, usize)> {
    let structure = &walk.app.world().resource::<crate::verdict::Masses>().structure;
    let count = moves.count.iter().filter(|(part, _)| {
        let part = structure.part(**part).unwrap();
        part.name.starts_with(owner) && part.role == Role::Wall
    });
    count.map(|(part, n)| (name(&walk.app, *part), *n.values().max().unwrap())).collect()
}

fn owner(surface: &str) -> &str {
    surface.split('/').next().unwrap()
}

#[test]
fn using_a_stair_moves_none_of_its_walls_before_the_next_storey() {
    for (surface, start, points) in WITHIN {
        for rate in RATES {
            let mut walk = Walk::starting(rate, surface, start);
            let mut moves = Moves::default();
            walk.along(points, |app| moves.watch(app));
            walk.wait(1.0, |app| moves.watch(app));
            let moved = moves_of(&walk, &moves, owner(surface));
            assert!(moved.is_empty(), "{surface} at {rate} Hz: {moved:?}");
        }
    }
}

/// The flight in front of the wall between two flights has it at its back. Seen from there, the
/// wall goes up to the next storey and hides the flight below. It never hides the figure.
#[test]
fn the_wall_between_two_flights_stands_behind_whoever_climbs_past_it() {
    let place = Place::of(Layout::Scale);
    // The two places a player reported, 6.7 m and 14.8 m up.
    for (k, z, up) in [(0, -2.66, 6.7), (1, -3.29, 14.8)] {
        let own = PartId::from_name(&format!("works/stairs/spine/{k}"));
        let i = place.masses.assembly.index(own).unwrap();
        let feet = place.at(&format!("works/stairs/{k}/on"), [-37.7, z]);
        assert!((feet.position.y - up).abs() < 0.05, "{:?}", feet.position);
        let below = place.district.map.surface_named(&format!("works/stairs/{k}/up")).unwrap();
        place.judge(feet, &Look::default(), |scene, look| {
            let mut left = place.bounds(i);
            left.max.y = place.top(scene, &look, i, left.min.midpoint(left.max).xz()).unwrap();
            assert_eq!(left, place.bounds(i), "{up} m: it is whole");
            let wall = OrientedBox::from_bounds(left);
            let hides = |at: Vec3| wall.meets_segment(at + Vec3::Y * 0.1, at + scene.offset, 0.0);
            let steps: Vec<Vec3> =
                below.boundary.grid(0.35).into_iter().map(|p| below.at(p)).collect();
            let hidden = steps.iter().filter(|at| hides(**at)).count() as f32;
            assert!(hidden > 0.7 * steps.len() as f32, "{up} m: {hidden} of {}", steps.len());
            assert!((0..9).all(|h| !hides(feet.position + Vec3::Y * 0.2 * h as f32)), "{up} m");
        });
    }
}

/// The wall between two flights of an open stair rises once the figure climbs in front of it, and
/// is cut again on the landing where the figure turns behind it. Steps, stops and changes of
/// direction in between leave it alone.
#[test]
fn the_wall_of_an_open_stair_moves_once_for_each_turn() {
    const WEST: f32 = -40.2;
    const EAST: f32 = -37.7;
    // Each leg ends with a stop. The last word says whether the wall of that turn is whole.
    const LEGS: [([f32; 2], bool); 16] = [
        ([WEST, -3.0], false),
        ([WEST, -1.0], false),
        ([WEST, -5.0], false),
        ([WEST, -7.8], false),
        ([EAST, -7.8], false),
        // One step up the second flight stays within the slack, and so does one step down it.
        ([EAST, -6.3], false),
        ([EAST, -7.8], false),
        ([EAST, -4.0], true),
        ([EAST, -2.7], true),
        ([EAST, -5.5], true),
        ([EAST, -6.3], true),
        ([EAST, -4.0], true),
        ([EAST, -7.8], false),
        ([WEST, -7.8], false),
        ([WEST, -4.0], false),
        ([WEST, -1.0], false),
    ];
    for (k, start, foot) in [(0, "works/aisle", 0.0), (1, "works/gantry", GANTRY)] {
        let wall = PartId::from_name(&format!("works/stairs/spine/{k}"));
        for rate in RATES {
            let mut walk = Walk::starting(rate, start, [WEST, 1.2]);
            walk.wait(1.0, |_| {});
            let mut before = false;
            for (n, (to, expected)) in LEGS.into_iter().enumerate() {
                let mut moves = Moves::default();
                walk.along(&[to], |app| moves.watch(app));
                walk.wait(1.0, |app| moves.watch(app));
                let verdicts = &walk.app.world().resource::<Reveal>().verdicts();
                let end = verdicts.get(&wall).map(|v| v.treatment);
                let cut =
                    matches!(end, Some(Treatment::CutAt(at)) if (at - foot - COMMON).abs() < SEEN);
                let right = if expected { end.is_none() } else { cut };
                assert!(right, "{rate} Hz, turn {k}, leg {n}: {end:?}");
                let turns = moves.count.get(&wall).and_then(|n| n.values().max()).copied();
                let once = usize::from(expected != before);
                assert_eq!(turns.unwrap_or(0), once, "{rate} Hz, turn {k}, leg {n}");
                before = expected;
            }
        }
    }
}

/// A storey opens and the one below closes. Each wall takes part in it once.
#[test]
fn a_wall_moves_once_for_each_storey_passed() {
    const UP: [(Tour, usize); 2] = [
        (
            (
                "residence/first/0",
                [2.2, -17.6],
                &[[2.2, -22.5], [4.7, -22.5], [4.7, -17.6], [2.2, -17.6]],
            ),
            1,
        ),
        (
            (
                "works/aisle",
                [-40.2, 1.2],
                &[[-40.2, -7.8], [-37.7, -7.8], [-37.7, 1.2], [-40.2, 1.2]],
            ),
            1,
        ),
    ];
    for ((surface, start, points), most) in UP {
        for rate in RATES {
            let mut walk = Walk::starting(rate, surface, start);
            let mut moves = Moves::default();
            walk.along(points, |app| moves.watch(app));
            walk.wait(1.0, |app| moves.watch(app));
            let moved = moves_of(&walk, &moves, owner(surface));
            assert!(!moved.is_empty());
            let wrong: Vec<_> = moved.iter().filter(|m| m.1 > most).collect();
            assert!(wrong.is_empty(), "{surface} at {rate} Hz: {wrong:?}");
        }
    }
}
