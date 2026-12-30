//! The three policies for the walls between rooms, held against one another.
//!
//! The tests cover what each policy promises. The study at the end measures all three on the same
//! walks and prints a table. It takes a while, so it only runs on demand:
//!
//! ```sh
//! cargo test --release -p strate-sandbox study_of_the_interior_walls -- --ignored --nocapture
//! ```

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;

use bevy::math::Vec3Swizzles;
use bevy::prelude::*;
use district_demo::Layout;
use strate_core::geometry::{Bounds, OrientedBox};
use strate_core::id::PartId;
use strate_core::surface::Footing;

use crate::LogicalWorld;
use crate::camera::Framing;
use crate::climb::drawn;
use crate::coherence::{Look, Place, gather};
use crate::headless::{camera_view, footing, hold};
use crate::interior::{Divider, Partition};
use crate::occlusion::Sight;
use crate::partitions::{InteriorWalls, Policy};
use crate::projection::Section;
use crate::report::world_digest;
use crate::reveal::Reveal;
use crate::steady::{Moves, RATES, Tour, Walk, name};
use crate::verdict::{Masses, Reason, Treatment, VerdictSettings};

pub const DYNAMIC: InteriorWalls = InteriorWalls { policy: Policy::Dynamic, low: 1.8 };
const FIXED: InteriorWalls = InteriorWalls { policy: Policy::Fixed, low: 1.8 };
const LOW: InteriorWalls = InteriorWalls { policy: Policy::FixedLow, low: 1.8 };
/// Height of the cut of a storey of the residence above its floor, in meters.
const STOREY: f32 = 2.35;
/// Differences smaller than this go unnoticed, in meters.
const SEEN: f32 = 0.05;

/// Walks through every situation of the comparison. The last four go through the places reported
/// during the fourth review.
const WALKS: [(&str, Tour); 12] = [
    ("Along a wall", ("residence/corridor", [7.4, -15.7], &[[-1.4, -15.7]])),
    ("Right behind a wall", ("residence/corridor", [7.4, -14.1], &[[-1.4, -14.1]])),
    (
        "Into a room and out",
        (
            "residence/gallery",
            [1.0, -14.9],
            &[[-2.6, -14.9], [-2.6, -10.5], [-2.6, -4.0], [-2.6, -14.9], [1.0, -14.9]],
        ),
    ),
    ("Across a narrow corridor", ("residence/hall", [4.2, -11.0], &[[3.6, -17.4], [4.2, -11.0]])),
    ("Toward a doorway", ("residence/hall", [6.8, -4.0], &[[4.6, -12.8]])),
    (
        "Around a corner",
        (
            "residence/corridor",
            [4.0, -14.9],
            &[[-0.6, -14.9], [-0.6, -21.0], [-0.6, -14.9], [4.0, -14.9]],
        ),
    ),
    (
        "Onto a stair and off",
        (
            "residence/corridor",
            [3.4, -15.4],
            &[[2.1, -17.4], [2.1, -21.0], [2.1, -17.4], [3.4, -15.4]],
        ),
    ),
    (
        "Through the works",
        ("works/floor", [-25.6, 3.0], &[[-32.0, 2.0], [-27.0, -6.0], [-25.6, 3.0]]),
    ),
    (
        "Captures 10 and 11",
        ("residence/second/4", [-10.4, -17.4], &[[-12.3, -18.4], [-12.4, -22.4]]),
    ),
    (
        "Capture 12",
        ("residence/first/2/half", [4.7, -22.4], &[[4.7, -17.6], [2.4, -17.7], [-7.0, -17.6]]),
    ),
    (
        "Captures 13 and 14",
        ("residence/hall", [4.6, -4.0], &[[4.2, -8.0], [3.8, -14.8], [3.0, -17.2]]),
    ),
    (
        "Capture 15",
        ("court/terrace", [-12.0, -25.6], &[[-4.6, -25.4], [-0.6, -25.4], [-0.6, -21.0]]),
    ),
];

