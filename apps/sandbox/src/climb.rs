//! Climbs stairs along their walls and checks every frame.
//!
//! The middle of a flight is the easy case. Along a wall, the figure is the closest it gets to
//! what may hide it, and the storey above opens while the floor below is still in use.

use std::collections::{BTreeMap, HashMap};
use std::time::Duration;

use bevy::prelude::*;
use bevy::time::TimeUpdateStrategy;
use district_demo::Layout;
use strate_core::geometry::Bounds;
use strate_core::id::PartId;

use crate::LogicalWorld;
use crate::explorer::{Autopilot, Intent};
use crate::headless::{app_in, face, flaw_of_active_floor, footing};
use crate::occlusion::{Masking, Sight};
use crate::projection::Section;
use crate::reveal::{Reveal, Shown, Slot};
use crate::route::Route;
use crate::verdict::Masses;

/// A mass that changes its mind twice within this time flickers, in seconds.
const SOON: f32 = 0.8;
/// A move shorter than this goes unnoticed, in meters.
const SEEN: f32 = 0.3;
/// A handrail comes with the floor it stands on, which is whole at once. In meters.
const SLIVER: f32 = 0.12;
/// Time for the wall behind the figure to stand whole again, in seconds.
const PROMPT: f32 = 0.45;
/// Longest time the figure may be out of sight, in seconds.
const BLINK: f32 = 0.1;
/// Share of its height that a section may gain or lose in a second. A transition takes a
/// quarter of a second and is the fastest halfway.
const FASTEST: f32 = 9.0;
/// Height of a wall above a floor that reads as a wall, in meters.
const WALL: f32 = 1.0;

/// Corners of a turn in the stairwell, then the start of the next one.
type Turn = [[f32; 2]; 4];

const OUTER: Turn = [[1.4, -23.2], [5.5, -23.2], [5.5, -16.9], [1.4, -16.9]];
const INNER: Turn = [[2.9, -21.8], [4.0, -21.8], [4.0, -18.3], [2.9, -18.3]];

struct Climb {
    from: (&'static str, [f32; 2]),
    along: Vec<[f32; 2]>,
    ends_on: &'static str,
    /// Storeys passed, by the elevation of their floors.
    storeys: &'static [f32],
}

fn climbs() -> Vec<Climb> {
    let up = |turn: Turn| [&turn[..], &turn[..3]].concat();
    let down = |turn: Turn| up([turn[1], turn[0], turn[3], turn[2]]);
    vec![
        Climb {
            from: ("residence/first/0", [1.4, -17.0]),
            along: up(OUTER),
            ends_on: "residence/first/2",
            storeys: &[0.0, 3.4, 6.8],
        },
        Climb {
            from: ("residence/first/0", [2.9, -17.0]),
            along: up(INNER),
            ends_on: "residence/first/2",
            storeys: &[0.0, 3.4, 6.8],
        },
        Climb {
            from: ("residence/first/2", [5.5, -17.0]),
            along: down(OUTER),
            ends_on: "residence/first/0",
            storeys: &[6.8, 3.4, 0.0],
        },
        Climb {
            from: ("residence/first/2", [4.0, -17.0]),
            along: down(INNER),
            ends_on: "residence/first/0",
            storeys: &[6.8, 3.4, 0.0],
        },
    ]
}

/// What is drawn of a section, as a height in meters, and its last moves.
#[derive(Clone, Copy)]
struct Drawn {
    height: f32,
    /// Signed length of the move in progress, and when it last went on.
    travel: f32,
    moved: f32,
    /// The same for the move before it, which went the other way.
    former: (f32, f32),
}

impl Drawn {
    fn at_rest(height: f32) -> Self {
        Self { height, travel: 0.0, moved: f32::MIN, former: (0.0, f32::MIN) }
    }

    fn follow(&mut self, height: f32, clock: f32) {
        let step = height - self.height;
        self.height = height;
        if step.abs() < 1e-4 {
            return;
        }
        if step * self.travel < 0.0 {
            self.former = (self.travel, self.moved);
            self.travel = 0.0;
        }
        self.travel += step;
        self.moved = clock;
    }

