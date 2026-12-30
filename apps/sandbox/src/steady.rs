//! Walks through the places where the view used to change its mind.
//!
//! Every check reads what the shader is given on each frame, at three frame rates. A decision
//! that settles in the end may still have moved a wall up and down on the way.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::time::Duration;

use bevy::math::Vec3Swizzles;
use bevy::prelude::*;
use bevy::time::TimeUpdateStrategy;
use district_demo::Layout;
use strate_core::id::PartId;
use strate_core::structure::{Part, Role};

use crate::LogicalWorld;
use crate::climb::{drawn, top_of_wall};
use crate::explorer::{Autopilot, Intent};
use crate::headless::{app_in, face, footing};
use crate::occlusion::Masking;
use crate::partitions::InteriorWalls;
use crate::projection::Section;
use crate::reveal::{Reveal, Shown, Slot};
use crate::route::Route;
use crate::transition::level;
use crate::veil::Candidates;
use crate::verdict::{Masses, Treatment, VerdictSettings};

pub const RATES: [f32; 3] = [30.0, 60.0, 120.0];
/// A wall this high above a floor stands, in meters. A cut one ends at 0.8 m.
const STANDS: f32 = 1.0;
/// Changes smaller than this go unnoticed, in meters.
const SEEN: f32 = 0.05;
/// A surface, a place on it, then the points to walk through.
pub type Tour = (&'static str, [f32; 2], &'static [[f32; 2]]);

pub struct Walk {
    pub app: App,
    seconds: f32,
}

impl Walk {
    pub fn starting(rate: f32, surface: &str, at: [f32; 2]) -> Self {
        Self::under(InteriorWalls::default(), rate, surface, at)
    }

    /// The same under another policy for the walls between rooms.
    pub fn under(walls: InteriorWalls, rate: f32, surface: &str, at: [f32; 2]) -> Self {
        let mut app = app_in(Layout::Scale, Masking::Hybrid);
        app.world_mut().resource_mut::<VerdictSettings>().walls = walls;
        let seconds = 1.0 / rate;
        app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f32(seconds)));
        app.insert_resource(Autopilot);
        face(&mut app, surface, at, Vec2::NEG_Y);
        let mut walk = Self { app, seconds };
        walk.wait(1.0, |_| ());
        walk
    }

    fn step(&mut self, direction: Vec2, mut check: impl FnMut(&mut App)) {
        *self.app.world_mut().resource_mut::<Intent>() = Intent { direction, slow: false };
        self.app.update();
        check(&mut self.app);
    }

    pub fn along(&mut self, points: &[[f32; 2]], mut check: impl FnMut(&mut App)) {
        let mut route = Route::along(points);
        let mut left = (20.0 / self.seconds) as usize;
        while !route.is_done() {
            let direction = route.direction(footing(&mut self.app).position);
            self.step(direction, &mut check);
            left -= 1;
            assert!(left > 0, "stuck at {:?}", footing(&mut self.app).position);
        }
    }

    pub fn wait(&mut self, seconds: f32, mut check: impl FnMut(&mut App)) {
        for _ in 0..(seconds / self.seconds).ceil() as usize {
            self.step(Vec2::ZERO, &mut check);
        }
    }

    /// Top of the wall between two flights, above the feet.
    fn spine(&mut self, k: usize) -> f32 {
        let feet = footing(&mut self.app).position.y;
        top_of_wall(&mut self.app, "residence/first", k) - feet
    }

    /// What is drawn of the wall of one storey, in meters.
    fn height(&mut self, wall: PartId) -> f32 {
        let own = drawn(&mut self.app).into_iter().filter(|p| p.part == wall);
        own.map(|p| p.height).fold(0.0, f32::max)
    }
}

pub fn name(app: &App, part: PartId) -> String {
    app.world().resource::<Masses>().structure.part(part).unwrap().name.clone()
}