/// Walls of the storey in use that no policy but the first one moves, with their floor.
fn ordinary(place: &Place, look: &Look) -> Vec<(usize, f32)> {
    let parts = place.masses.assembly.parts().iter().enumerate();
    let own = parts.filter_map(|(i, part)| {
        let wall = place.masses.partition(*part)?;
        let storey = look.storeys.get(&place.masses.building(*part)?)?;
        let ordinary = matches!(wall.divider, Divider::Rooms | Divider::Void);
        (ordinary && (wall.floor - storey.floor).abs() < 0.3).then_some((i, wall.floor))
    });
    own.collect()
}

/// Every place, without any past.
fn everywhere(walls: InteriorWalls, read: impl Fn(&Place, &Footing, &Look) -> Vec<String> + Sync) {
    let place = Place::of(Layout::Scale).with_walls(walls);
    let found =
        gather(&place.spots(4.0), |spot| read(&place, spot, &place.look(*spot, &Look::default())));
    assert!(
        found.is_empty(),
        "{walls}: {}, first {:#?}",
        found.len(),
        &found[..found.len().min(8)]
    );
}

/// The choice of the project owner.
#[test]
fn walls_between_rooms_are_low_and_fixed_unless_asked_otherwise() {
    assert_eq!(VerdictSettings::default().walls, LOW);
    let walk = Walk::starting(60.0, "residence/hall", [5.5, -9.0]);
    assert_eq!(walk.app.world().resource::<VerdictSettings>().walls, LOW);
}

/// Tops of the walls between rooms, from every place inside a building.
#[test]
fn a_fixed_wall_ends_at_one_height_wherever_the_figure_is() {
    for (walls, height) in [
        (FIXED, STOREY),
        (LOW, 1.8),
        (InteriorWalls { low: 1.2, ..LOW }, 1.2),
        // The cut of the storey stays the upper limit.
        (InteriorWalls { low: 3.0, ..LOW }, STOREY),
    ] {
        let place = Place::of(Layout::Scale).with_walls(walls);
        let residence = place.masses.building(PartId::from_name("residence/1/slab/0"));
        let mut seen = 0;
        for spot in place.spots(4.0) {
            place.judge(spot, &Look::default(), |scene, look| {
                for (i, floor) in ordinary(&place, &look) {
                    let part = place.masses.assembly.parts()[i];
                    if place.masses.building(part) != residence {
                        continue;
                    }
                    let own = place.bounds(i);
                    let top = place.top(scene, &look, i, own.min.midpoint(own.max).xz());
                    // Nothing is drawn of what starts higher, and a lower wall is not raised.
                    let level = floor + height;
                    let expected = (own.min.y < level - 0.3).then_some(own.max.y.min(level));
                    let same = match (top, expected) {
                        (Some(top), Some(expected)) => (top - expected).abs() < SEEN,
                        (top, expected) => {
                            top.is_none_or(|t| t - own.min.y < 0.3) && expected.is_none()
                        }
                    };
                    let part = &place.masses.structure.part(part).unwrap().name;
                    assert!(same, "{walls}, {part} from {spot:?}: {top:?}, not {expected:?}");
                    seen += 1;
                }
            });
        }
        assert!(seen > 500, "{seen}");
    }
}

/// A long wall ends in one line. At the cut of its storey, the pieces beside a stair give way for
/// it. At a common height, none does.
#[test]
fn the_pieces_of_a_wall_come_no_higher_than_one_another() {
    for (walls, height) in [(FIXED, STOREY), (LOW, 1.8), (InteriorWalls { low: 1.2, ..LOW }, 1.2)] {
        let place = Place::of(Layout::Scale).with_walls(walls);
        let parts = place.masses.assembly.parts();
        let (mut level, mut lowered) = (0, 0);
        for spot in place.spots(1.0) {
            place.judge(spot, &Look::default(), |scene, look| {
                for (i, part) in parts.iter().enumerate() {
                    let beside = |w: &Partition| w.divider == Divider::Stair;
                    let wall = place.masses.partition(*part).filter(beside);
                    let Some(wall) = wall.filter(|_| place.masses.is_piece(*part)) else {
                        continue;
                    };
                    let storey = place.masses.building(*part).and_then(|b| look.storeys.get(&b));
                    if storey.is_none_or(|s| (s.floor - wall.floor).abs() > 0.3) {
                        continue;
                    }
                    let own = place.bounds(i);
                    let top = place.top(scene, &look, i, own.min.midpoint(own.max).xz());
                    // Nothing is left of it on the last steps up to its floor.
                    let top = top.unwrap_or(f32::MIN);
                    let over = top - wall.floor - height;
                    let name = &place.masses.structure.part(*part).unwrap().name;
                    assert!(over < SEEN, "{walls}, {name} from {spot:?}: {over} too high");
                    if over > -SEEN {
                        level += 1;
                    } else {
                        assert_eq!(look.verdicts[part].reason, Reason::Boundary, "{name}");
                        lowered += 1;
                    }
                }
            });
        }
        assert!(level > 50, "{walls}: {level}");
        assert_eq!(lowered > 30, walls == FIXED, "{walls}: {lowered} lowered");
        assert!(walls == FIXED || lowered == 0, "{walls}: {lowered} lowered");
    }
}

