//! Where walls, facades and frames end once they are cut.
//!
//! A player found cuts that did not match: a facade far lower than the walls that meet it, a
//! wall beside a stair above its neighbors, posts without their bases. These checks hold the
//! heights at the places reported, then everywhere, with the camera turned around the figure:
//! nothing here may depend on the side it looks from.

use std::collections::BTreeMap;
use std::f32::consts::TAU;

use bevy::math::Vec3Swizzles;
use bevy::prelude::*;
use district_demo::Layout;
use strate_core::id::PartId;

use crate::coherence::{Look, Place, gather};
use crate::steady::{Moves, RATES, Tour, Walk, name};
use crate::verdict::{Reason, Scene, Treatment};

/// Height shared by everything that is cut, in meters above the floor in use.
const COMMON: f32 = 1.8;
/// Height left of a wall that would still hide the stair in use.
const LOWER: f32 = 0.8;
/// Height of the cut below the roof of the works, in meters.
const HALL: f32 = 17.35;
/// Differences smaller than this go unnoticed, in meters.
const SEEN: f32 = 0.05;
/// Directions from which the camera looks at the figure.
const TURNS: usize = 8;

/// What stands on a floor: how high it ends above the feet, and the parts concerned.
type Ends = (f32, &'static [&'static str]);

/// The seven places reported, with the elements marked on each capture.
const REPORTED: [(&str, [f32; 2], &[Ends]); 7] = [
    (
        "residence/rear",
        [-0.97, -21.05],
        &[(
            COMMON,
            &[
                "residence/0/core/west",
                "residence/0/rear/wall",
                "residence/0/wall/north/1",
                "residence/0/north/pier/2/0",
                "residence/0/north/pier/2/1",
                "residence/0/north/pier/13",
                "residence/0/north/pier/22",
                "residence/post/0/5",
            ],
        )],
    ),
    (
        "residence/corridor",
        [0.98, -15.08],
        &[(
            COMMON,
            &[
                "residence/0/core/west",
                "residence/0/core/east",
                "residence/0/rear/wall",
                "residence/0/wall/north/1",
                "residence/0/wall/south/1",
            ],
        )],
    ),
    (
        "residence/door",
        [4.45, -2.1],
        &[(
            COMMON,
            &[
                "residence/0/south/pier/0",
                "residence/0/south/pier/5",
                "residence/0/party/1",
                "residence/0/party/2",
                "residence/0/wall/south/1",
            ],
        )],
    ),
    ("low/east", [20.83, 2.47], &[]),
    (
        "works/floor",
        [-27.1, 1.7],
        &[
            (HALL, &["works/stairs/post/4"]),
            (
                COMMON,
                &["works/east/middle/base/1", "works/door/jamb/north", "works/door/jamb/south"],
            ),
        ],
    ),
    ("works/stairs/0/on", [-38.15, -0.8], &[]),
    ("high/passage", [-18.9, -5.97], &[]),
];

