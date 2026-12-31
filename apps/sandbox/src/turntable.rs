//! Turns the camera around a figure that stands still, and around one that walks.
//!
//! Nothing here knows a building or a side. Each check visits places of both layouts, turns the
//! view as a player would, and reads the parts that the shader is given on every frame.

use std::collections::{BTreeMap, HashMap};
use std::time::Duration;

use bevy::math::Vec3Swizzles;
use bevy::prelude::*;
use bevy::time::TimeUpdateStrategy;
use district_demo::{District, Layout};
use strate_core::id::{PartId, PassageId};
use strate_core::surface::{Access, Footing};

use crate::LogicalWorld;
use crate::azimuth::{Azimuth, ORIGINAL, SECTOR, shortest, wrapped};
use crate::camera::player_view;
use crate::climb::drawn;
use crate::coherence::{Look, Place, gather};
use crate::explorer::Autopilot;
use crate::exposure::view;
use crate::headless::{app_in, camera_view, face, flaw_of_active_floor, footing, shown_look};
use crate::measure::Costs;
use crate::occlusion::{Masking, Sight};
use crate::reveal::{Reveal, Side};
use crate::verdict::Verdicts;
use crate::zoom::Zoom;

/// Streets, rooms, stairs, halls, bridges and narrow passages.
pub const PLACES: [(Layout, &str, [f32; 2]); 18] = [
    (Layout::Scale, "low/street", [-11.0, 3.0]),
    (Layout::Scale, "low/passage", [-16.5, -5.0]),
    (Layout::Scale, "residence/corridor", [3.4, -15.4]),
    (Layout::Scale, "residence/flat/living", [-5.0, -15.0]),
    (Layout::Scale, "residence/first/0/up", [2.1, -20.0]),
    (Layout::Scale, "residence/first/0/half", [3.4, -22.5]),
    (Layout::Scale, "residence/first/1/on", [4.7, -20.0]),
    (Layout::Scale, "works/floor", [-27.0, 1.0]),
    (Layout::Scale, "works/stairs/0/on", [-37.7, -2.66]),
    (Layout::Scale, "works/stairs/1/on", [-37.7, -3.29]),
    (Layout::Scale, "works/catwalk", [-32.0, 3.0]),
    (Layout::Scale, "high/passage", [-18.0, -8.0]),
    (Layout::Scale, "low/narrow", [12.4, -4.0]),
    (Layout::Reference, "lane/bend", [3.0, -10.5]),
    (Layout::Reference, "great-bridge", [3.0, -3.0]),
    (Layout::Reference, "gallery", [30.0, 0.0]),
    (Layout::Reference, "street/upper-flight", [22.0, -6.0]),
    (Layout::Reference, "upper-nave", [-27.0, -18.0]),
];

pub struct Table {
    pub app: App,
    pub seconds: f32,
}

impl Table {
    pub fn at((layout, surface, at): (Layout, &str, [f32; 2]), rate: f32) -> Self {
        let mut app = app_in(layout, Masking::Hybrid);
        let seconds = 1.0 / rate;
        app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f32(seconds)));
        app.insert_resource(Autopilot);
        face(&mut app, surface, at, Vec2::NEG_Y);
        let mut table = Self { app, seconds };
        table.rest(1.0, |_| ());
        table
    }

    pub fn rest(&mut self, seconds: f32, mut check: impl FnMut(&mut App)) {
        for _ in 0..(seconds / self.seconds).ceil() as usize {
            self.app.update();
            check(&mut self.app);
        }
    }

    /// Turns by an angle at a speed, in degrees and degrees per second.
    pub fn turn(&mut self, by: f32, speed: f32, mut check: impl FnMut(&mut App)) {
        let from = self.side().degrees();
        let frames = (by.abs() / speed / self.seconds).ceil() as usize;
        for i in 1..=frames {
            let next = self.side().at(from + by * i as f32 / frames as f32);
            *self.app.world_mut().resource_mut::<Azimuth>() = next;
            self.app.update();
            check(&mut self.app);
        }
    }

    pub fn side(&self) -> Azimuth {
        *self.app.world().resource::<Azimuth>()
    }
}

/// Everything the shader draws, piece by piece, in millimeters.
pub fn picture(app: &mut App) -> BTreeMap<Entity, i32> {
    drawn(app).into_iter().map(|p| (p.entity, (p.height * 1000.0).round() as i32)).collect()
}