/// Whatever is not a wall between two rooms, or fixed to one, looks the same under both policies
/// kept for comparison. The one in use gives everything that is cut its own height.
#[test]
fn a_policy_kept_for_comparison_only_reaches_the_walls_between_rooms() {
    let dynamic = Place::of(Layout::Scale).with_walls(DYNAMIC);
    everywhere(FIXED, |place, spot, look| {
        let before = dynamic.look(*spot, &Look::default());
        let assembly = &place.masses.assembly;
        let mut own: BTreeSet<usize> = ordinary(place, look).into_iter().map(|w| w.0).collect();
        // The pieces beside a stair end no higher than the others.
        let parts = assembly.parts().iter().enumerate();
        own.extend(parts.filter(|(_, p)| place.masses.is_piece(**p)).map(|(i, _)| i));
        let depends = |i: usize| {
            let host = assembly.host(i);
            own.contains(&host) || assembly.supports(i).any(|s| own.contains(&s))
        };
        let other = assembly.parts().iter().enumerate().filter(|(i, part)| {
            let end = |look: &Look| look.verdicts.get(*part).map(|v| v.treatment);
            !depends(*i) && end(&before) != end(look)
        });
        let name = |part| &place.masses.structure.part(part).unwrap().name;
        other.map(|(_, part)| format!("{} from {spot:?}", name(*part))).collect()
    });
}

/// The railings, the lintels and the panels around a fixed wall still end with what holds them.
#[test]
fn a_fixed_wall_leaves_nothing_in_the_air() {
    for walls in [FIXED, LOW] {
        let place = Place::of(Layout::Scale).with_walls(walls);
        let problems = gather(&place.spots(4.0), |spot| {
            place.judge(*spot, &Look::default(), |scene, look| {
                let found = place.incoherent(scene, &look);
                found.into_iter().map(|what| format!("{spot:?}: {what}")).collect()
            })
        });
        let first = &problems[..problems.len().min(8)];
        assert!(problems.is_empty(), "{walls}: {}, first {first:#?}", problems.len());
    }
}

/// The wall in front of a flight is cut under every policy: for the figure on that flight, or with
/// the walls of the rooms.
#[test]
fn a_stair_opens_under_every_policy() {
    for walls in [DYNAMIC, FIXED, LOW] {
        let place = Place::of(Layout::Scale).with_walls(walls);
        let look = place.look(place.at("residence/first/0/up", [2.1, -20.6]), &Look::default());
        let spine = &look.verdicts[&PartId::from_name("residence/first/spine/0")];
        let reason = if walls == LOW { Reason::Storey } else { Reason::Boundary };
        assert_eq!(spine.reason, reason, "{walls}");
        // The posts and the walls of a high hall as well.
        let look = place.look(place.at("works/floor", [-27.0, 1.0]), &Look::default());
        let lowered = look.verdicts.values().filter(|v| v.reason == Reason::Boundary).count();
        assert!(lowered > 10, "{walls}: {lowered}");
    }
}

