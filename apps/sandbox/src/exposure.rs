//! How much of the figure is really on screen, and how much of the city stands around it.
//!
//! The outline that shows through walls counts for nothing here. Points on the body are looked at
//! from the camera of the frame, through everything that the shader is given in that same frame.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::time::Duration;

use bevy::math::Vec3Swizzles;
use bevy::prelude::*;
use bevy::time::TimeUpdateStrategy;
use district_demo::Layout;
use strate_core::geometry::Bounds;
use strate_core::structure::Role;
use strate_core::surface::Footing;

use crate::LogicalWorld;
use crate::azimuth::{Azimuth, ORIGINAL};
use crate::camera::Framing;
use crate::clearance::Clearance;
use crate::climb::drawn;
use crate::coherence::{Look, Place, gather};
use crate::explorer::{Autopilot, Intent};
use crate::headless::{app_in, camera_view, face, footing};
use crate::occlusion::Masking;
use crate::projection::Section;
use crate::reveal::{Reveal, Shown, Slot};
use crate::route::Route;
use crate::turntable::{Blinks, PLACES, Table, hardly_blink, picture, sound, verdicts};
use crate::veil::Veil;
use crate::verdict::{Masses, VerdictSettings, Verdicts};
use crate::zoom::{Curve, STEP, Zoom, ZoomSettings};

const DISTANCES: [f32; 5] = [6.0, 10.0, 18.0, 30.7, 40.0];
/// Walls within this distance of the feet enclose the figure, in meters.
const AROUND: f32 = 8.0;

/// What a player sees of the figure and of the walls around it.
#[derive(Clone, Copy, Debug, Default)]
struct Exposure {
    /// Shares of the figure behind walls and buildings, behind stairs and other floors, and behind
    /// railings only.
    walls: f32,
    floors: f32,
    rails: f32,
    /// Share of the height of the walls nearby that is drawn.
    standing: f32,
    /// How far the camera rose above what it would go through, in degrees.
    lift: f32,
}

/// What a section is, for whoever looks for the figure behind it.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Screen {
    Wall,
    Floor,
    Rail,
}

fn exposure(app: &mut App) -> (Exposure, BTreeMap<String, usize>) {
    let eye = camera_view(app).translation;
    let feet = footing(app).position;
    let side = (eye - feet).xz().perp().normalize_or_zero() * 0.22;
    let across = [-1.0, 0.0, 1.0].map(|k| Vec3::new(side.x, 0.0, side.y) * k);
    let heights = (0..9).map(|k| 0.1 + 0.2 * k as f32);
    let points: Vec<Vec3> = heights.flat_map(|y| across.map(|x| feet + x + Vec3::Y * y)).collect();
    let pieces: HashMap<Entity, (f32, f32)> =
        drawn(app).into_iter().map(|p| (p.entity, (p.height, p.whole))).collect();
    let rows: HashMap<u16, Shown> =
        app.world().resource::<Reveal>().shown().map(|row| (row.slot, row)).collect();
    let mut sections = app.world_mut().query::<(Entity, &Section, &Slot, &Veil)>();
    let world = app.world();
    let masses = world.resource::<Masses>();
    let (mut drawn, mut whole) = (0.0, 0.0);
    let mut hidden = vec![[false; 3]; points.len()];
    let mut names = BTreeMap::new();
    for (entity, section, slot, veil) in sections.iter(world) {
        let (height, full) = pieces[&entity];
        let Some(part) = masses.structure.part(section.mass) else { continue };
        let bounds = section.bounds.bounds();
        let near = feet.xz().clamp(bounds.min.xz(), bounds.max.xz()).distance(feet.xz()) < AROUND;
        let beside = bounds.min.y < feet.y + 2.5 && bounds.max.y > feet.y + 0.5;
        if part.role == Role::Wall && near && beside {
            (drawn, whole) = (drawn + height.max(0.0), whole + full);
        }
        if height < 0.02 || veil.strength() > 0.5 {
            continue;
        }
        // The shader follows the slope of a stair along each section.
        let top = |p: Vec3| {
            let row = rows.get(&slot.0);
            row.map_or(f32::MAX, |row| row.top(p.xz(), [bounds.min.y, bounds.max.y]))
        };
        let screen = if masses.is_edging(section.mass) {
            Screen::Rail
        } else if part.surface.is_some() {
            Screen::Floor
        } else {
            Screen::Wall
        };
        for (hidden, at) in hidden.iter_mut().zip(&points) {
            // The shader draws the figure in front of what it touches.
            let from = *at + (eye - *at).normalize_or_zero() * 0.3;
            let through = section.bounds.crossing(from, eye, 0.0);
            let ends = through.into_iter().flatten().map(|share| from.lerp(eye, share));
            if ends.into_iter().any(|p| p.y < top(p) + 1e-3) {
                hidden[screen as usize] = true;
                if screen == Screen::Wall {
                    *names.entry(format!("{} {:?}", part.name, part.role)).or_default() += 1;
                }
            }
        }
    }
    let share = |test: &dyn Fn(&[bool; 3]) -> bool| {
        hidden.iter().filter(|h| test(h)).count() as f32 / hidden.len() as f32
    };
    let seen = Exposure {
        walls: share(&|h| h[0]),
        floors: share(&|h| h[1] && !h[0]),
        rails: share(&|h| h[2] && !h[1] && !h[0]),
        standing: if whole > 0.0 { drawn / whole } else { 1.0 },
        lift: world.resource::<Clearance>().lift(),
    };
    (seen, names)
}