/// Counts the moves of every part: how many times what is drawn of it starts to change.
#[derive(Default)]
pub struct Moves {
    last: HashMap<Entity, (f32, f32)>,
    pub count: BTreeMap<PartId, BTreeMap<Entity, usize>>,
}

impl Moves {
    pub fn watch(&mut self, app: &mut App) {
        for piece in drawn(app) {
            let (height, trend) = *self.last.get(&piece.entity).unwrap_or(&(piece.height, 0.0));
            let step = piece.height - height;
            let next = if step.abs() < 1e-4 { 0.0 } else { step.signum() };
            if next != 0.0 && next != trend {
                *self.count.entry(piece.part).or_default().entry(piece.entity).or_default() += 1;
            }
            self.last.insert(piece.entity, (piece.height, next));
        }
    }

    pub fn most(&self) -> Option<(PartId, usize)> {
        let of = |moves: &BTreeMap<Entity, usize>| *moves.values().max().unwrap();
        self.count.iter().map(|(part, moves)| (*part, of(moves))).max_by_key(|m| m.1)
    }
}

/// The corridor, the first landing and the first steps are one place. Going back and forth
/// between them changes nothing at all.
#[test]
fn a_stair_entrance_can_be_crossed_again_and_again() {
    for rate in RATES {
        let mut walk = Walk::starting(rate, "residence/corridor", [3.4, -15.4]);
        let mut moves = Moves::default();
        walk.along(&[[3.0, -17.2]], |app| moves.watch(app));
        for _ in 0..3 {
            let turn = [[3.4, -15.9], [2.6, -17.2], [3.4, -16.2], [2.2, -18.0], [3.0, -17.2]];
            walk.along(&turn, |app| moves.watch(app));
        }
        walk.wait(1.0, |app| moves.watch(app));
        let most = moves.most().map(|(part, n)| (name(&walk.app, part), n));
        assert_eq!(most, None, "{rate} Hz");
    }
}

/// The wall between two flights shows as soon as the way on is clear of it, wherever the figure
/// stops on the landing.
#[test]
fn the_wall_beside_a_landing_follows_the_place_and_not_the_step() {
    for rate in RATES {
        let mut walk = Walk::starting(rate, "residence/first/0/up", [2.1, -20.6]);
        assert!(walk.spine(0) < STANDS, "it hides the flight");
        walk.along(&[[2.1, -22.5]], |_| ());
        walk.wait(1.0, |_| ());
        assert!(walk.spine(0) < STANDS, "{rate} Hz: the flight it hides is right there");
        walk.along(&[[4.8, -22.5]], |_| ());
        walk.wait(1.0, |_| ());
        let surface = footing(&mut walk.app).surface;
        let map = &walk.app.world().resource::<LogicalWorld>().0.map;
        assert_eq!(map.surface(surface).unwrap().name, "residence/first/0/half");
        assert!(walk.spine(0) > STANDS, "{rate} Hz: still low although nothing is behind it");
        walk.along(&[[2.1, -22.5]], |_| ());
        walk.wait(1.0, |_| ());
        assert!(walk.spine(0) < STANDS, "{rate} Hz: on the way back down");
    }
}