/// On one storey, no wall between two rooms moves, at any frame rate.
#[test]
fn walks_do_not_move_a_fixed_wall() {
    for rate in RATES {
        for walls in [FIXED, LOW] {
            for (what, (surface, start, points)) in &WALKS[..7] {
                let mut walk = Walk::under(walls, rate, surface, *start);
                let mut moves = Moves::default();
                walk.along(points, |app| moves.watch(app));
                walk.wait(0.5, |app| moves.watch(app));
                let world = walk.app.world();
                let masses = world.resource::<Masses>();
                let residence = masses.building(PartId::from_name("residence/1/slab/0"));
                let ordinary = |part: &&PartId| {
                    let own = masses.building(**part) == residence;
                    let wall = masses.partition(**part).filter(|_| own);
                    wall.is_some_and(|w| matches!(w.divider, Divider::Rooms | Divider::Void))
                };
                let moved: Vec<String> =
                    moves.count.keys().filter(ordinary).map(|p| name(&walk.app, *p)).collect();
                assert!(moved.is_empty(), "{what}, {walls}, {rate} Hz: {moved:?}");
            }
        }
    }
}

/// What gives way now, in the running view.
fn ends(app: &App) -> BTreeMap<PartId, Treatment> {
    let verdicts = app.world().resource::<Reveal>().verdicts();
    verdicts.iter().map(|(part, verdict)| (*part, verdict.treatment)).collect()
}

/// The key goes through the three policies. Nothing but the walls changes, and every view is the
/// one of a figure that had just been put there, whatever was shown before.
#[test]
fn the_key_changes_the_walls_and_nothing_else() {
    for (surface, start, points) in [
        ("residence/hall", [5.5, -9.0], &[[4.2, -14.9], [-0.6, -14.3]]),
        ("residence/corridor", [3.4, -15.4], &[[2.1, -17.4], [2.1, -20.0]]),
    ] {
        let mut walk = Walk::starting(60.0, surface, start);
        walk.along(points, |_| ());
        // The camera comes to rest.
        walk.wait(4.0, |_| ());
        let state = |app: &mut App| {
            let framing = app.world().resource::<Framing>().name();
            let world = world_digest(&app.world().resource::<LogicalWorld>().0);
            (footing(app), camera_view(app), framing, world)
        };
        let before = state(&mut walk.app);
        let place = Place::of(Layout::Scale);
        let mut views = Vec::new();
        for policy in [Policy::Dynamic, Policy::Fixed, Policy::FixedLow, Policy::Dynamic] {
            hold(&mut walk.app, KeyCode::KeyI, 1);
            let walls = walk.app.world().resource::<VerdictSettings>().walls;
            assert_eq!(walls, InteriorWalls { policy, low: 1.8 });
            let own = ends(&walk.app);
            walk.wait(0.8, |_| ());
            assert_eq!(state(&mut walk.app), before, "{walls}");
            assert_eq!(ends(&walk.app), own, "{walls}: it settles at once");
            let place = Place::of(Layout::Scale).with_walls(walls);
            let fresh = place.look(before.0, &Look::default());
            for i in 0..place.masses.assembly.parts().len() {
                let part = place.masses.assembly.parts()[i];
                let inside =
                    place.masses.building(part).is_some_and(|b| fresh.storeys.contains_key(&b));
                let wall = place.masses.partition(part).filter(|_| inside);
                if wall.is_some_and(|w| matches!(w.divider, Divider::Rooms | Divider::Void)) {
                    let expected = fresh.verdicts.get(&part).map(|v| v.treatment);
                    assert_eq!(
                        own.get(&part).copied(),
                        expected,
                        "{walls}, {}",
                        name(&walk.app, part)
                    );
                }
            }
            views.push(own);
        }
        assert_eq!(views[0], views[3], "the second round shows the same");
        let wall = |view: &BTreeMap<PartId, Treatment>| {
            let ordinary = ordinary(&place, &place.look(before.0, &Look::default()));
            let parts = place.masses.assembly.parts();
            ordinary.iter().map(|(i, _)| view.get(&parts[*i]).copied()).collect::<Vec<_>>()
        };
        assert_ne!(wall(&views[1]), wall(&views[2]));
    }
}