/// Goes to a side and a distance, and waits until everything rests.
pub fn view(app: &mut App, side: f32, distance: f32) {
    let lens = app.world().resource::<Framing>().lens();
    let curve = Curve::around(lens, app.world().resource::<ZoomSettings>());
    // Both layouts keep their own framing. Further out than the one of P1 is a zoom out.
    *app.world_mut().resource_mut::<Zoom>() = Zoom::default().at(curve.offset_of(distance));
    *app.world_mut().resource_mut::<Azimuth>() = Azimuth::default().at(side);
    (0..4).for_each(|_| app.update());
}

/// One view of one place: layout, whether it is a room, index of the distance.
type Seen = (Layout, bool, usize, Exposure, String);

/// Every place where one can stand, on a grid, from eight sides and every distance.
fn survey(up_close: bool, spacing: f32) -> Vec<Seen> {
    let shares: Vec<_> =
        Layout::ALL.iter().flat_map(|layout| (0..8).map(move |k| (*layout, k))).collect();
    gather(&shares, |&(layout, k)| {
        let place = Place::of(layout);
        let stands = |s: &Footing| {
            let p = s.position;
            !place.district.structure.solids().blocks_body(p.xz(), 0.35, p.y + 0.45, p.y + 1.8)
        };
        let spots: Vec<_> = place.spots(spacing).into_iter().filter(stands).collect();
        let mut app = app_in(layout, Masking::Hybrid);
        app.world_mut().resource_mut::<VerdictSettings>().up_close = up_close;
        // Long frames, so that a view settles in a few of them.
        let second = TimeUpdateStrategy::ManualDuration(Duration::from_secs(1));
        app.insert_resource(second).insert_resource(Autopilot);
        let mut out = Vec::new();
        for (n, spot) in spots.iter().enumerate().skip(k).step_by(16) {
            let map = &app.world().resource::<LogicalWorld>().0.map;
            let floor = map.surface(spot.surface).unwrap().name.clone();
            face(&mut app, &floor, spot.position.xz().to_array(), Vec2::NEG_Y);
            let inside = place.district.spaces.of_floor(spot.surface).is_some();
            for (i, distance) in DISTANCES.into_iter().enumerate() {
                for side in (0..8).map(|s| s as f32 * 45.0 + (n % 3) as f32 * 15.0) {
                    view(&mut app, side, distance);
                    let (seen, names) = exposure(&mut app);
                    let at = spot.position;
                    let what = format!("{floor} {:.1},{:.1} from {side}: {names:?}", at.x, at.z);
                    out.push((layout, inside, i, seen, what));
                }
            }
        }
        out
    })
}

fn mean(seen: &[&Seen], of: impl Fn(&Exposure) -> f32) -> f32 {
    seen.iter().map(|s| of(&s.3)).sum::<f32>() / seen.len() as f32
}