    /// Whether it came back right after it had left, or the other way around.
    fn flickers(&self) -> bool {
        self.travel.abs().min(self.former.0.abs()) > SEEN && self.moved - self.former.1 < SOON
    }
}

/// Elevation up to which the wall between two flights is drawn. The wall of a storey stands on the
/// one below it.
fn top_of_wall(app: &mut App, stair: &str, k: usize) -> f32 {
    let walls = [k, k + 1].map(|k| PartId::from_name(&format!("{stair}/spine/{k}")));
    let sections = drawn(app);
    let top = |wall: PartId, from: f32| {
        let own = sections.iter().filter(|s| s.part == wall && s.foot < from + SLIVER);
        own.map(|s| s.foot + s.height).fold(from, f32::max)
    };
    let own = sections.iter().filter(|s| s.part == walls[0]);
    let foot = own.map(|s| s.foot).fold(f32::MAX, f32::min);
    // Sections may be stacked too.
    let lower = (0..8).fold(foot, |reached, _| top(walls[0], reached));
    (0..8).fold(lower, |reached, _| top(walls[1], reached))
}

struct Piece {
    entity: Entity,
    part: PartId,
    foot: f32,
    /// What is drawn of it, and all of it, in meters.
    height: f32,
    whole: f32,
}

/// Height of each section that is on screen.
fn drawn(app: &mut App) -> Vec<Piece> {
    let rows: BTreeMap<u16, Shown> =
        app.world().resource::<Reveal>().shown().map(|row| (row.slot, row)).collect();
    let mut sections = app.world_mut().query::<(Entity, &Section, &Slot)>();
    let height = |(entity, section, slot): (Entity, &Section, &Slot)| {
        let Bounds { min, max } = section.bounds.bounds();
        let whole = max.y - min.y;
        let left = rows.get(&slot.0).map_or(whole, |row| {
            let cut = row.plane.xy().dot(section.bounds.center.xz()) + row.plane.z;
            (cut.min(max.y) - min.y).max(0.0) * (1.0 - row.removal)
        });
        Piece { entity, part: section.part, foot: min.y, height: left, whole }
    };
    sections.iter(app.world()).map(height).collect()
}

fn run(rate: f32) {
    for (number, climb) in climbs().into_iter().enumerate() {
        let mut app = app_in(Layout::Scale, Masking::Hybrid);
        let seconds = 1.0 / rate;
        app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f32(seconds)));
        app.insert_resource(Autopilot);
        face(&mut app, climb.from.0, climb.from.1, Vec2::NEG_Y);
        let building = {
            let masses = app.world().resource::<Masses>();
            masses.building(PartId::from_name("residence/0/south/head")).unwrap()
        };
        let mut route = Route::along(&climb.along);
        let (mut clock, mut lost, mut longest) = (0.0, 0.0f32, 0.0f32);
        let (mut storeys, mut problems): (Vec<f32>, Vec<String>) = Default::default();
        let mut states: HashMap<Entity, Drawn> = HashMap::new();
        let mut since = (String::new(), 0.0f32);
        let mut passed = None;
        while !route.is_done() {
            let feet = footing(&mut app);
            let direction = route.direction(feet.position);
            *app.world_mut().resource_mut::<Intent>() = Intent { direction, slow: false };
            app.update();
            clock += seconds;
            // The wall between the flights, once the figure has been in front of it for a while.
            let feet = footing(&mut app);
            let (back, stair) = {
                let map = &app.world().resource::<LogicalWorld>().0.map;
                let name = &map.surface(feet.surface).unwrap().name;
                if since.0 != *name {
                    since = (name.clone(), 0.0);
                }
                let flight = name.strip_suffix("/on").and_then(|n| n.rsplit_once('/'));
                let part = |(s, k): (&str, &str)| PartId::from_name(&format!("{s}/spine/{k}"));
                let stair = flight.map(|(s, k)| (s.to_owned(), k.parse::<usize>().unwrap()));
                (flight.map(part), stair)
            };
            since.1 += seconds;
            assert!(clock < 40.0, "climb {number} is stuck at {:?}", feet.position);
            let at = |what: String| format!("climb {number}, {rate} Hz, {clock:.2} s: {what}");

            let flaw = flaw_of_active_floor(&mut app);
            assert_eq!(flaw, None, "{}", at("the floor under the feet".into()));

            lost = if app.world().resource::<Sight>().lost { lost + seconds } else { 0.0 };
            longest = longest.max(lost);

            let reveal = app.world().resource::<Reveal>();
            assert_eq!(reveal.overflow, 0, "{}", at("the table is full".into()));
            let floor = reveal.storeys()[&building].floor;
            if storeys.last() != Some(&floor) {
                storeys.push(floor);
            }
            if let Some((stair, k)) = &stair {
                passed = Some(PartId::from_name(&format!("{stair}/spine/{}", k + 1)));
            }
            if let Some((stair, k)) = stair.filter(|_| since.1 > PROMPT) {
                let top = top_of_wall(&mut app, &stair, k) - feet.position.y;
                if top < WALL {
                    problems.push(at(format!("the wall ends {top:.2} m above the feet")));
                }
            }
            for Piece { entity, part, height, whole, .. } in drawn(&mut app) {
                let state = states.entry(entity).or_insert(Drawn::at_rest(height));
                let step = (height - state.height).abs();
                state.follow(height, clock);
                if Some(part) == back && since.1 > PROMPT && height < whole - SLIVER {
                    problems.push(at(format!("{height:.2} m of the wall behind the figure")));
                }
                let what = if step > (whole * FASTEST * seconds).max(SLIVER) {
                    format!("jumps by {step:.2} m")
                } else if state.flickers() && Some(part) == passed {
                    // It stood behind the figure on the flight, and hides the next flight from
                    // the landing. A flight takes less than a second, so it moves twice.
                    *state = Drawn::at_rest(height);
                    continue;
                } else if state.flickers() {
                    "leaves and comes back".into()
                } else {
                    continue;
                };
                let world = app.world().resource::<LogicalWorld>();
                let name = &world.0.structure.part(part).unwrap().name;
                problems.push(at(format!("{name} {what}")));
                *state = Drawn::at_rest(height);
            }
        }
        let map = &app.world().resource::<LogicalWorld>().0.map;
        let end = map.surface_named(climb.ends_on).unwrap().id;
        assert_eq!(footing(&mut app).surface, end, "climb {number}");
        assert_eq!(storeys.len(), climb.storeys.len(), "climb {number}: {storeys:?}");
        for (seen, expected) in storeys.iter().zip(climb.storeys) {
            assert!((seen - expected).abs() < 0.01, "climb {number}: {storeys:?}");
        }
        let first = &problems[..problems.len().min(12)];
        assert!(problems.is_empty(), "{} problems, first {first:#?}", problems.len());
        assert!(longest <= BLINK, "climb {number}, {rate} Hz: out of sight for {longest} s");
    }
}

