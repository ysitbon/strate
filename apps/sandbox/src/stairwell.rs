//! Walls around a stair stand still while someone uses it.
//!
//! A stair used to follow the figure: the wall between two flights went up and down with each
//! landing, the one at the back rose after a few steps, and the walls around the entrance opened
//! from a few meters away. What is left of them now depends on the storey and on the direction of
//! the camera. These checks visit every place of a storey, then walk.

use std::collections::BTreeMap;

use bevy::math::Vec3Swizzles;
use bevy::prelude::*;
use district_demo::Layout;
use strate_core::geometry::OrientedBox;
use strate_core::id::PartId;
use strate_core::structure::Role;

use crate::azimuth::{ORIGINAL, wrapped};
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
/// side the camera may look from. The wall between two flights has tests of its own.
#[test]
fn the_walls_of_a_storey_have_one_height_wherever_the_figure_is() {
    let mut place = Place::of(Layout::Scale);
    let spots = on_stairs(&place, "residence/");
    for k in 0..8 {
        place.side.azimuth = wrapped(ORIGINAL + 45.0 * k as f32);
        let ends = gather(&spots, |spot| {
            place.judge(*spot, &Look::default(), |scene, look| {
                let parts = place.masses.assembly.parts().iter().enumerate();
                let own = parts.filter_map(|(i, part)| {
                    let building = place.masses.building(*part)?;
                    let storey = look.storeys.get(&building)?;
                    place.masses.partition(*part)?;
                    if place.masses.structure.part(*part)?.name.contains("/spine/") {
                        return None;
                    }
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
        place.side.azimuth = wrapped(ORIGINAL + 45.0 * k as f32);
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
            [4.7, -21.2],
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
        &[[2.2, -17.6], [2.2, -22.5], [4.7, -22.5], [4.7, -21.2], [2.2, -22.5], [2.2, -17.6]],
    ),
    (
        "residence/wash-house",
        [-2.0, -18.0],
        &[
            [-8.0, -17.6],
            [-12.4, -17.6],
            [-12.4, -22.5],
            [-9.9, -22.5],
            [-9.9, -21.2],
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

/// A wall that a stair turns around.
struct Turn {
    /// The stair, and the number of the turn.
    stair: &'static str,
    k: u8,
    /// Floor that its first flight starts from, with its elevation.
    start: &'static str,
    foot: f32,
    /// Middle of the first flight and of the second one.
    x: [f32; 2],
    /// Where both flights meet the landing at the foot, and the half landing.
    z: [f32; 2],
    rise: f32,
}

impl Turn {
    const fn of_works(k: u8, start: &'static str) -> Self {
        let (x, z) = ([-40.2, -37.7], [0.2, -6.55]);
        Self { stair: "works/stairs", k, start, foot: GANTRY * k as f32, x, z, rise: HALF }
    }

    const fn of_house(stair: &'static str, west: f32, k: u8, start: &'static str) -> Self {
        let (x, z) = ([west, west + 2.6], [-18.7, -21.4]);
        Self { stair, k, start, foot: 3.4 * k as f32, x, z, rise: 1.7 }
    }

    fn wall(&self) -> PartId {
        PartId::from_name(&format!("{}/spine/{}", self.stair, self.k))
    }

    /// A place beside the wall, by the share of the way to the half landing.
    fn beside(&self, flight: usize, way: f32) -> [f32; 2] {
        [self.x[flight], self.z[0] + (self.z[1] - self.z[0]) * way]
    }
}

const TURNS: [Turn; 7] = [
    Turn::of_house("residence/first", 2.15, 0, "residence/first/0"),
    Turn::of_house("residence/first", 2.15, 1, "residence/first/1"),
    Turn::of_house("residence/first", 2.15, 2, "residence/first/2"),
    Turn::of_house("residence/second", -12.45, 3, "residence/second/3"),
    Turn::of_house("residence/second", -12.45, 4, "residence/second/4"),
    Turn::of_works(0, "works/aisle"),
    Turn::of_works(1, "works/gantry"),
];

/// These are all the walls with a flight on both sides, in both layouts.
#[test]
fn every_wall_between_two_flights_is_found() {
    for layout in [Layout::Scale, Layout::Reference] {
        let place = Place::of(layout);
        let parts = place.masses.assembly.parts().iter();
        let found = parts.filter(|part| place.masses.parts_flights(**part));
        let name = |part: &PartId| place.masses.structure.part(*part).unwrap().name.clone();
        // A parapet goes on beside the last landing of each stair, above the flights.
        let parapets = ["residence/first/spine/3", "residence/second/spine/5"];
        let found = found.map(name).filter(|name| !parapets.contains(&name.as_str())).collect();
        let mut expected: Vec<String> =
            TURNS.iter().map(|turn| format!("{}/spine/{}", turn.stair, turn.k)).collect();
        if layout == Layout::Reference {
            expected.clear();
        }
        let sorted = |mut names: Vec<String>| {
            names.sort();
            names
        };
        assert_eq!(sorted(found), sorted(expected), "{layout:?}");
    }
}

/// The flight in front of the wall between two flights has it at its back. Seen from there, the
/// wall goes up to the next storey and hides the flight below. It never hides the figure.
#[test]
fn the_wall_between_two_flights_stands_behind_whoever_climbs_past_it() {
    let place = Place::of(Layout::Scale);
    for turn in &TURNS {
        let i = place.masses.assembly.index(turn.wall()).unwrap();
        let name = |flight: &str| format!("{}/{}/{flight}", turn.stair, turn.k);
        let below = place.district.map.surface_named(&name("up")).unwrap();
        // A player reported the places at 0.42 in the works, and at 0.6 in the residence.
        // The second place is as close to the wall as a body comes.
        for (way, aside) in [0.75, 0.6, 0.42, 0.3].into_iter().flat_map(|w| [(w, 0.0), (w, 0.82)]) {
            let [x, z] = turn.beside(1, way);
            let feet = place.at(&name("on"), [x - aside, z]);
            let at = format!("{} at {:.1} m", name("on"), feet.position.y);
            place.judge(feet, &Look::default(), |scene, look| {
                let mut left = place.bounds(i);
                left.max.y = place.top(scene, &look, i, left.min.midpoint(left.max).xz()).unwrap();
                assert_eq!(left, place.bounds(i), "{at}: it is whole");
                let wall = OrientedBox::from_bounds(left);
                let hides =
                    |at: Vec3| wall.meets_segment(at + Vec3::Y * 0.1, at + scene.offset, 0.0);
                let steps: Vec<Vec3> =
                    below.boundary.grid(0.35).into_iter().map(|p| below.at(p)).collect();
                let hidden = steps.iter().filter(|at| hides(**at)).count() as f32;
                // The flights of the residence are half as high, so more of the one below shows.
                let share = if turn.rise > 2.0 { 0.7 } else { 0.45 };
                assert!(hidden > share * steps.len() as f32, "{at}: {hidden} of {}", steps.len());
                let wide = Vec3::new(-scene.offset.z, 0.0, scene.offset.x).normalize() * 0.2;
                let body = (0..27).map(|n| {
                    let (height, side) = ((n / 3) as f32 * 0.2, (n % 3) as f32 - 1.0);
                    feet.position + Vec3::Y * height + wide * side
                });
                assert!(body.into_iter().all(|at| !hides(at)), "{at}: it hides the figure");
            });
        }
    }
}

/// The same rule in a storey, from every side: whole behind the flight in use, and 1.8 m above the
/// floor of the storey from everywhere else.
#[test]
fn the_wall_of_a_stair_in_a_storey_is_whole_behind_the_flight_in_use_only() {
    let mut place = Place::of(Layout::Scale);
    let spots = on_stairs(&place, "residence/");
    for k in 0..8 {
        place.side.azimuth = wrapped(ORIGINAL + 45.0 * k as f32);
        let across = place.eye(Vec3::ZERO).normalize().x;
        let wrong = gather(&spots, |spot| {
            let name = &place.district.map.surface(spot.surface).unwrap().name;
            place.judge(*spot, &Look::default(), |scene, look| {
                let storey = look.storeys.values().next().map_or(0.0, |storey| storey.floor);
                let here = TURNS.iter().filter(|turn| {
                    turn.stair.starts_with("residence") && (turn.foot - storey).abs() < 0.1
                });
                let wrong = here.filter_map(|turn| {
                    let i = place.masses.assembly.index(turn.wall()).unwrap();
                    let bounds = place.bounds(i);
                    let top = place.top(scene, &look, i, bounds.min.midpoint(bounds.max).xz())?;
                    let own = |flight: &str| *name == format!("{}/{}/{flight}", turn.stair, turn.k);
                    let foot = if own("on") { turn.foot + turn.rise } else { turn.foot };
                    let climbed = spot.position.y - foot;
                    let before = own("up") && across < 0.01 || own("on") && across > -0.01;
                    let whole = before && climbed > 0.3 && climbed < turn.rise - 0.3;
                    let expected = if whole { bounds.max.y } else { turn.foot + COMMON };
                    let right = (top - expected).abs() < SEEN;
                    (!right).then(|| format!("{name} {:?}: {top} for {expected}", spot.position))
                });
                wrong.collect()
            })
        });
        assert!(wrong.is_empty(), "turned by {k}/8: {} {:?}", wrong.len(), wrong[0]);
    }
}

/// The wall between two flights rises once the figure climbs in front of it, and is cut again on
/// the landing where the figure turns behind it. Steps, stops and changes of direction in between
/// leave it alone.
#[test]
fn the_wall_between_two_flights_moves_once_for_each_turn() {
    const HALFWAY: f32 = 1.2;
    // Each leg ends with a stop on one of the two flights. The last word says whether the wall is
    // whole.
    const LEGS: [(usize, f32, bool); 16] = [
        (0, 0.5, false),
        (0, 0.2, false),
        (0, 0.8, false),
        (0, HALFWAY, false),
        (1, HALFWAY, false),
        // One step up the second flight stays within the slack, and so does one step down it.
        (1, 0.96, false),
        (1, HALFWAY, false),
        (1, 0.6, true),
        (1, 0.43, true),
        (1, 0.8, true),
        (1, 0.96, true),
        (1, 0.6, true),
        (1, HALFWAY, false),
        (0, HALFWAY, false),
        (0, 0.6, false),
        (0, 0.2, false),
    ];
    let walks: Vec<_> = TURNS.iter().flat_map(|turn| RATES.map(|rate| (turn, rate))).collect();
    let wrong = gather(&walks, |(turn, rate)| {
        let mut wrong = Vec::new();
        let mut walk = Walk::starting(*rate, turn.start, turn.beside(0, -0.15));
        walk.wait(1.0, |_| {});
        let mut before = false;
        for (n, (flight, way, expected)) in LEGS.into_iter().enumerate() {
            let mut moves = Moves::default();
            walk.along(&[turn.beside(flight, way)], |app| moves.watch(app));
            walk.wait(1.0, |app| moves.watch(app));
            let verdicts = &walk.app.world().resource::<Reveal>().verdicts();
            let end = verdicts.get(&turn.wall()).map(|v| v.treatment);
            let low = turn.foot + COMMON;
            let cut = matches!(end, Some(Treatment::CutAt(at)) if (at - low).abs() < SEEN);
            let right = if expected { end.is_none() } else { cut };
            let turns = moves.count.get(&turn.wall()).and_then(|n| n.values().max()).copied();
            if !right || turns.unwrap_or(0) != usize::from(expected != before) {
                let place = format!("{}/{} at {rate} Hz, leg {n}", turn.stair, turn.k);
                wrong.push(format!("{place}: {end:?}, moved {turns:?}"));
            }
            before = expected;
        }
        wrong
    });
    assert!(wrong.is_empty(), "{wrong:#?}");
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