/// Whoever comes closer sees the figure itself, and not its outline through a wall that was cut for
/// a view from above. More of the walls around it stand than from the framing.
#[test]
fn a_close_camera_shows_the_figure_and_the_rooms_around_it() {
    let seen = survey(true, 6.0);
    for layout in Layout::ALL {
        let at = |i: usize, inside: Option<bool>| -> Vec<&Seen> {
            let own = |s: &&Seen| s.0 == layout && s.2 == i && inside.is_none_or(|k| k == s.1);
            seen.iter().filter(own).collect()
        };
        for i in [0, 1] {
            let views = at(i, None);
            let covered: Vec<&str> =
                views.iter().filter(|s| s.3.walls > 0.2).map(|s| s.4.as_str()).collect();
            // What carries a bridge stays in place, and hides the figure from a few sides.
            let limit = views.len() / 33;
            assert!(covered.len() <= limit, "{layout:?}, {i}: {} {covered:#?}", covered.len());
            assert!(mean(&views, |e| e.walls) < 0.02);
            assert!(mean(&views, |e| e.floors) < 0.03, "a stair hides no more than it did");
        }
        let [close, framed] = [0, 4].map(|i| mean(&at(i, Some(true)), |e| e.standing));
        assert!(close > framed, "{layout:?}: {close} of the walls stand, {framed} before");
    }
}

/// Steps of the zoom from the framing to the nearest view.
fn steps(place: &Place) -> Vec<f32> {
    let count = (place.curve.range()[0] / STEP).floor().abs() as i32;
    (0..=count).map(|k| -STEP * k as f32).collect()
}

/// Whole, cut where the framing cuts it, or gone. Nothing else happens to a wall between two rooms
/// on the way in, and not to all of them at once.
#[test]
fn walls_have_three_states_and_change_one_after_the_other() {
    for layout in Layout::ALL {
        let spots: Vec<_> = Place::of(layout).spots(5.0);
        let changes = gather(&spots, |spot| {
            let mut place = Place::of(layout);
            place.side.azimuth = 45.0 * (spot.position.x + spot.position.z).round().rem_euclid(8.0);
            let seat = place.look(*spot, &Look::default());
            let parts = place.masses.assembly.parts().to_vec();
            let walls: Vec<usize> =
                (0..parts.len()).filter(|i| place.masses.partition(parts[*i]).is_some()).collect();
            let mut known: Vec<Vec<Option<i32>>> = Vec::new();
            for step in steps(&place) {
                place.side.zoom = step;
                known.push(place.judge(*spot, &seat, |scene, look| {
                    let ceilings: Vec<f32> = look.storeys.values().map(|s| s.ceiling).collect();
                    let top = |i: &usize| {
                        let bounds = place.bounds(*i);
                        let at = bounds.min.midpoint(bounds.max).xz();
                        let top = place.top(scene, &look, *i, at)?;
                        // A storey that is not drawn takes along what its walls reach into it.
                        let ends = top == bounds.max.y || ceilings.contains(&top);
                        Some(if ends { i32::MAX } else { (top * 100.0).round() as i32 })
                    };
                    walls.iter().map(top).collect()
                }));
            }
            for (k, wall) in walls.iter().enumerate() {
                let mut cuts: Vec<i32> = known.iter().filter_map(|tops| tops[k]).collect();
                cuts.retain(|top| *top != i32::MAX);
                cuts.sort_unstable();
                cuts.dedup();
                let name = &place.masses.structure.part(parts[*wall]).unwrap().name;
                assert!(cuts.len() <= 1, "{name} ends at {cuts:?} from {spot:?}");
            }
            // The storey overhead is one ceiling, which comes back as such.
            let here = |k: &usize| {
                let part = parts[walls[*k]];
                let storey = place.masses.building(part).and_then(|b| seat.storeys.get(&b));
                let floor = place.masses.partition(part).map(|wall| wall.floor);
                storey.zip(floor).is_some_and(|(storey, floor)| (floor - storey.floor).abs() < 0.3)
            };
            let panel = |k: usize| place.masses.panel(parts[walls[k]]);
            let changed = known.windows(2).map(|two| {
                let parts = (0..walls.len()).filter(here).filter(|k| two[0][*k] != two[1][*k]);
                parts.map(panel).collect::<BTreeSet<_>>().len()
            });
            let changed: Vec<usize> = changed.collect();
            vec![(changed.iter().sum::<usize>(), changed.into_iter().max().unwrap_or(0))]
        });
        // Rooms with enough walls to tell.
        let busy: Vec<_> = changes.into_iter().filter(|(all, _)| *all >= 6).collect();
        let share = |(all, most): &(usize, usize)| *most as f32 / *all as f32;
        let mean = busy.iter().map(share).sum::<f32>() / busy.len().max(1) as f32;
        println!("{layout:?}: {} places, {mean:.2} of the changes in one step", busy.len());
        assert!(mean < 0.4, "{layout:?}: {mean} of the changes in one step");
    }
}