/// Every part a player pointed at ends where its neighbors do.
#[test]
fn the_places_reported_show_their_walls_at_one_height() {
    let place = Place::of(Layout::Scale);
    let mut wrong = Vec::new();
    for (surface, at, groups) in REPORTED {
        let at = place.at(surface, at);
        place.judge(at, &Look::default(), |scene, look| {
            for (height, parts) in groups {
                for part in *parts {
                    let i = place.masses.assembly.index(PartId::from_name(part)).expect(part);
                    let bounds = place.bounds(i);
                    let middle = bounds.min.midpoint(bounds.max).xz();
                    let top = place.top(scene, &look, i, middle).map(|top| top - at.position.y);
                    if top.is_none_or(|top| (top - height).abs() > SEEN) {
                        wrong.push(format!("{part} from {surface}: {top:?}, not {height}"));
                    }
                }
            }
        });
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// Visits a layout with the camera at several angles around the figure.
fn all_around(read: impl Fn(&Place, Vec3, &Scene, &Look) -> Vec<String> + Sync) {
    let mut place = Place::of(Layout::Scale);
    let spots = place.spots(4.0);
    for k in 0..TURNS {
        place.turn = TAU * k as f32 / TURNS as f32;
        let found = gather(&spots, |spot| {
            place.judge(*spot, &Look::default(), |scene, look| {
                let found = read(&place, spot.position, scene, &look);
                found.into_iter().map(|what| format!("{:?}: {what}", spot.position)).collect()
            })
        });
        let first = &found[..found.len().min(8)];
        assert!(found.is_empty(), "turned by {k}/{TURNS}: {}, first {first:#?}", found.len());
    }
}

/// The same promise as for the camera of the game, from every side.
#[test]
fn nothing_hangs_in_the_air_whatever_the_side_the_camera_looks_from() {
    all_around(|place, _, scene, look| place.incoherent(scene, look));
}

/// A storey shows its floor plan at one height, with one lower step for what still hides a flight
/// in use.
#[test]
fn a_storey_is_cut_at_one_height_whatever_the_side_the_camera_looks_from() {
    all_around(|place, _, _, look| {
        let map = &place.district.map;
        let stairs = look.focus.floors().any(|floor| !map.surface(floor).unwrap().is_flat());
        let heights = if stairs { &[COMMON, LOWER][..] } else { &[COMMON][..] };
        let parts = place.masses.assembly.parts().iter().enumerate();
        let other = parts.filter_map(|(i, part)| {
            let verdict = look.verdicts.get(part)?;
            let storey = look.storeys.get(&place.masses.building(*part)?)?;
            let ordinary = storey.floor.is_finite() && storey.ceiling - storey.floor < 3.9;
            let Treatment::CutAt(level) = verdict.treatment else { return None };
            let height = level - storey.floor;
            let known = heights.iter().any(|h| (height - h).abs() < SEEN);
            let own = verdict.reason == Reason::Boundary && ordinary;
            (own && !known && level < place.bounds(i).max.y - SEEN).then(|| {
                let name = &place.masses.structure.part(*part).unwrap().name;
                format!("{name} ends {height:.2} m above its floor")
            })
        });
        other.collect()
    });
}

/// Both sides of a doorway, and the wall that goes on from them, end together.
#[test]
fn both_sides_of_a_doorway_end_together() {
    const DOORS: [[&str; 2]; 2] = [
        ["works/door/jamb/north", "works/east/middle/base/1"],
        ["residence/0/party/1", "residence/0/party/2"],
    ];
    all_around(|place, _, scene, look| {
        let doors = DOORS.iter().filter_map(|parts| {
            let index = |part| place.masses.assembly.index(PartId::from_name(part)).expect(part);
            let own = parts.map(|part| place.bounds(index(part)));
            // One may be built higher than the other.
            let shorter = own[0].max.y.min(own[1].max.y);
            let ends = parts.map(|part| {
                let bounds = place.bounds(index(part));
                let middle = bounds.min.midpoint(bounds.max).xz();
                place.top(scene, look, index(part), middle).map_or(0.0, |top| top.min(shorter))
            });
            ((ends[0] - ends[1]).abs() > SEEN).then(|| format!("{parts:?} end at {ends:?}"))
        });
        doors.collect()
    });
}

/// The frame of the stair of the works, and the wall behind its flights, stay around a figure
/// that climbs in front of them.
#[test]
fn the_frame_of_an_open_stair_stays_whole() {
    const FRAME: [&str; 5] = [
        "works/stairs/post/3",
        "works/stairs/post/4",
        "works/stairs/spine/1",
        "works/stairs/edge/1",
        "plate/works/head",
    ];
    let place = Place::of(Layout::Scale);
    place.judge(place.at("works/stairs/0/on", [-38.15, -0.8]), &Look::default(), |scene, look| {
        for part in FRAME {
            let i = place.masses.assembly.index(PartId::from_name(part)).expect(part);
            let bounds = place.bounds(i);
            let top = place.top(scene, &look, i, bounds.min.midpoint(bounds.max).xz());
            // The roof of the hall is gone, and everything ends a little below it.
            let whole = bounds.max.y.min(HALL) - SEEN;
            assert!(top.is_some_and(|top| top > whole), "{part}: {top:?}");
        }
    });
}

/// The figure right behind a wall is hidden up to its shoulders, and the wall stays where it is.
#[test]
fn a_wall_keeps_its_height_in_front_of_the_figure() {
    const WALL: &str = "works/east/middle/base/1";
    let place = Place::of(Layout::Scale);
    let i = place.masses.assembly.index(PartId::from_name(WALL)).unwrap();
    let bounds = place.bounds(i);
    let mut look = Look::default();
    for x in [-28.0, -24.0, -28.0] {
        let (at, next) = place.walk("works/floor", &[[-28.0, -3.0], [x, -3.0]]);
        // From the last place as well as from nowhere.
        for from in [&next, &look] {
            let top = place.judge(at, from, |scene, now| {
                place.top(scene, &now, i, bounds.min.midpoint(bounds.max).xz()).unwrap()
            });
            assert!((top - COMMON).abs() < SEEN, "{top} at {x}, not {COMMON}");
        }
        look = next;
    }
}

/// What is cut from two places of one floor is cut at one height from both, however close to it
/// the figure is. Whether a building is in the way at all still depends on the place.
#[test]
fn a_cut_keeps_its_height_wherever_the_figure_stands_on_a_floor() {
    let place = Place::of(Layout::Scale);
    let map = &place.district.map;
    // A body does not reach the edge of a floor, where the next building begins.
    let spots = place.spots(1.0).into_iter().filter(|spot| {
        let floor = map.surface(spot.surface).unwrap();
        floor.is_flat() && floor.boundary.contains(spot.position.xz(), -0.35)
    });
    let spots: Vec<_> = spots.collect();
    let ends = gather(&spots, |spot| {
        place.judge(*spot, &Look::default(), |scene, look| {
            let cut = look.verdicts.iter().filter_map(|(part, verdict)| {
                let i = place.masses.assembly.index(*part).unwrap();
                let bounds = place.bounds(i);
                let level = scene.kept(*verdict, bounds.min.midpoint(bounds.max).xz());
                let stands = level > bounds.min.y && level < bounds.max.y - SEEN;
                stands.then_some(((spot.surface, *part), level))
            });
            cut.collect()
        })
    });
    let mut levels: BTreeMap<_, [f32; 2]> = BTreeMap::new();
    for (cut, level) in ends {
        let [low, high] = levels.entry(cut).or_insert([level; 2]);
        (*low, *high) = (low.min(level), high.max(level));
    }
    assert!(levels.len() > 3000, "{}", levels.len());
    let moved = levels.iter().filter(|(_, [low, high])| high - low > SEEN).map(|(cut, ends)| {
        let floor = &map.surface(cut.0).unwrap().name;
        (floor.as_str(), place.masses.structure.part(cut.1).unwrap().name.as_str(), ends)
    });
    let moved: Vec<_> = moved.collect();
    assert!(moved.is_empty(), "{moved:#?}");
}

/// The ways between the places reported, out and back.
const WAYS: [Tour; 4] = [
    ("residence/door", [4.45, -2.1], &[[4.2, -8.0], [3.6, -14.6], [0.98, -15.08], [-0.97, -21.05]]),
    ("low/east", [20.83, 2.47], &[[9.0, 3.0], [-18.0, 3.0], [-22.4, 3.0], [-27.1, 1.7]]),
    ("works/stairs/0/up", [-40.2, -0.4], &[[-40.2, -7.8], [-37.7, -7.8], [-38.15, -0.8]]),
    ("high/forecourt", [-18.0, -17.0], &[[-18.9, -5.97], [-16.0, -5.97], [-16.0, -10.0]]),
];

/// One way there, a part moves at most twice: out of the way, then back.
#[test]
fn the_ways_between_these_places_are_steady() {
    for (surface, start, points) in WAYS {
        for rate in RATES {
            let mut walk = Walk::starting(rate, surface, start);
            let mut moves = Moves::default();
            walk.along(points, |app| moves.watch(app));
            walk.wait(1.0, |app| moves.watch(app));
            let most = moves.most().map(|(part, n)| (name(&walk.app, part), n));
            println!("{surface} at {rate} Hz: {most:?}");
            assert!(most.as_ref().is_none_or(|m| m.1 <= 2), "{surface} at {rate} Hz: {most:?}");
        }
    }
}

/// Toward a facade that is already cut, along it, and away again: the walk a player filmed in the
/// lower street, then the same in front of other buildings.
const APPROACHES: [Tour; 3] = [
    ("low/street", [-10.0, 3.0], &[[-10.0, 6.6], [-12.5, 6.6], [-7.5, 6.6], [-10.0, 3.0]]),
    ("low/street", [-10.0, 6.6], &[[-10.0, 3.0], [-10.0, 6.6]]),
    ("low/east", [30.0, 3.0], &[[30.0, 6.6], [28.0, 6.6], [32.0, 6.6], [30.0, 3.0]]),
];

/// A cut says that a building is in the way. It says nothing about how close the figure is.
#[test]
fn walking_up_to_a_facade_that_is_cut_moves_nothing() {
    for (surface, start, points) in APPROACHES {
        for rate in RATES {
            let mut walk = Walk::starting(rate, surface, start);
            let mut moves = Moves::default();
            walk.along(points, |app| moves.watch(app));
            walk.wait(1.0, |app| moves.watch(app));
            let most = moves.most().map(|(part, n)| (name(&walk.app, part), n));
            assert_eq!(most, None, "{surface} from {start:?} at {rate} Hz");
        }
    }
}
