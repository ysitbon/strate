//! Walls around a stair stand still while someone uses it.
//!
//! A stair used to follow the figure: the wall between two flights went up and down with each
//! landing, the one at the back rose after a few steps, and the walls around the entrance opened
//! from a few meters away. What is left of them now depends on the storey and on the direction of
//! the camera. These checks visit every place of a storey, then walk.

use std::collections::BTreeMap;
use std::f32::consts::TAU;

use bevy::math::Vec3Swizzles;
use district_demo::Layout;
use strate_core::id::PartId;
use strate_core::structure::Role;

use crate::coherence::{Look, Place, gather};
use crate::steady::{Moves, RATES, Tour, Walk, name};

/// Height shared by everything that is cut, in meters above the floor in use.
const COMMON: f32 = 1.8;
/// Differences smaller than this go unnoticed, in meters.
const SEEN: f32 = 0.05;
/// Distance from an edge that a body keeps, in meters.
const BODY: f32 = 0.3;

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

/// An open stair in a hall has no storeys around it. Its walls follow its own full landings: the
/// turn in use is cut, the one above waits, and the one below stands.
#[test]
fn the_walls_of_an_open_stair_follow_its_landings() {
    const GANTRY: f32 = 8.5;
    const HEAD: f32 = 17.0;
    let mut place = Place::of(Layout::Scale);
    let spots = on_stairs(&place, "works/");
    let wall = |k: u8| {
        let part = PartId::from_name(&format!("works/stairs/spine/{k}"));
        place.masses.assembly.index(part).unwrap()
    };
    let walls = [wall(0), wall(1)];
    for k in 0..8 {
        place.turn = TAU * k as f32 / 8.0;
        let wrong = gather(&spots, |spot| {
            place.judge(*spot, &Look::default(), |scene, look| {
                let tops = walls.map(|i| {
                    let bounds = place.bounds(i);
                    place.top(scene, &look, i, bounds.min.midpoint(bounds.max).xz())
                });
                let y = spot.position.y;
                let expected = if y < GANTRY - 0.5 {
                    [Some(COMMON), None]
                } else if y < HEAD - 0.5 {
                    [Some(GANTRY), Some(GANTRY + COMMON)]
                } else {
                    [Some(GANTRY), Some(HEAD + 1.0)]
                };
                let same = |(a, b): (Option<f32>, Option<f32>)| {
                    a.is_some() == b.is_some() && (a.unwrap_or(0.0) - b.unwrap_or(0.0)).abs() < SEEN
                };
                let right = tops.into_iter().zip(expected).all(same);
                (!right).then(|| format!("{:?}: {tops:?}", spot.position)).into_iter().collect()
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
            [-37.7, -2.0],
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