#[test]
fn a_climb_along_the_walls_is_steady_at_30_hz() {
    run(30.0);
}

#[test]
fn a_climb_along_the_walls_is_steady_at_60_hz() {
    run(60.0);
}

#[test]
fn a_climb_along_the_walls_is_steady_at_120_hz() {
    run(120.0);
}

/// Between two flights stands one wall. It hides the flight behind it, and it is the back of the
/// flight in front of it.
#[test]
fn the_wall_between_two_flights_is_low_in_front_and_whole_behind() {
    let mut app = app_in(Layout::Scale, Masking::Hybrid);
    for (stair, storeys) in [("first", 0..3), ("second", 3..5)] {
        for k in storeys {
            for (flight, behind) in [("up", true), ("on", false)] {
                let name = format!("residence/{stair}/{k}/{flight}");
                let (min, max) = {
                    let map = &app.world().resource::<LogicalWorld>().0.map;
                    map.surface_named(&name).unwrap().boundary.bounds()
                };
                // Along each side of the flight and in the middle, from one end to the other.
                for x in [min.x + 0.35, min.x.midpoint(max.x), max.x - 0.35] {
                    for z in [min.y + 0.4, min.y.midpoint(max.y), max.y - 0.4] {
                        face(&mut app, &name, [x, z], Vec2::NEG_Y);
                        // Time for the last change to end.
                        (0..60).for_each(|_| app.update());
                        let feet = footing(&mut app).position;
                        let top = top_of_wall(&mut app, &format!("residence/{stair}"), k);
                        let above = top - feet.y;
                        assert_eq!(above < WALL, behind, "{name}, {x}, {z}: {above} m");
                    }
                }
            }
        }
    }
}