/// Wherever the figure crosses the landing, the wall moves once. A few steps back and forth
/// around that place do not move it again.
#[test]
fn crossing_a_landing_moves_the_wall_once() {
    let wall = PartId::from_name("residence/first/spine/0");
    for rate in RATES {
        for z in [-23.1, -22.5, -21.9] {
            let mut walk = Walk::starting(rate, "residence/first/0/half", [1.6, z]);
            let mut moves = Moves::default();
            let count = |moves: &Moves| {
                moves.count.get(&wall).map_or(0, |m| m.values().copied().max().unwrap())
            };
            walk.along(&[[5.3, z]], |app| moves.watch(app));
            walk.wait(0.6, |app| moves.watch(app));
            assert_eq!(count(&moves), 1, "{rate} Hz, z {z}: on the way up");
            walk.along(&[[1.6, z]], |app| moves.watch(app));
            walk.wait(0.6, |app| moves.watch(app));
            assert_eq!(count(&moves), 2, "{rate} Hz, z {z}: on the way down");
            // Hesitating anywhere on the way.
            for x in [2.6, 3.1, 3.6, 4.1, 4.6] {
                walk.along(&[[x, z]], |_| ());
                walk.wait(0.6, |_| ());
                let mut moves = Moves::default();
                for _ in 0..4 {
                    walk.along(&[[x + 0.2, z], [x - 0.1, z]], |app| moves.watch(app));
                }
                assert!(count(&moves) <= 1, "{rate} Hz, {x} {z}: {}", count(&moves));
            }
        }
    }
}

/// Turning around while the wall is on its way takes it back from where it stands.
#[test]
fn reversing_on_a_landing_reverses_the_wall() {
    let wall = PartId::from_name("residence/first/spine/0");
    for rate in RATES {
        for after in [0.05, 0.12, 0.2] {
            let mut walk = Walk::starting(rate, "residence/first/0/half", [2.4, -22.5]);
            let start = walk.height(wall);
            let mut frames = 0;
            while (walk.height(wall) - start).abs() < SEEN {
                walk.step(Vec2::X, |_| ());
                frames += 1;
                assert!(frames < 400, "it never rises");
            }
            let mut last = walk.height(wall);
            // Fast enough for a transition of a quarter of a second, and never a jump.
            let limit = 4.0 * 9.0 / rate;
            for i in 0..(1.2 * rate) as usize {
                let east = (i as f32) < after * rate;
                walk.step(if east { Vec2::X } else { Vec2::NEG_X }, |_| ());
                let top = walk.height(wall);
                assert!((top - last).abs() < limit, "{rate} Hz, {after} s: {last} to {top}");
                last = top;
            }
            assert!((last - start).abs() < SEEN, "{rate} Hz, {after} s: {last} instead of {start}");
        }
    }
}

const STAIR: [[f32; 2]; 7] = [
    [2.1, -22.5],
    [4.8, -22.5],
    [4.8, -17.4],
    [2.1, -17.4],
    [2.1, -22.5],
    [4.8, -22.5],
    [4.8, -17.4],
];

/// Guardrails say where a floor ends. They stay for as long as their floor does, and leave with it:
/// alone, they would hang in the air.
#[test]
fn railings_stay_with_their_floor() {
    let walks: [Tour; 3] = [
        ("residence/first/0", [2.1, -17.4], &STAIR),
        ("works/stairs/0/half", [-37.7, -8.6], &[[-37.7, -1.5], [-37.7, -8.4], [-40.2, -8.4]]),
        ("high/passage", [-18.0, -8.0], &[[-18.0, -2.0]]),
    ];
    for (surface, at, points) in walks {
        let mut walk = Walk::starting(60.0, surface, at);
        let rails: BTreeMap<PartId, PartId> = {
            let world = walk.app.world();
            let structure = &world.resource::<LogicalWorld>().0.structure;
            // Rails are named after the floor they edge.
            let rail = |part: &Part| {
                let surface = part.name.strip_prefix("edging/")?.rsplitn(4, '/').nth(3)?;
                let floor = structure.parts().find(|p| p.name == format!("plate/{surface}"))?;
                Some((part.id, floor.id))
            };
            structure.parts().filter_map(rail).collect()
        };
        assert!(rails.len() > 100);
        let check = |app: &mut App| {
            let verdicts = app.world().resource::<Reveal>().verdicts();
            for (rail, floor) in &rails {
                let gone = [rail, floor].map(|part| verdicts.contains_key(part));
                let what = name(app, *rail);
                assert!(!gone[0] || gone[1], "{what} is lost from {surface}");
                // The post at a corner may belong to the next floor as well.
                let post = what.ends_with("post") || what.ends_with("end");
                assert!(gone[0] || !gone[1] || post, "{what} outlasts its floor from {surface}");
            }
        };
        walk.along(points, check);
    }
}