/// Counts what comes back right after it left, over a number of frames.
#[derive(Default)]
pub struct Blinks {
    /// Height, direction of the last move, and frame when it began.
    last: HashMap<Entity, (f32, f32, u32)>,
    frame: u32,
    pub moves: usize,
    pub blinks: usize,
}

impl Blinks {
    /// Reads one frame out of sixty in a second.
    pub fn read(&mut self, app: &mut App) {
        self.frame += 1;
        for piece in drawn(app) {
            let known = self.last.entry(piece.entity).or_insert((piece.height, 0.0, 0));
            let step = piece.height - known.0;
            known.0 = piece.height;
            if step.abs() < 1e-4 || step.signum() == known.1 {
                continue;
            }
            self.moves += 1;
            // Within 0.35 s: less than it takes to leave and come back.
            self.blinks += usize::from(known.1 != 0.0 && self.frame - known.2 < 21);
            (known.1, known.2) = (step.signum(), self.frame);
        }
    }
}

/// Asserts that no more than a share of the moves are blinks, among at least so many.
pub fn hardly_blink(counts: &[Blinks], least: usize, share: f32) {
    let moves: usize = counts.iter().map(|c| c.moves).sum();
    let blinks: usize = counts.iter().map(|c| c.blinks).sum();
    assert!(moves > least && (blinks as f32) < share * moves as f32, "{blinks} of {moves}");
}

/// What holds in every frame, whatever the view does.
pub fn sound(app: &mut App, place: &str) {
    let azimuth = *app.world().resource::<Azimuth>();
    let zoom = *app.world().resource::<Zoom>();
    let at = format!("{place} from {:.1}, {:.2}", azimuth.degrees(), zoom.offset());
    let expected = player_view(footing(app).position, shown_look(app), azimuth.degrees());
    assert_eq!(camera_view(app), expected, "{at}: camera");
    let reveal = app.world().resource::<Reveal>();
    let side = Side { azimuth: azimuth.judged(), zoom: zoom.judged() };
    assert_eq!((reveal.side(), reveal.overflow), (side, 0), "{at}");
    assert_eq!(flaw_of_active_floor(app), None, "{at}: the floor under the feet");
}

pub fn verdicts(app: &App) -> Verdicts {
    app.world().resource::<Reveal>().verdicts().clone()
}

/// A full turn, both ways and at two frame rates, ends with the camera, the decisions and the
/// picture it began with. On the way, each side shows the same thing whichever way one came.
#[test]
fn a_full_turn_ends_where_it_began_and_each_side_has_one_view() {
    gather(&PLACES, |place| {
        let mut sides: BTreeMap<u32, Verdicts> = BTreeMap::new();
        for rate in [60.0, 144.0] {
            let mut table = Table::at(*place, rate);
            let name = format!("{} at {:?}, {rate} Hz", place.1, place.2);
            let start = (camera_view(&mut table.app), verdicts(&table.app));
            let shown = picture(&mut table.app);
            // Each way a little faster than a hand usually goes, with an uneven step.
            for (by, speed) in [(360.0, 170.0), (-360.0, 130.0)] {
                table.turn(by, speed, |app| {
                    sound(app, &name);
                    let side = app.world().resource::<Azimuth>().judged();
                    let now = verdicts(app);
                    let known = sides.entry(side.to_bits()).or_insert_with(|| now.clone());
                    assert!(*known == now, "{name}: another view from {side}");
                });
                assert_eq!(table.side().degrees(), ORIGINAL);
                assert!((camera_view(&mut table.app), verdicts(&table.app)) == start, "{name}");
                // Time for whatever is still on its way.
                table.rest(1.2, |app| sound(app, &name));
                assert!(picture(&mut table.app) == shown, "{name}: turned by {by}");
            }
        }
        assert!(sides.len() > 200, "{} sides", sides.len());
        Vec::<()>::new()
    });
}