/// A close camera leaves alone what one walks on and holds on to, and takes a wall away from one end
/// to the other.
#[test]
fn a_close_camera_moves_no_stair_and_leaves_no_hole_in_a_wall() {
    for layout in Layout::ALL {
        let spots: Vec<_> = Place::of(layout).spots(5.0);
        gather(&spots, |spot| {
            let mut place = Place::of(layout);
            place.side.azimuth = 45.0 * (spot.position.x + spot.position.z).round().rem_euclid(8.0);
            let seat = place.look(*spot, &Look::default());
            for distance in DISTANCES {
                place.side.zoom = (place.curve.offset_of(distance) / STEP).round() * STEP;
                place.up_close = false;
                let before = place.look(*spot, &seat);
                place.up_close = true;
                let after = place.look(*spot, &seat);
                if place.side.zoom >= 0.0 {
                    assert!(before.verdicts == after.verdicts, "{spot:?} from {distance} m");
                }
                let mut walls: BTreeMap<usize, Vec<(bool, bool, &str, Vec2)>> = BTreeMap::new();
                for part in place.masses.assembly.parts() {
                    let own = place.masses.structure.part(*part).unwrap();
                    let kept = !before.verdicts.contains_key(part);
                    if kept && (own.surface.is_some() || place.masses.is_edging(*part)) {
                        let now = after.verdicts.get(part);
                        assert!(now.is_none(), "{} from {spot:?}, {distance} m", own.name);
                    }
                    if own.role == Role::Wall {
                        let gone =
                            |look: &Look| look.verdicts.get(part).is_some_and(|v| v.is_gone());
                        let wall = walls.entry(place.masses.panel(*part).unwrap()).or_default();
                        let Bounds { min, max } = own.shape.bounds();
                        wall.push((
                            gone(&before),
                            gone(&after),
                            &own.name,
                            Vec2::new(min.y, max.y),
                        ));
                    }
                }
                for wall in walls.values() {
                    for own in wall.iter().filter(|part| !part.0 && part.1) {
                        // Another storey of the same facade is not in the way.
                        let level = |at: Vec2| at.y.min(own.3.y) - at.x.max(own.3.x) > 0.5;
                        let left = wall.iter().find(|part| !part.1 && level(part.3));
                        assert!(left.is_none(), "{spot:?}, {distance} m: {left:?} beside {own:?}");
                    }
                }
            }
            Vec::<()>::new()
        });
    }
}

/// All the way around from the nearest view, both ways: the same picture at the end, one view for
/// each side, and hardly anything that comes back right after it left.
#[test]
fn a_full_turn_up_close_ends_where_it_began() {
    let counts = gather(&PLACES, |place| {
        let mut table = Table::at(*place, 60.0);
        view(&mut table.app, ORIGINAL, DISTANCES[0]);
        table.rest(2.5, |_| ());
        let start = (camera_view(&mut table.app), picture(&mut table.app));
        let mut sides: BTreeMap<u32, Verdicts> = BTreeMap::new();
        let mut blinks = Blinks::default();
        for by in [360.0, -360.0] {
            table.turn(by, 90.0, |app| {
                sound(app, place.1);
                blinks.read(app);
                let side = app.world().resource::<Azimuth>().judged();
                let now = verdicts(app);
                let known = sides.entry(side.to_bits()).or_insert_with(|| now.clone());
                assert!(*known == now, "{} at {:?}: another view from {side}", place.1, place.2);
            });
        }
        table.rest(2.5, |app| blinks.read(app));
        let end = (camera_view(&mut table.app), picture(&mut table.app));
        assert!(end == start, "{} at {:?}", place.1, place.2);
        println!("{} {:?}: {} of {}", place.1, place.2, blinks.blinks, blinks.moves);
        vec![blinks]
    });
    hardly_blink(&counts, 10_000, 0.01);
}