/// What stands behind the stair stays behind it, from the corridor to the last step. The rooms
/// next to it are not worth a wall.
#[test]
fn the_back_wall_of_a_stair_stays_while_it_is_climbed() {
    for rate in RATES {
        let mut walk = Walk::starting(rate, "residence/corridor", [3.0, -15.6]);
        let seconds = walk.seconds;
        let mut settled = BTreeMap::new();
        let mut check = |app: &mut App| {
            let feet = footing(app).position.y;
            for k in 0..3 {
                let floor = k as f32 * 3.4;
                // A storey opens half a meter before its floor.
                let current = feet > floor - 0.45 && feet < floor + 2.85;
                let time = settled.entry(k).or_insert(0.0);
                *time = if current { *time + seconds } else { 0.0 };
                if *time < 0.45 {
                    continue;
                }
                let part = PartId::from_name(&format!("residence/{k}/core/west"));
                for piece in drawn(app).iter().filter(|p| p.part == part) {
                    let top = piece.foot + piece.height;
                    // On the first steps it still ends with the walls of the rooms.
                    let least = if feet > floor + 1.5 { 2.3 } else { 1.8 - SEEN };
                    assert!(top > floor + least, "{rate} Hz: {k} ends at {top} from {feet}");
                }
            }
        };
        walk.along(&[[2.1, -17.4]], &mut check);
        walk.along(&STAIR, &mut check);
        walk.wait(0.5, &mut check);
    }
}

/// The wall on the side of the camera is low enough for the flight in use, and no lower: the
/// flights below would show through it.
#[test]
fn flights_left_behind_stay_enclosed() {
    let mut app = app_in(Layout::Scale, Masking::Hybrid);
    let top = |app: &mut App, name: &str| {
        let part = PartId::from_name(name);
        let own = drawn(app);
        own.iter().filter(|p| p.part == part).map(|p| p.foot + p.height).fold(f32::MIN, f32::max)
    };
    for k in 0..3 {
        let floor = k as f32 * 3.4;
        for z in [-21.0, -20.0, -19.2] {
            face(&mut app, &format!("residence/first/{k}/on"), [4.7, z], Vec2::NEG_Y);
            (0..60).for_each(|_| app.update());
            let side = top(&mut app, &format!("residence/{k}/core/east"));
            assert!(side - floor > 1.8 - SEEN, "{k}, {z}: {}", side - floor);
            for below in 0..k {
                for wall in ["core/west", "core/east"] {
                    let name = format!("residence/{below}/{wall}");
                    let missing = floor - 3.4 * (k - below - 1) as f32 - top(&mut app, &name);
                    assert!(missing < 0.45, "{name} is cut by {missing} m from {k}, {z}");
                }
            }
        }
    }
}

/// The last resort is for a body that is hidden, never for a way ahead that is.
#[test]
fn nothing_opens_around_a_figure_in_plain_sight() {
    let mut walk = Walk::starting(60.0, "infill/shop", [18.2, -3.0]);
    let clear = |app: &mut App| {
        let open = app.world().resource::<Candidates>().0;
        assert_eq!(open, 0, "{:?}", footing(app).position);
    };
    walk.along(&[[17.2, -0.9], [19.2, -1.0], [18.2, -3.0]], clear);
    walk.wait(0.5, clear);
}