/// Hidden share of the body from every place inside the residence, a meter apart.
fn survey(walls: InteriorWalls) -> Vec<f32> {
    let place = Place::of(Layout::Scale).with_walls(walls);
    let residence = place.masses.building(PartId::from_name("residence/1/slab/0")).unwrap();
    let assembly = &place.masses.assembly;
    gather(&place.spots(1.0), |spot| {
        place.judge(*spot, &Look::default(), |scene, look| {
            if !look.storeys.contains_key(&residence) {
                return Vec::new();
            }
            let feet = spot.position;
            let reach = scene.eye - feet;
            let near = (0..assembly.parts().len()).filter(|&i| {
                let own = place.bounds(i);
                let offset = own.min.midpoint(own.max) - feet;
                let along = (offset.dot(reach) / reach.length_squared()).clamp(0.0, 1.0);
                offset.distance(reach * along) < own.min.distance(own.max) * 0.5 + 1.0
            });
            let solids: Vec<OrientedBox> = near
                .filter_map(|i| {
                    let Bounds { min, max } = place.bounds(i);
                    let top = place.top(scene, &look, i, min.midpoint(max).xz())?;
                    let part = place.masses.structure.part(assembly.parts()[i]).unwrap();
                    if top > max.y - SEEN {
                        return Some(part.shape);
                    }
                    let max = max.with_y(top);
                    (top > min.y + SEEN).then(|| OrientedBox::from_bounds(Bounds { min, max }))
                })
                .collect();
            let body = body(feet, scene.eye);
            let hidden = body.iter().filter(|p| is_hidden(**p, scene.eye, &solids)).count();
            vec![hidden as f32 / body.len() as f32]
        })
    })
}

fn is_hidden(p: Vec3, eye: Vec3, solids: &[OrientedBox]) -> bool {
    let from = p + (eye - p).normalize() * 0.05;
    solids.iter().any(|solid| solid.meets_segment(from, eye, 0.0))
}

/// What one walk looked like under one policy.
#[derive(Default)]
struct Tally {
    frames: usize,
    seconds: f32,
    /// Hidden share of the body, by frame.
    body: Vec<f32>,
    lost: usize,
    /// Times the silhouette came on.
    silhouettes: usize,
    route: f32,
    doors: [usize; 2],
    /// Buildings entered.
    used: BTreeSet<usize>,
    /// Moves of the walls between rooms, then of everything in those buildings.
    moves: [usize; 2],
    steps: usize,
}

/// Points over the figure, turned to the camera.
fn body(feet: Vec3, eye: Vec3) -> Vec<Vec3> {
    let side = (eye - feet).xz().normalize_or_zero().perp() * 0.2;
    let at = |y: f32, k: f32| feet + Vec3::new(side.x * k, y, side.y * k);
    let heights = [0.2, 0.6, 1.0, 1.4, 1.7];
    heights.into_iter().flat_map(|y| [-1.0, 0.0, 1.0].map(|k| at(y, k))).collect()
}

/// Points of the way still to go, half a meter apart over three meters.
fn ahead(left: &[[f32; 2]], place: &Place, from: Footing) -> Vec<Vec3> {
    let mut at = from;
    let mut out = Vec::new();
    let mut walked = 0.0;
    for to in left {
        let to = Vec2::from(*to);
        while at.position.xz().distance(to) > 0.05 && walked < 3.0 {
            let by = (to - at.position.xz()).clamp_length_max(0.1);
            let Some(next) = place.step(at, by) else { return out };
            (at, walked) = (next, walked + by.length());
            if walked >= 0.5 * (out.len() + 1) as f32 {
                out.push(at.position + Vec3::Y * 0.1);
            }
        }
    }
    out
}