/// From the eight diagonals and sides, and from angles that no key leads to: the view settles,
/// then nothing moves any more, with frames of any length.
#[test]
fn a_view_that_stopped_turning_stands_still() {
    let sides = (0..8).map(|k| k as f32 * 45.0).chain([13.0, 111.1, 203.7, 299.25]);
    let sides: Vec<f32> = sides.collect();
    gather(&PLACES, |place| {
        let mut table = Table::at(*place, 60.0);
        for &side in &sides {
            let way = shortest(table.side().degrees(), side);
            // Past it and back, as a hand does.
            table.turn(way + 6.0, 240.0, |_| ());
            table.turn(-6.0, 60.0, |_| ());
            table.rest(1.2, |_| ());
            assert!(shortest(table.side().degrees(), side).abs() < 1e-3);
            let settled = (camera_view(&mut table.app), picture(&mut table.app));
            for update in 0..40_u32 {
                let millis = 5 + u64::from(update * 7 % 29);
                let step = TimeUpdateStrategy::ManualDuration(Duration::from_millis(millis));
                table.app.insert_resource(step);
                table.app.update();
                let now = (camera_view(&mut table.app), picture(&mut table.app));
                assert!(now == settled, "{} at {:?} from {side}", place.1, place.2);
            }
            let step = TimeUpdateStrategy::ManualDuration(Duration::from_secs_f32(table.seconds));
            table.app.insert_resource(step);
        }
        Vec::<()>::new()
    });
}

/// Both layouts, every walkway, every 15 degrees, and one odd angle for each place.
#[test]
fn nothing_hangs_in_the_air_from_any_side() {
    for layout in Layout::ALL {
        let spots: Vec<_> = Place::of(layout).spots(6.0).into_iter().enumerate().collect();
        let problems = gather(&spots, |(n, spot)| {
            let mut place = Place::of(layout);
            let seat = place.look(*spot, &Look::default());
            let odd = (*n as f32 * 37.0 / SECTOR).round() * SECTOR;
            let mut out = Vec::new();
            for side in (0..24).map(|k| k as f32 * 15.0).chain([wrapped(odd)]) {
                place.side.azimuth = side;
                let found = place.judge(*spot, &seat, |scene, look| place.incoherent(scene, &look));
                // A low kerb may stand on what is left of its wall. It hangs nowhere.
                let loose = found.into_iter().filter(|what| !what.contains(" ends at "));
                out.extend(loose.map(|what| format!("{what} from {side} at {spot:?}")));
            }
            out
        });
        let first = &problems[..problems.len().min(8)];
        assert!(problems.is_empty(), "{layout:?}: {}, first {first:#?}", problems.len());
    }
}

/// The wall between two flights is whole for as long as it stands behind the one in use, and cut as
/// soon as the camera passes to its other side. Turning back brings back the same wall, even on the
/// last steps before a landing, where its height depends on the way there.
#[test]
fn a_wall_between_two_flights_changes_with_its_side() {
    let flights = [
        ("works/stairs/0", "works/stairs/spine/0", 0.0),
        ("works/stairs/1", "works/stairs/spine/1", 8.5),
        ("residence/first/0", "residence/first/spine/0", 0.0),
        ("residence/first/1", "residence/first/spine/1", 3.4),
    ]
    .map(|(stair, spine, ground)| ["up", "on"].map(|flight| (stair, spine, ground, flight)));
    gather(&flights.concat(), |&(stair, spine, ground, flight)| {
        let mut place = Place::of(Layout::Scale);
        let i = place.masses.assembly.index(PartId::from_name(spine)).unwrap();
        let bounds = place.bounds(i);
        let middle = bounds.min.midpoint(bounds.max).xz();
        // It runs along the longer side of its outline.
        let size = (bounds.max - bounds.min).xz();
        let across = if size.x < size.y { Vec2::X } else { Vec2::Y };
        let floor = place.district.map.surface_named(&format!("{stair}/{flight}")).unwrap();
        let floor = floor.clone();
        let (low, high) = floor.elevation_range();
        let faces = (floor.boundary.center() - middle).dot(across).signum();
        for at in floor.boundary.grid(0.8) {
            let spot = Footing { surface: floor.id, position: floor.at(at) };
            let climbed = spot.position.y - low;
            place.side.azimuth = ORIGINAL;
            let seat = place.look(spot, &Look::default());
            let mut seen: BTreeMap<bool, Vec<Option<f32>>> = BTreeMap::new();
            // 45 degrees are a whole number of these steps.
            for n in 0..80 {
                place.side.azimuth = n as f32 * 4.5;
                let toward = place.eye(Vec3::ZERO).xz().normalize().dot(across) * faces;
                // Along the wall, both flights lie open.
                if toward.abs() < 0.02 {
                    continue;
                }
                let behind = toward > 0.0;
                let top =
                    place.judge(spot, &seat, |scene, look| place.top(scene, &look, i, middle));
                seen.entry(behind).or_default().push(top);
                if behind && climbed > 0.35 && spot.position.y < high - 0.35 {
                    assert_eq!(top, Some(bounds.max.y), "{spot:?} from {}", place.side.azimuth);
                }
                if !behind && climbed > 0.0 && climbed < high - low - 0.6 {
                    let cut = top.unwrap();
                    let lowered = cut < ground + 7.0 && cut < bounds.max.y - 0.5;
                    assert!(lowered, "{spot:?} from {}: {cut}", place.side.azimuth);
                }
            }
            // One height for each side, and no other on the way around.
            for (behind, tops) in seen {
                assert!(tops.iter().all(|top| *top == tops[0]), "{spot:?}, {behind}: {tops:?}");
            }
        }
        Vec::<()>::new()
    });
}