/// The roof, the walls and the posts of a building leave at the same moment, at the same pace,
/// and come back the same way.
#[test]
fn a_building_in_front_leaves_as_one() {
    for rate in RATES {
        let mut walk = Walk::starting(rate, "low/east", [38.5, 4.0]);
        let own: BTreeSet<PartId> = {
            let world = walk.app.world();
            let structure = &world.resource::<LogicalWorld>().0.structure;
            let masses = world.resource::<Masses>();
            let building = masses.building(PartId::from_name("kiosk-row/mass/1/roof"));
            let own = structure.parts().filter(|p| p.role != Role::Foundation);
            own.filter(|p| masses.building(p.id) == building).map(|p| p.id).collect()
        };
        let mut counts = BTreeSet::new();
        let mut flips = 0;
        let mut last = 0;
        let mut check = |app: &mut App| {
            let verdicts = app.world().resource::<Reveal>().verdicts();
            let gone = own.iter().filter(|p| verdicts.contains_key(p)).count();
            counts.insert(gone);
            flips += usize::from(gone != last);
            last = gone;
        };
        walk.along(&[[33.0, 4.0], [38.5, 4.0]], &mut check);
        for _ in 0..3 {
            walk.along(&[[34.4, 4.0], [35.6, 4.0]], &mut check);
        }
        assert_eq!(counts.len(), 2, "{rate} Hz: whole or gone, {counts:?} of {}", own.len());
        assert!((2..=3).contains(&flips), "{rate} Hz: {flips}");
    }
}

/// Everything ends at one height, or leaves.
#[test]
fn a_building_in_front_is_cut_at_one_height() {
    let mut walk = Walk::starting(60.0, "low/east", [33.0, 4.0]);
    walk.wait(0.5, |_| ());
    let world = walk.app.world();
    let masses = world.resource::<Masses>();
    let building = masses.building(PartId::from_name("kiosk-row/mass/1/roof"));
    let verdicts = world.resource::<Reveal>().verdicts();
    let assembly = &masses.assembly;
    let hosts = verdicts.iter().filter(|(p, _)| {
        let i = assembly.index(**p).unwrap();
        masses.building(**p) == building && assembly.host(i) == i
    });
    let mut levels: Vec<f32> = hosts
        .filter_map(|(_, v)| match v.treatment {
            Treatment::CutAt(level) => Some(level),
            _ => None,
        })
        .collect();
    levels.dedup();
    assert_eq!(levels.len(), 1, "{levels:?}");
}

/// Once the figure stops, everything settles and nothing changes again.
#[test]
fn nothing_moves_after_stopping_on_a_stair() {
    for rate in RATES {
        let mut walk = Walk::starting(rate, "residence/first/0", [2.1, -17.4]);
        for leg in STAIR.windows(2) {
            let [a, b] = [Vec2::from(leg[0]), Vec2::from(leg[1])];
            for share in [0.35, 0.7, 1.0] {
                walk.along(&[a.lerp(b, share).to_array()], |_| ());
                walk.wait(0.6, |_| ());
                let mut moves = Moves::default();
                walk.wait(1.5, |app| moves.watch(app));
                let most = moves.most().map(|(part, _)| name(&walk.app, part));
                assert_eq!(most, None, "{rate} Hz at {:?}", footing(&mut walk.app).position);
            }
        }
    }
}

/// What the shader is given for every section: its two planes, and how much is gone between.
#[derive(Default)]
struct Bands {
    last: HashMap<Entity, ([f32; 2], f32)>,
    /// Sections seen on their way.
    seen: usize,
}