fn measure(place: &Place, walls: InteriorWalls, (surface, start, points): Tour) -> Tally {
    const RATE: f32 = 30.0;
    let mut walk = Walk::under(walls, RATE, surface, start);
    let boxes: BTreeMap<Entity, OrientedBox> = {
        let mut sections = walk.app.world_mut().query::<(Entity, &Section)>();
        sections.iter(walk.app.world()).map(|(e, s)| (e, s.bounds)).collect()
    };
    let assembly = &place.masses.assembly;
    let parts = assembly.parts();
    let dividers: Vec<usize> =
        (0..parts.len()).filter(|i| place.masses.partition(parts[*i]).is_some()).collect();
    let print = |i: usize| OrientedBox::from_bounds(place.bounds(i)).footprint().unwrap();
    let mut joints: Vec<(PartId, PartId)> = Vec::new();
    for (k, &i) in dividers.iter().enumerate() {
        let level = |j: usize| (place.bounds(i).min.y - place.bounds(j).min.y).abs() < 0.3;
        let next =
            dividers[k + 1..].iter().filter(|&&j| level(j) && print(i).gap(&print(j)) < SEEN);
        joints.extend(next.map(|&j| (parts[i], parts[j])));
    }
    let mut tally = Tally::default();
    let mut moves = Moves::default();
    let mut shown = false;
    for k in 0..points.len() {
        walk.along(&points[k..=k], |app| {
            moves.watch(app);
            let at = footing(app);
            let eye = camera_view(app).translation;
            let feet = at.position;
            let pieces = drawn(app);
            // Only what may stand between the camera and the surroundings of the figure.
            let reach = eye - feet;
            let solids: Vec<OrientedBox> = pieces
                .iter()
                .filter(|piece| piece.height > SEEN)
                .filter_map(|piece| {
                    let whole = boxes[&piece.entity];
                    let offset = whole.center - feet;
                    let along = (offset.dot(reach) / reach.length_squared()).clamp(0.0, 1.0);
                    if offset.distance(reach * along) > whole.half.length() + 7.0 {
                        return None;
                    }
                    if piece.whole - piece.height < SEEN || !whole.is_axis_aligned() {
                        return Some(whole);
                    }
                    let Bounds { min, max } = whole.bounds();
                    let max = max.with_y(piece.foot + piece.height);
                    Some(OrientedBox::from_bounds(Bounds { min, max }))
                })
                .collect();
            let hidden = |p: &Vec3| is_hidden(*p, eye, &solids);
            let body = body(feet, eye);
            let share = body.iter().filter(|p| hidden(p)).count() as f32 / body.len() as f32;
            tally.silhouettes += usize::from(share > 0.0 && !shown);
            shown = share > 0.0;
            tally.body.push(share);
            tally.lost += usize::from(app.world().resource::<Sight>().lost);
            let way = ahead(&points[k..], place, at);
            if !way.is_empty() {
                tally.route += way.iter().filter(|p| hidden(p)).count() as f32 / way.len() as f32;
            }
            for portal in place.district.map.portals() {
                let door = portal.middle();
                let near = door.xz().distance(feet.xz()) < 5.0 && (door.y - feet.y).abs() < 1.0;
                if near && portal.width() < 4.0 {
                    // Its threshold, from one jamb to the other.
                    for share in [0.2, 0.5, 0.8] {
                        let at = portal.ends[0].lerp(portal.ends[1], share) + Vec3::Y * 0.1;
                        tally.doors[usize::from(!hidden(&at))] += 1;
                    }
                }
            }
            let mut tops: BTreeMap<PartId, f32> = BTreeMap::new();
            for piece in &pieces {
                let top = tops.entry(piece.part).or_insert(f32::MIN);
                if piece.height > SEEN {
                    *top = top.max(piece.foot + piece.height);
                }
            }
            let storeys = app.world().resource::<Reveal>().storeys().clone();
            tally.used.extend(storeys.keys());
            let steps = joints.iter().filter(|(a, b)| {
                let current = place.masses.building(*a).and_then(|b| storeys.get(&b));
                let floor = place.masses.partition(*a).map(|w| w.floor);
                let here = current.zip(floor).is_some_and(|(s, f)| (s.floor - f).abs() < 0.3);
                here && (tops[a] - tops[b]).abs() > 0.3
            });
            tally.steps += steps.count();
            tally.frames += 1;
        });
    }
    walk.wait(0.5, |app| moves.watch(app));
    tally.seconds = tally.frames as f32 / RATE;
    for (part, sections) in &moves.count {
        let count = *sections.values().max().unwrap();
        if place.masses.building(*part).is_none_or(|b| !tally.used.contains(&b)) {
            continue;
        }
        let ordinary = place.masses.partition(*part);
        let ordinary =
            ordinary.is_some_and(|w| matches!(w.divider, Divider::Rooms | Divider::Void));
        tally.moves[0] += if ordinary { count } else { 0 };
        tally.moves[1] += count;
    }
    tally
}