/// Interior walls keep one height all the way around, but for those between two flights and those
/// that close a hall toward the camera.
#[test]
fn the_walls_between_rooms_do_not_follow_the_view() {
    let spots: Vec<_> = {
        let place = Place::of(Layout::Scale);
        let inside = |spot: &Footing| {
            let name = &place.district.map.surface(spot.surface).unwrap().name;
            name.starts_with("residence/")
        };
        place.spots(3.0).into_iter().filter(inside).collect()
    };
    assert!(spots.len() > 20, "{}", spots.len());
    let wrong = gather(&spots, |spot| {
        let mut place = Place::of(Layout::Scale);
        let seat = place.look(*spot, &Look::default());
        let mut ends: BTreeMap<PartId, Vec<i32>> = BTreeMap::new();
        for n in 0..48 {
            place.side.azimuth = n as f32 * 7.5;
            place.judge(*spot, &seat, |scene, look| {
                for (i, part) in place.masses.assembly.parts().iter().enumerate() {
                    let building = place.masses.building(*part);
                    let Some(storey) = building.and_then(|b| look.storeys.get(&b)) else {
                        continue;
                    };
                    let own = place.masses.partition(*part);
                    if own.is_none_or(|wall| (wall.floor - storey.floor).abs() > 0.3) {
                        continue;
                    }
                    let bounds = place.bounds(i);
                    let top = place.top(scene, &look, i, bounds.min.midpoint(bounds.max).xz());
                    let top = top.map_or(i32::MIN, |top| (top * 100.0).round() as i32);
                    let known = ends.entry(*part).or_default();
                    if !known.contains(&top) {
                        known.push(top);
                    }
                }
            });
        }
        let name = |part: &PartId| place.masses.structure.part(*part).unwrap().name.clone();
        let moved =
            ends.iter().filter(|(part, tops)| tops.len() > 1 && !name(part).contains("spine"));
        moved.map(|(part, tops)| format!("{} {tops:?} at {spot:?}", name(part))).collect()
    });
    assert!(wrong.is_empty(), "{} {:#?}", wrong.len(), &wrong[..wrong.len().min(8)]);
}

/// The doorway of the upper street, open then closed.
#[test]
fn a_closed_doorway_turns_like_an_open_one() {
    for layout in Layout::ALL {
        let mut table = {
            let district = District::of(layout);
            let gate = PassageId::from_name(district.closable().0);
            let passage = district.map.passages().iter().find(|p| p.id == gate).unwrap();
            let door = district.map.portal(passage.portals[0]).unwrap();
            let floor = district.map.surface(door.a).unwrap();
            // A step away from the doorway, on the floor that stays open.
            let sill = door.ends[0].midpoint(door.ends[1]).xz();
            let at = sill + (floor.boundary.center() - sill).clamp_length_max(1.2);
            let name: &'static str = Box::leak(floor.name.clone().into_boxed_str());
            Table::at((layout, name, at.to_array()), 60.0)
        };
        for _ in 0..2 {
            let shown = picture(&mut table.app);
            let start = verdicts(&table.app);
            table.turn(-360.0, 160.0, |app| sound(app, "the doorway"));
            table.rest(1.2, |app| sound(app, "the doorway"));
            assert!(verdicts(&table.app) == start && picture(&mut table.app) == shown);
            let mut world = table.app.world_mut().resource_mut::<LogicalWorld>();
            let gate = PassageId::from_name(world.0.closable().0);
            world.0.map.set_access(gate, Access::Closed, &[], 0.0).unwrap();
            table.rest(1.2, |_| ());
        }
    }
}

