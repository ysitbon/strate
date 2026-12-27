//! Walks that change place all the time, with every frame judged by a witness.
//!
//! `motion` checks the older techniques. Here a mass opens along the lines of sight, and four
//! things may never happen: ground missing under the feet, a figure out of sight for longer
//! than a blink, an opening that jumps, and one that opens and closes again and again.

use std::collections::HashMap;
use std::f32::consts::FRAC_1_SQRT_2;
use std::time::Duration;

use bevy::prelude::*;
use bevy::time::TimeUpdateStrategy;
use district_demo::Layout;
use strate_core::id::PartId;

use crate::LogicalWorld;
use crate::explorer::{Autopilot, Explorer, Intent};
use crate::headless::{app_in, face, flaw_of_active_floor, hold};
use crate::occlusion::{Masking, Sight};
use crate::places::PLACES;
use crate::region::RegionSettings;
use crate::route::Route;
use crate::scenes::Scene;
use crate::witness::{Witness, blockers, compare, ground_ahead, picture};

const N: Vec2 = Vec2::NEG_Y;
const S: Vec2 = Vec2::Y;
const E: Vec2 = Vec2::X;
const W: Vec2 = Vec2::NEG_X;
const UP: Vec2 = Vec2::new(-FRAC_1_SQRT_2, -FRAC_1_SQRT_2);
const REST: Vec2 = Vec2::ZERO;

/// Longest time the figure may be out of sight, in seconds. An opening takes 0.22 to grow, so
/// it has to start before it is needed.
const BLINK: f32 = 0.1;
/// An opening that comes back this soon after it closed is a flicker, in seconds.
const SOON: f32 = 0.8;

enum Act {
    Walk(Vec2, f32),
    Slow(Vec2, f32),
    /// Presses a key once.
    Press(KeyCode),
}

use Act::{Press, Slow, Walk};