#[test]
#[ignore = "a measurement, run on demand"]
fn study_of_the_interior_walls() {
    let place = Place::of(Layout::Scale);
    let policies = [DYNAMIC, FIXED, LOW];
    let runs: Vec<(usize, InteriorWalls)> =
        (0..WALKS.len()).flat_map(|k| policies.map(|walls| (k, walls))).collect();
    let mut found = gather(&runs, |(k, walls)| {
        vec![(*k, walls.policy as usize, measure(&place, *walls, WALKS[*k].1))]
    });
    found.sort_by_key(|(k, policy, _)| (*k, *policy));
    let mut out = String::from(
        "| Walk | Policy | Body hidden, mean | p95 | Over half hidden, s | Silhouette, share of time | \
         Times it comes on | Way ahead hidden | Doors hidden | Moves of room walls | \
         Moves in the building | Uneven joints |\n|---|---|---|---|---|---|---|---|---|---|---|---|\n",
    );
    for (k, policy, tally) in &found {
        let n = tally.frames as f32;
        let mut body = tally.body.clone();
        body.sort_by(f32::total_cmp);
        let p95 = body[((body.len() - 1) as f32 * 0.95).round() as usize];
        let over = body.iter().filter(|s| **s > 0.5).count() as f32 / n * tally.seconds;
        let on = body.iter().filter(|s| **s > 0.0).count() as f32 / n;
        let doors = tally.doors[0] as f32 / (tally.doors[0] + tally.doors[1]).max(1) as f32;
        let _ = writeln!(
            out,
            "| {} | {} | {:.0} % | {:.0} % | {over:.1} of {:.1} | {:.0} % | {} | {:.0} % | {:.0} % | {} | {} | {:.1} |",
            WALKS[*k].0,
            Policy::ALL[*policy].name(),
            body.iter().sum::<f32>() / n * 100.0,
            p95 * 100.0,
            tally.seconds,
            on * 100.0,
            tally.silhouettes,
            tally.route / n * 100.0,
            doors * 100.0,
            tally.moves[0],
            tally.moves[1],
            tally.steps as f32 / n,
        );
        assert_eq!(tally.lost, 0, "{}: the figure is out of sight", WALKS[*k].0);
    }
    println!("{out}");
    println!(
        "| Residence, everywhere | Places | Figure in full view | Over half hidden | Hidden |"
    );
    println!("|---|---|---|---|---|");
    let lower = [1.2, 1.5].map(|low| InteriorWalls { low, ..LOW });
    for walls in policies.into_iter().chain(lower) {
        let found = survey(walls);
        let share = |test: &dyn Fn(f32) -> bool| {
            found.iter().filter(|s| test(**s)).count() as f32 / found.len() as f32 * 100.0
        };
        println!(
            "| {walls} | {} | {:.1} % | {:.1} % | {:.1} % |",
            found.len(),
            share(&|s| s == 0.0),
            share(&|s| s > 0.5),
            share(&|s| s > 0.95),
        );
    }
}

/// Upstairs, the corridor wall in front of the wash house meets both stairs. It used to rise and
/// drop with the figure over its whole length.
#[test]
fn a_corridor_wall_stays_still_between_two_stairs() {
    let between = PartId::from_name("residence/3/wall/north/stretch/1");
    for rate in RATES {
        let mut walk = Walk::starting(rate, "residence/wash-house", [-1.0, -17.6]);
        let top = |app: &mut App| {
            let own = drawn(app).into_iter().filter(|p| p.part == between);
            own.map(|p| p.foot + p.height).fold(f32::MIN, f32::max)
        };
        let floor = footing(&mut walk.app).position.y;
        let mut heights = Vec::new();
        for points in [
            // Along the wall, across the room, then onto the landing of each stair.
            &[[-7.0, -17.4], [-7.0, -20.0], [-1.0, -21.0], [-1.0, -17.4]][..],
            &[[2.4, -17.6], [-1.0, -17.6]],
            &[[-10.4, -17.6], [-7.0, -17.6]],
        ] {
            walk.along(points, |app| heights.push(top(app) - floor));
        }
        let moved = heights.iter().find(|h| (*h - 1.8).abs() > SEEN);
        assert_eq!(moved, None, "{rate} Hz");
        assert!(heights.len() as f32 > 5.0 * rate);
    }
}