impl Bands {
    fn watch(&mut self, app: &mut App, fastest: f32) {
        let rows = app.world().resource::<Reveal>().shown();
        let rows: HashMap<u16, Shown> = rows.map(|row| (row.slot, row)).collect();
        let mut query = app.world_mut().query::<(Entity, &Section, &Slot)>();
        let mut together: BTreeMap<PartId, Vec<f32>> = BTreeMap::new();
        for (entity, section, slot) in query.iter(app.world()) {
            let whole = ([1e6; 2], 0.0);
            let at = section.bounds.center.xz();
            let next = rows.get(&slot.0).filter(|_| slot.0 != 0).map_or(whole, |row| {
                (row.planes.map(|plane| level(plane, at).clamp(-1e6, 1e6)), row.gone)
            });
            let last = self.last.insert(entity, next).unwrap_or(next);
            let same = |a: f32, b: f32| (a - b).abs() < SEEN;
            let ([low, high], gone) = next;
            let ([below, above], before) = last;
            // Between two frames, a section is on one passage or at one of its ends.
            let one = same(low, below) && same(high, above);
            let begins = same(below, above) && (same(below, low) || same(below, high));
            let ends = same(low, high) && (same(low, below) || same(low, above));
            let part = section.mass;
            assert!(one || begins || ends, "{}: {last:?} then {next:?}", name(app, part));
            // The share kept of the band, whichever end it started from.
            if one && !same(low, high) {
                let step = (gone - before).abs();
                assert!(step <= fastest, "{}: {before} then {gone}", name(app, part));
            }
            if gone > 0.0 {
                self.seen += 1;
                together.entry(part).or_default().push(gone);
            }
        }
        for (part, shares) in together {
            let (least, most) =
                shares.iter().fold((1.0_f32, 0.0_f32), |(a, b), s| (a.min(*s), b.max(*s)));
            assert!(most - least < 1e-3, "{}: parts of it differ, {shares:?}", name(app, part));
        }
    }
}

/// A cut never travels. Whatever changes does so between two states that stay in place, in one
/// piece, also when the figure turns around on the way.
#[test]
fn what_gives_way_does_so_in_place() {
    for rate in RATES {
        // A quarter of a second from one state to the other, half again as fast in the middle.
        let fastest = 6.0 / rate + 1e-3;
        let walks: [Tour; 2] = [
            ("low/east", [38.5, 4.0], &[[33.0, 4.0], [38.5, 4.0], [34.2, 4.0], [36.4, 4.0]]),
            ("residence/first/0", [2.1, -17.4], &STAIR),
        ];
        for (surface, from, legs) in walks {
            let mut walk = Walk::starting(rate, surface, from);
            let mut bands = Bands::default();
            walk.along(legs, |app| bands.watch(app, fastest));
            for _ in 0..3 {
                for direction in [Vec2::X, Vec2::NEG_X] {
                    for _ in 0..(0.15 * rate) as usize {
                        walk.step(direction, |app| bands.watch(app, fastest));
                    }
                }
            }
            walk.wait(0.6, |app| bands.watch(app, fastest));
            assert!(bands.seen > 0, "{surface}: nothing changed");
            assert!(bands.last.values().all(|(_, gone)| *gone == 0.0), "a grain remains");
        }
    }
}

/// A hall holds its stairs and what spans it above. A footbridge that hides the first flight
/// stays away for the whole climb, although it passes within reach of the stair.
#[test]
fn what_hangs_over_a_stair_stays_away_while_it_is_climbed() {
    for rate in RATES {
        let mut walk = Walk::starting(rate, "works/stairs/0/up", [-40.2, -0.4]);
        let over: BTreeSet<PartId> = {
            let world = walk.app.world().resource::<LogicalWorld>();
            let parts = world.0.structure.parts().filter(|p| p.name.contains("works/catwalk"));
            // Its two end posts stand on the landing above, which stays in view.
            parts.filter(|p| p.shape.bounds().max.x > -36.0).map(|p| p.id).collect()
        };
        assert!(!over.is_empty());
        let mut seen = BTreeSet::new();
        let up = [[-40.2, -8.0], [-37.7, -8.6], [-37.7, -1.0]];
        walk.along(&up, |app| {
            let shown = drawn(app).into_iter().filter(|p| over.contains(&p.part));
            seen.extend(shown.filter(|p| p.height > SEEN).map(|p| p.part));
        });
        let seen: Vec<_> = seen.into_iter().map(|part| name(&walk.app, part)).collect();
        assert!(seen.is_empty(), "{rate} Hz: {seen:?}");
    }
}