struct Stride {
    name: &'static str,
    from: (&'static str, [f32; 2]),
    acts: &'static [Act],
    /// Floor the walk has to end on, so that it cannot pass by going nowhere.
    ends_on: &'static str,
    /// Turns back on purpose. Openings may then come back too.
    turns: bool,
}

const REFERENCE: &[Stride] = &[
    Stride {
        name: "below the bridge",
        from: ("lane/bend", [3.0, -10.5]),
        acts: &[Walk(S, 2.5), Walk(REST, 2.5)],
        ends_on: "lane/underpass",
        turns: false,
    },
    Stride {
        name: "through the toll house",
        from: ("house/hall", [36.0, 18.0]),
        acts: &[Walk(N, 1.6), Walk(REST, 2.5)],
        ends_on: "",
        turns: false,
    },
    Stride {
        name: "hesitating at a threshold",
        from: ("house/hall", [36.0, 18.0]),
        acts: &[
            Walk(N, 0.8),
            Walk(S, 0.3),
            Walk(N, 0.3),
            Walk(REST, 0.4),
            Walk(S, 0.3),
            Walk(N, 0.5),
            Walk(REST, 2.5),
        ],
        ends_on: "",
        turns: true,
    },
    Stride {
        name: "up to the gallery",
        from: ("street/terrace", [22.0, 0.5]),
        acts: &[Walk(E, 1.6), Walk(REST, 2.5)],
        ends_on: "gallery",
        turns: false,
    },
    Stride {
        name: "around the second crossing",
        from: ("lane/undercroft", [12.0, -14.0]),
        acts: &[Walk(N, 2.4), Walk(UP, 0.6), Walk(REST, 2.5)],
        ends_on: "",
        turns: false,
    },
];

const SCALE: &[Stride] = &[
    Stride {
        name: "along the lower street",
        from: ("low/street", [13.0, 2.6]),
        acts: &[Walk(W, 1.9), Walk(N, 0.4), Walk(W, 0.4), Walk(REST, 2.5)],
        ends_on: "low/street",
        turns: false,
    },
    Stride {
        name: "from the street into the hall",
        from: ("low/street", [4.5, 3.0]),
        acts: &[Walk(N, 2.6), Walk(REST, 2.5)],
        ends_on: "",
        turns: false,
    },
    Stride {
        name: "out of the hall again",
        from: ("low/street", [4.5, 3.0]),
        acts: &[Walk(N, 2.6), Walk(S, 2.6), Walk(REST, 2.5)],
        ends_on: "low/street",
        turns: true,
    },
    Stride {
        name: "up a switchback",
        from: ("residence/first/1", [2.2, -17.6]),
        acts: &[Walk(N, 1.3), Walk(E, 0.75), Walk(S, 1.4), Walk(REST, 2.5)],
        ends_on: "residence/first/2",
        turns: false,
    },
    Stride {
        name: "slowly up a switchback",
        from: ("residence/first/1", [2.2, -17.6]),
        acts: &[Slow(N, 2.8), Slow(E, 1.6), Slow(S, 1.6), Walk(REST, 2.5)],
        ends_on: "",
        turns: false,
    },
    Stride {
        name: "up, a pause on the landing, and down again",
        from: ("residence/first/1", [2.2, -17.6]),
        acts: &[Walk(N, 1.3), Walk(REST, 1.0), Walk(S, 1.4), Walk(REST, 2.5)],
        ends_on: "residence/first/1",
        turns: true,
    },
    Stride {
        name: "turning back in the middle of a flight",
        from: ("residence/first/1", [2.2, -17.6]),
        acts: &[
            Walk(N, 0.7),
            Walk(S, 0.3),
            Walk(N, 0.3),
            Walk(S, 0.3),
            Walk(N, 0.8),
            Walk(REST, 2.5),
        ],
        ends_on: "",
        turns: true,
    },
    Stride {
        name: "up the stairs of the works",
        from: ("works/aisle", [-40.2, 1.4]),
        acts: &[Walk(N, 2.6), Walk(E, 0.8), Walk(S, 2.6), Walk(REST, 2.5)],
        ends_on: "works/gantry",
        turns: false,
    },
    Stride {
        name: "down the stairs of the works",
        from: ("works/gantry", [-37.7, 1.4]),
        acts: &[Walk(N, 2.6), Walk(W, 0.8), Walk(S, 2.6), Walk(REST, 2.5)],
        ends_on: "works/aisle",
        turns: false,
    },
    Stride {
        name: "out onto the upper street",
        from: ("residence/second/5", [-12.0, -17.6]),
        acts: &[Walk(W, 1.4), Walk(REST, 2.5)],
        ends_on: "high/forecourt",
        turns: false,
    },
    Stride {
        name: "a door that closes ahead",
        from: ("residence/second/5", [-12.0, -17.6]),
        acts: &[
            Walk(REST, 0.3),
            Press(KeyCode::F6),
            Walk(REST, 0.8),
            Walk(W, 0.8),
            Walk(REST, 2.5),
        ],
        ends_on: "residence/exit",
        turns: false,
    },
    Stride {
        name: "below the viaduct",
        from: ("low/street", [-8.0, 3.5]),
        acts: &[Walk(W, 2.2), Walk(REST, 2.5)],
        ends_on: "",
        turns: false,
    },
    Stride {
        name: "through a wall between two rooms",
        from: ("residence/first/3", [2.2, -17.6]),
        acts: &[Walk(W, 1.6), Walk(REST, 2.5)],
        ends_on: "",
        turns: false,
    },
];

/// Frames of a clock, in seconds.
#[derive(Clone, Copy, Debug)]
enum Clock {
    Even(f32),
    /// Between 60 Hz and 25 Hz, without a pattern.
    Uneven,
}

impl Clock {
    fn tick(self, frame: u32) -> f32 {
        match self {
            Self::Even(rate) => 1.0 / rate,
            Self::Uneven => {
                let scattered = (frame.wrapping_mul(2_654_435_769) >> 16) % 1000;
                0.0167 + 0.0233 * scattered as f32 / 1000.0
            }
        }
    }
}

type Opens = (PartId, bool, [f32; PLACES]);

#[derive(Default)]
struct Judge {
    clock: f32,
    unseen: f32,
    unsure: f32,
    last: Option<(Witness, Vec<Opens>)>,
    /// When each opening last began to close.
    closed: HashMap<(PartId, usize), (f32, [f32; 4])>,
    /// When the figure last walked in front of a part that had closed. Past the end of a wall
    /// between two flights, it needs the wall open again.
    passed: HashMap<PartId, f32>,
    flickers: Vec<String>,
}

impl Judge {
    fn check(&mut self, app: &mut App, seconds: f32) -> Result<(), String> {
        self.clock += seconds;
        if let Some(flaw) = flaw_of_active_floor(app) {
            return Err(format!("the floor under the feet: {flaw}"));
        }
        let witness = Witness::of(app);
        let footing = app.world_mut().query::<&Explorer>().single(app.world()).unwrap().footing;
        let world = &app.world().resource::<LogicalWorld>().0;
        let reading = witness.read(&world.map, footing);
        let lasting = |bad: bool, time: f32| if bad { time + seconds } else { 0.0 };
        self.unseen = lasting(reading.body < 0.6, self.unseen);
        self.unsure = lasting(reading.footing < 0.5, self.unsure);
        if self.unseen > BLINK {
            return Err(format!("the figure is out of sight: {reading:?}"));
        }
        if self.unsure > BLINK {
            let behind = blockers(app);
            let mut behind: Vec<_> = behind.into_iter().collect();
            behind.sort_by_key(|(_, count)| std::cmp::Reverse(*count));
            behind.truncate(3);
            return Err(format!("the ground at the feet is out of sight: {reading:?}, {behind:?}"));
        }
        let now = witness.openings();
        // The steepest point of the easing, and the rounding of the table.
        let fastest = 1.5 * seconds / RegionSettings::default().timing.fade_out + 0.01;
        for (solid, (part, ..)) in now.iter().enumerate() {
            if self.closed.keys().any(|(id, _)| id == part)
                && witness.stands_behind(solid, footing.position)
            {
                self.passed.insert(*part, self.clock);
            }
        }
        let last = self.last.take();
        let pairs = last.iter().flat_map(|(_, before)| before.iter().zip(&now).enumerate());
        for (solid, (a, b)) in pairs.filter(|(_, (a, b))| a.0 == b.0) {
            // A floor comes back at once when it is stepped on. That is a promise.
            if a.1 || b.1 || a.2 == b.2 {
                continue;
            }
            for (i, (was, is)) in a.2.iter().zip(&b.2).enumerate().filter(|(_, (a, b))| a != b) {
                let name = || &world.structure.part(b.0).unwrap().name;
                // A part that only now comes in front of an open place joins it at once. What
                // counts is a point that stood there before.
                let share = was.max(*is);
                let shows = |w: &Witness| w.shows(solid, i, share);
                let (then, seen) = (&last.as_ref().unwrap().0, shows(&witness));
                if (is - was).abs() > fastest && seen.iter().zip(shows(then)).any(|(a, b)| *a && b)
                {
                    return Err(format!("{} jumps from {was:.2} to {is:.2}", name()));
                }
                if !seen.contains(&true) {
                    continue;
                }
                if is < was {
                    self.closed.insert((b.0, i), (self.clock, then.plane(i)));
                } else if self
                    .closed
                    .remove(&(b.0, i))
                    .is_some_and(|(at, plane)| self.clock - at < SOON && plane == witness.plane(i))
                    && self.passed.get(&b.0).is_none_or(|at| self.clock - at > SOON)
                {
                    self.flickers.push(format!(
                        "{} at {:.2} s for {:.1?}",
                        name(),
                        self.clock,
                        witness.plane(i)
                    ));
                }
            }
        }
        self.last = Some((witness, now));
        Ok(())
    }
}

fn run(layout: Layout, strides: &[Stride], clock: Clock) {
    let flaws: Vec<String> = std::thread::scope(|scope| {
        let walks = strides.iter().map(|s| scope.spawn(move || walk(layout, s, clock).err()));
        let walks: Vec<_> = walks.collect();
        walks.into_iter().filter_map(|walk| walk.join().unwrap()).collect()
    });
    assert!(flaws.is_empty(), "{clock:?}: {flaws:#?}");
}

fn walk(layout: Layout, stride: &Stride, clock: Clock) -> Result<(), String> {
    let mut app = app_in(layout, Masking::Sightlines);
    app.insert_resource(Autopilot);
    let (surface, at) = stride.from;
    let first = stride.acts.iter().find_map(|act| match act {
        Walk(direction, _) | Slow(direction, _) if *direction != REST => Some(*direction),
        _ => None,
    });
    face(&mut app, surface, at, first.unwrap());
    let mut judge = Judge::default();
    let mut frame = 0;
    for act in stride.acts {
        let (direction, duration, slow) = match act {
            Walk(direction, seconds) => (*direction, *seconds, false),
            Slow(direction, seconds) => (*direction, *seconds, true),
            Press(key) => {
                app.world_mut().remove_resource::<Autopilot>();
                hold(&mut app, *key, 1);
                app.insert_resource(Autopilot);
                judge.last = None;
                continue;
            }
        };
        let mut left = duration;
        while left > 0.0 {
            let seconds = clock.tick(frame);
            let step = TimeUpdateStrategy::ManualDuration(Duration::from_secs_f32(seconds));
            app.insert_resource(step);
            *app.world_mut().resource_mut::<Intent>() = Intent { direction, slow };
            app.update();
            (frame, left) = (frame + 1, left - seconds);
            let problem = judge.check(&mut app, seconds);
            problem.map_err(|p| format!("{}, {:.3} s: {p}", stride.name, judge.clock))?;
        }
    }
    let explorer = app.world_mut().query::<&Explorer>().single(app.world()).unwrap();
    let (footing, heading) = (explorer.footing, explorer.heading);
    let map = &app.world().resource::<LogicalWorld>().0.map;
    let floor = map.surface(footing.surface).unwrap().name.clone();
    if !stride.ends_on.is_empty() && floor != stride.ends_on {
        return Err(format!("{} ends on {floor}", stride.name));
    }
    if !stride.turns && !judge.flickers.is_empty() {
        return Err(format!("{} flickers: {:?}", stride.name, judge.flickers));
    }
    let partly = |w: &f32| *w > 0.0 && *w < 1.0;
    let last = judge.last.iter().flat_map(|(_, opens)| opens);
    if last.into_iter().any(|(_, _, opens)| opens.iter().any(partly)) {
        return Err(format!("{} never settles", stride.name));
    }
    // Everything the walk has opened is closed again, but for the margin that avoids flicker.
    if stride.acts.iter().any(|act| matches!(act, Press(_))) {
        return Ok(());
    }
    let (ground, _) = ground_ahead(map, footing, 9.0);
    let at = [footing.position.x, footing.position.z];
    let mut whole = app_in(layout, Masking::Off);
    face(&mut whole, &floor, at, heading);
    let mut fresh = app_in(layout, Masking::Sightlines);
    face(&mut fresh, &floor, at, heading);
    let whole = picture(&mut whole);
    let [walked, fresh] = [&mut app, &mut fresh].map(|a| compare(&whole, &picture(a), &ground));
    if walked.needless > fresh.needless + 0.06 {
        return Err(format!("{} leaves {walked:?} open, against {fresh:?}", stride.name));
    }
    Ok(())
}

#[test]
fn every_stride_is_steady_at_30_hz() {
    run(Layout::Reference, REFERENCE, Clock::Even(30.0));
    run(Layout::Scale, SCALE, Clock::Even(30.0));
}

#[test]
fn every_stride_is_steady_at_60_hz() {
    run(Layout::Reference, REFERENCE, Clock::Even(60.0));
    run(Layout::Scale, SCALE, Clock::Even(60.0));
}

#[test]
fn every_stride_is_steady_at_120_hz() {
    run(Layout::Reference, REFERENCE, Clock::Even(120.0));
    run(Layout::Scale, SCALE, Clock::Even(120.0));
}

#[test]
fn every_stride_is_steady_on_an_uneven_clock() {
    run(Layout::Reference, REFERENCE, Clock::Uneven);
    run(Layout::Scale, SCALE, Clock::Uneven);
}

/// The route of the benchmark, which crosses each layout from end to end. The check in the game
/// is stricter than the witness: one frame with every point of the figure covered counts.
fn tour(layout: Layout) {
    let mut app = app_in(layout, Masking::Sightlines);
    app.insert_resource(Autopilot);
    let world = app.world().resource::<LogicalWorld>();
    let floors = Scene::of(layout).walk;
    let mut route = Route::through(world, floors);
    let start = world.0.map.surface_named(floors[0]).unwrap().center();
    face(&mut app, floors[0], [start.x, start.z], W);
    let step = Duration::from_secs_f32(1.0 / 60.0);
    app.insert_resource(TimeUpdateStrategy::ManualDuration(step));
    for _ in 0..60 * 120 {
        let explorer = app.world_mut().query::<&Explorer>().single(app.world()).unwrap();
        let at = explorer.footing.position;
        let direction = route.direction(at);
        if route.is_done() {
            return;
        }
        *app.world_mut().resource_mut::<Intent>() = Intent { direction, slow: false };
        app.update();
        let lost = app.world().resource::<Sight>().lost;
        assert!(!lost, "the figure is hidden at {at} by {:?}", blockers(&mut app));
    }
    panic!("the route does not end");
}

#[test]
fn the_figure_stays_in_sight_on_the_whole_route() {
    tour(Layout::Reference);
    tour(Layout::Scale);
}

/// Stairs of both buildings turn around a wall. The figure climbs and comes down without a
/// stop. On the flight before the wall, seen from the camera, the wall has to be there. On the
/// flight behind it, it has to be open.
#[test]
fn the_wall_between_two_flights_shows_behind_the_figure() {
    let stairs = [
        ("residence/first", 1, "residence/first/spine/1"),
        ("residence/second", 4, "residence/second/spine/4"),
        ("works/stairs", 0, "works/stairs/spine/0"),
    ];
    for (stair, storey, wall) in stairs {
        let floor = |part: &str| format!("{stair}/{storey}{part}");
        let map = &app_in(Layout::Scale, Masking::Off);
        let world = map.world().resource::<LogicalWorld>();
        let ends = |flight: &str| -> Vec<String> {
            let map = &world.0.map;
            let id = map.surface_named(flight).unwrap().id;
            let beyond = map.exits(id).map(|p| map.surface(p.other(id)).unwrap().name.clone());
            beyond.filter(|name| *name != floor("/half")).collect()
        };
        let (low, high) = (ends(&floor("/up"))[0].clone(), ends(&floor("/on"))[0].clone());
        let up = vec![low, floor("/up"), floor("/half"), floor("/on"), high];
        let down: Vec<String> = up.iter().rev().cloned().collect();
        for way in [up, down] {
            let names: Vec<&str> = way.iter().map(String::as_str).collect();
            let shares = wall_along(&names, wall);
            let [open, whole] = [("/up", 1), ("/on", 0)].map(|(part, i)| shares[&floor(part)][i]);
            assert!(open > 0.85, "{wall} is open for {open} of the way behind it, {way:?}");
            assert!(whole > 0.85, "{wall} is whole for {whole} of the way before it, {way:?}");
        }
    }
}

/// Share of the frames on each floor where a wall is whole, then where it is open.
fn wall_along(way: &[&str], wall: &str) -> HashMap<String, [f32; 2]> {
    let mut app = app_in(Layout::Scale, Masking::Sightlines);
    app.insert_resource(Autopilot);
    let world = app.world().resource::<LogicalWorld>();
    let mut route = Route::through(world, way);
    let start = world.0.map.surface_named(way[0]).unwrap().center();
    face(&mut app, way[0], [start.x, start.z], N);
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(16)));
    let mut counts: HashMap<String, [f32; 3]> = HashMap::new();
    for _ in 0..600 {
        let explorer = app.world_mut().query::<&Explorer>().single(app.world()).unwrap();
        let footing = explorer.footing;
        let direction = route.direction(footing.position);
        if route.is_done() {
            break;
        }
        *app.world_mut().resource_mut::<Intent>() = Intent { direction, slow: false };
        app.update();
        let part = PartId::from_name(wall);
        let opens = Witness::of(&mut app).openings();
        let of_wall = opens.iter().filter(|(id, ..)| *id == part).flat_map(|(_, _, o)| o);
        let most = of_wall.fold(0.0_f32, |most, share| most.max(*share));
        let map = &app.world().resource::<LogicalWorld>().0.map;
        let name = map.surface(footing.surface).unwrap().name.clone();
        let count = counts.entry(name).or_default();
        count[0] += f32::from(u8::from(most < 0.05));
        count[1] += f32::from(u8::from(most > 0.95));
        count[2] += 1.0;
    }
    counts.into_iter().map(|(name, [a, b, n])| (name, [a / n, b / n])).collect()
}