/// While the view turns, a building that was in the way stays away for a moment. It would blink
/// each time a few degrees are enough to see past it.
#[test]
fn few_things_come_back_right_after_they_left() {
    let counts = gather(&PLACES, |place| {
        let mut table = Table::at(*place, 60.0);
        let mut blinks = Blinks::default();
        table.turn(360.0, 90.0, |app| blinks.read(app));
        vec![blinks]
    });
    hardly_blink(&counts, 10_000, 0.01);
}

/// The flights of a hall, or a wall right behind the camera, cover the figure in a few places. That
/// was so from the original side, and must not be more frequent from any other.
#[test]
fn no_side_hides_the_figure_more_than_the_original_one() {
    let shares: Vec<_> =
        Layout::ALL.iter().flat_map(|layout| (0..4).map(move |k| (*layout, k))).collect();
    let lost = gather(&shares, |&(layout, k)| {
        let spots = Place::of(layout).spots(6.0);
        // Long frames, so that a view settles in a few of them.
        let mut app = app_in(layout, Masking::Hybrid);
        let second = TimeUpdateStrategy::ManualDuration(Duration::from_secs(1));
        app.insert_resource(second).insert_resource(Autopilot);
        let mut out = Vec::new();
        for spot in spots.iter().skip(k).step_by(4) {
            let map = &app.world().resource::<LogicalWorld>().0.map;
            let floor = map.surface(spot.surface).unwrap().name.clone();
            face(&mut app, &floor, spot.position.xz().to_array(), Vec2::NEG_Y);
            for side in (0..8).map(|k| k as f32 * 45.0) {
                *app.world_mut().resource_mut::<Azimuth>() = Azimuth::default().at(side);
                (0..3).for_each(|_| app.update());
                out.push((side as usize / 45, app.world().resource::<Sight>().lost));
            }
        }
        out
    });
    let mut hidden = [0; 8];
    lost.iter().for_each(|(side, lost)| hidden[*side] += usize::from(*lost));
    let places = lost.len() / 8;
    assert!(places > 200 && hidden.iter().all(|h| h * 20 < places), "{hidden:?} of {places}");
}

/// Run it alone: `cargo test --release -p strate-sandbox what_turning_costs -- --ignored --nocapture`.
#[test]
#[ignore = "prints times of this machine"]
fn what_turning_costs() {
    println!(
        "| Place | Distance | Still, median us | Turning, median us | p95 | Max | New decisions |"
    );
    println!("|---|---|---|---|---|---|---|");
    for (place, close) in PLACES.iter().flat_map(|place| [(*place, false), (*place, true)]) {
        let mut table = Table::at(place, 60.0);
        if close {
            view(&mut table.app, ORIGINAL, 6.0);
            table.rest(2.0, |_| ());
        }
        let cost = |app: &App| app.world().resource::<Costs>().verdicts.as_secs_f64() * 1e6;
        let share = |values: &mut Vec<f64>, share: f64| {
            values.sort_by(f64::total_cmp);
            values[((values.len() - 1) as f64 * share) as usize]
        };
        let (mut still, mut turning, mut decided) = (Vec::new(), Vec::new(), 0);
        table.rest(2.0, |app| still.push(cost(app)));
        let mut side = ORIGINAL;
        table.turn(360.0, 90.0, |app| {
            turning.push(cost(app));
            let judged = app.world().resource::<Azimuth>().judged();
            decided += u32::from(judged != side);
            side = judged;
        });
        println!(
            "| {:?}, `{}` | {} | {:.0} | {:.0} | {:.0} | {:.0} | {decided} of {} |",
            place.0,
            place.1,
            if close { "nearest" } else { "framing" },
            share(&mut still, 0.5),
            share(&mut turning, 0.5),
            share(&mut turning, 0.95),
            share(&mut turning, 1.0),
            turning.len(),
        );
    }
}