/// Streets, doorways, rooms, corridors and stairs, on foot and from the nearest view.
#[test]
fn walking_up_close_keeps_the_figure_in_sight_and_the_walls_calm() {
    type Walk = (Layout, &'static str, [f32; 2], &'static [[f32; 2]], f32);
    let walks: [Walk; 7] = [
        (Layout::Scale, "low/east", [20.8, 2.5], &[[9.0, 3.0], [-18.0, 3.0], [-27.1, 1.7]], 45.0),
        (
            Layout::Scale,
            "low/street",
            [4.5, 3.0],
            &[[4.2, -8.0], [3.6, -14.6], [-0.6, -15.4]],
            45.0,
        ),
        (Layout::Scale, "residence/corridor", [7.4, -15.7], &[[-1.0, -15.7], [7.4, -14.1]], 135.0),
        (
            Layout::Scale,
            "residence/gallery",
            [1.0, -14.9],
            &[[-2.6, -14.9], [-2.6, -10.5], [-5.2, -9.0], [-2.6, -4.0]],
            225.0,
        ),
        (
            Layout::Scale,
            "residence/first/0",
            [1.4, -17.0],
            &[[1.4, -23.2], [5.5, -23.2], [5.5, -16.9], [1.4, -16.9], [1.4, -23.2]],
            45.0,
        ),
        (
            Layout::Scale,
            "works/aisle",
            [-38.0, 4.6],
            &[[-40.2, 1.2], [-40.2, -7.8], [-37.7, -7.8], [-37.7, 1.3], [-40.2, 1.3]],
            45.0,
        ),
        (Layout::Reference, "gallery", [30.0, 0.0], &[[24.0, 0.0], [33.0, 0.0]], 45.0),
    ];
    let counts = gather(&walks, |(layout, floor, at, along, side)| {
        let mut table = Table::at((*layout, *floor, *at), 60.0);
        view(&mut table.app, *side, DISTANCES[0]);
        table.rest(2.0, |_| ());
        let mut route = Route::along(along);
        let mut blinks = Blinks::default();
        let (mut frames, mut covered, mut run, mut longest) = (0, 0, 0, 0);
        while !route.is_done() {
            let direction = route.direction(footing(&mut table.app).position);
            *table.app.world_mut().resource_mut::<Intent>() = Intent { direction, slow: false };
            table.app.update();
            blinks.read(&mut table.app);
            frames += 1;
            assert!(frames < 60 * 40, "{floor}: stuck at {:?}", footing(&mut table.app));
            run = if exposure(&mut table.app).0.walls > 0.3 { run + 1 } else { 0 };
            covered += usize::from(run > 0);
            longest = longest.max(run);
        }
        println!("{floor}: {covered} of {frames}, at most {longest}, {} moves", blinks.moves);
        // A wall that comes into the way needs a moment to leave, and a ceiling may cross the way
        // to a camera that looks over a stair.
        assert!(covered * 10 < frames, "{floor}: covered in {covered} of {frames} frames");
        assert!(longest <= 20, "{floor}: covered for {longest} frames");
        vec![blinks]
    });
    // A facade may come back a few steps before the way in is reached.
    hardly_blink(&counts, 1_000, 0.02);
}

/// Run it alone, twice: `cargo test --release -p strate-sandbox what_each_distance_shows --
/// --ignored --nocapture`, with and without `CUTAWAY=1` for the rules of the framing.
#[test]
#[ignore = "prints a table"]
fn what_each_distance_shows() {
    let seen = survey(std::env::var("CUTAWAY").is_err(), 4.0);
    println!(
        "| Layout | Place | Distance | Views | Hidden by walls | Over a fifth | All of it | \
         By floors | By rails | Walls standing | Camera raised |"
    );
    println!("|---|---|---|---|---|---|---|---|---|---|---|");
    for (layout, inside) in Layout::ALL.iter().flat_map(|l| [(*l, false), (*l, true)]) {
        for (i, distance) in DISTANCES.iter().enumerate() {
            let own: Vec<&Seen> =
                seen.iter().filter(|s| (s.0, s.1, s.2) == (layout, inside, i)).collect();
            let percent = |of: &dyn Fn(&Exposure) -> f32| 100.0 * mean(&own, of);
            println!(
                "| {} | {} | {distance} m | {} | {:.1} % | {:.1} % | {:.1} % | {:.1} % | {:.1} % | {:.0} % | {:.0} % |",
                layout.name(),
                if inside { "rooms, stairs" } else { "streets" },
                own.len(),
                percent(&|e| e.walls),
                percent(&|e| f32::from(e.walls > 0.2)),
                percent(&|e| f32::from(e.walls > 0.95)),
                percent(&|e| e.floors),
                percent(&|e| e.rails),
                percent(&|e| e.standing),
                percent(&|e| f32::from(e.lift > 0.1)),
            );
        }
    }
}
