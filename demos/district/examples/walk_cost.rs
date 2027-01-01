//! What a step of the walking controller costs, and what it costs to measure a doorway.
//!
//! `cargo run --release -p district-demo --example walk_cost`. Every walk is scripted, so two
//! versions of the engine that agree on collisions take the same steps. The last column tells
//! whether they did.

use std::alloc::{GlobalAlloc, Layout as Memory, System};
use std::hint::black_box;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

use district_demo::{BODY, District, Layout, PUBLIC};
use glam::{Vec2, Vec3, Vec3Swizzles};
use strate_core::contract::clear_opening;
use strate_core::geometry::{ConvexPolygon, OrientedBox};
use strate_core::id::SurfaceId;
use strate_core::routes::shortest_route;
use strate_core::solids::SolidIndex;
use strate_core::structure::{Era, Part, Role, Structure};
use strate_core::surface::{Footing, Surface, WalkMap, WalkPlan};
use strate_core::walk::walk;

struct Counting;

static ALLOCATIONS: AtomicU64 = AtomicU64::new(0);

// SAFETY: every call goes to the system allocator unchanged.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, memory: Memory) -> *mut u8 {
        ALLOCATIONS.fetch_add(1, Ordering::Relaxed);
        unsafe { System.alloc(memory) }
    }

    unsafe fn dealloc(&self, at: *mut u8, memory: Memory) {
        unsafe { System.dealloc(at, memory) }
    }
}

#[global_allocator]
static COUNTING: Counting = Counting;

/// One frame at walking speed.
const STRIDE: f32 = 4.3 / 60.0;
const RUNS: usize = 15;
const CALLS: usize = 40_000;

fn part(i: usize, role: Role, shape: OrientedBox) -> Part {
    Part::new(format!("solid/{i}"), "bench", Era(0), role, shape)
}

fn structure(shapes: impl IntoIterator<Item = OrientedBox>) -> Structure {
    let parts = shapes.into_iter().enumerate();
    Structure::new(parts.map(|(i, shape)| part(i, Role::Column, shape))).unwrap()
}

/// A square floor of 80 m around the origin.
fn plain() -> WalkMap {
    let mut plan = WalkPlan::default();
    let outline = ConvexPolygon::rect(Vec2::splat(-40.0), Vec2::splat(40.0));
    plan.add(Surface::flat("floor", outline, 0.0));
    plan.build().unwrap()
}

/// Posts on a square grid, from -18 to 18 m.
fn posts(spacing: f32, width: f32, lean: f32) -> Vec<OrientedBox> {
    let count = (36.0 / spacing) as i32;
    let at = move |i: i32| -18.0 + (i as f32 + 0.5) * spacing;
    let places = (0..count).flat_map(move |i| (0..count).map(move |j| Vec2::new(at(i), at(j))));
    places
        .map(|p| {
            let foot = Vec3::new(p.x, 0.0, p.y);
            if lean == 0.0 {
                OrientedBox::upright(p, Vec2::splat(width), 0.0, 3.0, 0.0)
            } else {
                OrientedBox::beam(foot, foot + Vec3::new(lean, 3.0, 0.0), width, width)
            }
        })
        .collect()
}

/// Walks back and forth between -15 and 15 m, always asking for a full stride, and leans to one
/// side by `aside` meters per frame.
fn shuttle(aside: f32) -> impl FnMut(usize, Vec2) -> Vec2 {
    let mut heading = STRIDE;
    move |_, at| {
        if at.x.abs() > 15.0 {
            heading = -STRIDE * at.x.signum();
        }
        Vec2::new(heading, aside)
    }
}

struct Bench<'a> {
    map: &'a WalkMap,
    solids: &'a SolidIndex,
    start: Footing,
}

impl Bench<'_> {
    /// Median nanoseconds per call, candidates and allocations per call, and where it ended.
    fn run<S: FnMut(usize, Vec2) -> Vec2>(&self, name: &str, steps: impl Fn() -> S) {
        let mut times = Vec::new();
        let (mut candidates, mut moved) = (0_u64, 0_u64);
        let mut at = self.start;
        let before = ALLOCATIONS.load(Ordering::Relaxed);
        for _ in 0..RUNS {
            at = self.start;
            (candidates, moved) = (0, 0);
            let mut steps = steps();
            let start = Instant::now();
            for i in 0..CALLS {
                let walked = walk(self.map, self.solids, &BODY, at, steps(i, at.position.xz()));
                candidates += u64::from(walked.candidates);
                moved += u64::from(walked.footing != at);
                at = walked.footing;
            }
            times.push(start.elapsed().as_secs_f64() * 1e9 / CALLS as f64);
        }
        let allocations = ALLOCATIONS.load(Ordering::Relaxed) - before;
        times.sort_by(f64::total_cmp);
        let per = |n: u64| n as f64 / CALLS as f64;
        println!(
            "| {name} | {:.0} | {:.1} | {:.2} | {:.0} % | {:.3}, {:.3} |",
            times[RUNS / 2],
            per(candidates),
            per(allocations) / RUNS as f64,
            per(moved) * 100.0,
            at.position.x,
            at.position.z,
        );
    }
}

fn walking() {
    println!("| Walk | ns per call | Candidates | Allocations | Moved | Ends at |");
    println!("|---|---|---|---|---|---|");
    let map = plain();
    let on = |x: f32, z: f32| {
        let floor = &map.surfaces()[0];
        Footing { surface: floor.id, position: floor.at(Vec2::new(x, z)) }
    };
    let line = || shuttle(0.0);
    // Circles of 3.6 m that drift and stay within the grid of posts.
    let circle = || |i: usize, at: Vec2| Vec2::from_angle(i as f32 * 0.02) * STRIDE - at * 1e-3;

    let none = Structure::default();
    let bench = Bench { map: &map, solids: none.solids(), start: on(-15.0, 0.0) };
    bench.run("Unobstructed", line);

    // Two walls of 12 panels each, 2 m apart.
    let walls = (0..24).map(|i| {
        let center = Vec2::new((i / 2) as f32 * 3.0 - 16.5, if i % 2 == 0 { -1.2 } else { 1.2 });
        OrientedBox::upright(center, Vec2::new(3.0, 0.4), 0.0, 3.0, 0.0)
    });
    let walls = structure(walls);
    let bench = Bench { map: &map, solids: walls.solids(), start: on(-15.0, 0.0) };
    bench.run("Between walls, clear of both", line);
    bench.run("Sliding along a wall", || shuttle(0.03));

    // 1.2 m apart, so that the middle of an aisle is clear.
    for (name, width, lean) in [
        ("Aisle of 5 mm posts, no contact", 0.005, 0.0),
        ("Aisle of 20 cm posts, no contact", 0.2, 0.0),
        ("Aisle of leaning 5 mm posts, no contact", 0.005, 0.2),
    ] {
        let posts = structure(posts(1.2, width, lean));
        let bench = Bench { map: &map, solids: posts.solids(), start: on(-15.0, 0.0) };
        bench.run(name, line);
    }
    for (name, width, lean) in [
        ("Among 5 mm posts, in contact", 0.005, 0.0),
        ("Among 20 cm posts, in contact", 0.2, 0.0),
        ("Among leaning 5 cm posts, in contact", 0.05, 0.2),
    ] {
        let posts = structure(posts(1.2, width, lean));
        let bench = Bench { map: &map, solids: posts.solids(), start: on(0.0, 0.0) };
        bench.run(name, circle);
    }

    // Shelves on both sides: 30 boards within reach at any time, most of them at body height.
    let shelf = |i: i32| {
        let (bay, rest) = (i / 30, i % 30);
        let side = if rest < 15 { -0.6 } else { 0.6 };
        Vec3::new(bay as f32 * 0.9 - 18.0, 0.2 * (rest % 15) as f32, side)
    };
    let level = (0..1200)
        .map(shelf)
        .map(|at| OrientedBox::upright(at.xz(), Vec2::new(0.88, 0.4), at.y, at.y + 0.02, 0.0));
    // As thin as they lean, 4 mm from end to end. Each has to be cut.
    let leaning = (0..1200).map(shelf).map(|at| {
        let end = Vec3::new(0.44, 0.002, 0.0);
        OrientedBox::beam(at - end, at + end, 0.4, 0.001)
    });
    let (level, leaning) = (structure(level), structure(leaning));
    let bench = Bench { map: &map, solids: level.solids(), start: on(-15.0, 0.0) };
    bench.run("Dense shelves on both sides", line);
    bench.run("Sliding along dense shelves", || shuttle(0.03));
    let bench = Bench { solids: leaning.solids(), ..bench };
    bench.run("The same, thin and leaning by 4 mm", || shuttle(0.03));
}

/// The longest route of the section, there and back, steered like a player would.
fn route() {
    let district = District::of(Layout::Scale);
    let District { map, structure, .. } = &district;
    let ends = ["low/street", "high/belvedere"].map(SurfaceId::from_name);
    let way = shortest_route(map, ends[0], ends[1], |_| true).unwrap().waypoints;
    let start = Footing { surface: ends[0], position: map.surface(ends[0]).unwrap().center() };
    let mut times = Vec::new();
    let (mut calls, mut candidates, mut at) = (0_u64, 0_u64, start);
    let before = ALLOCATIONS.load(Ordering::Relaxed);
    for _ in 0..RUNS {
        (calls, candidates, at) = (0, 0, start);
        let from = Instant::now();
        for target in way.iter().chain(way.iter().rev()) {
            while at.position.xz().distance(target.xz()) >= 0.05 {
                let step = (target.xz() - at.position.xz()).clamp_length_max(STRIDE);
                let walked = walk(map, structure.solids(), &BODY, at, step);
                assert_ne!(walked.footing, at, "stuck at {}", at.position);
                (calls, candidates) = (calls + 1, candidates + u64::from(walked.candidates));
                at = walked.footing;
            }
        }
        times.push(from.elapsed().as_secs_f64() * 1e9 / calls as f64);
    }
    let allocations = ALLOCATIONS.load(Ordering::Relaxed) - before;
    times.sort_by(f64::total_cmp);
    println!(
        "| District, street to belvedere and back | {:.0} | {:.1} | {:.2} | {calls} calls | {:.3}, {:.3} |",
        times[RUNS / 2],
        candidates as f64 / calls as f64,
        allocations as f64 / (calls * RUNS as u64) as f64,
        at.position.x,
        at.position.z,
    );
}

fn doorways() {
    println!("\n| Doorway | µs per check | Allocations | Width |\n|---|---|---|---|");
    let mut plan = WalkPlan::default();
    let floor = |z: f32| ConvexPolygon::rect(Vec2::new(-0.6, z), Vec2::new(0.6, z + 3.0));
    plan.add(Surface::flat("a", floor(-3.0), 0.0));
    plan.add(Surface::flat("b", floor(0.0), 0.0));
    plan.link("a", "b");
    let map = plan.build().unwrap();
    let jambs = [-1.6, 1.6]
        .map(|x| OrientedBox::upright(Vec2::new(x, 0.0), Vec2::new(2.0, 0.2), 0.0, 3.0, 0.0));
    let posts = |count: usize, width: f32, lean: f32| {
        (0..count).map(move |i| {
            let x = (i as f32 + 1.0) / (count as f32 + 1.0) * 1.2 - 0.6;
            if lean == 0.0 {
                return OrientedBox::upright(Vec2::new(x, 0.0), Vec2::splat(width), 0.0, 3.0, 0.0);
            }
            let (foot, head) = (Vec3::new(x, 0.0, 0.0), Vec3::new(x + lean, 3.0, 0.0));
            OrientedBox::beam(foot, head, width, width)
        })
    };
    for (name, count, width, lean) in [
        ("Empty", 0, 0.0, 0.0),
        ("One 5 mm post", 1, 0.005, 0.0),
        ("One 5 cm post", 1, 0.05, 0.0),
        ("One leaning 5 cm post", 1, 0.05, 0.1),
        ("Eight 5 cm posts", 8, 0.05, 0.0),
        ("Eight leaning 5 cm posts", 8, 0.05, 0.05),
    ] {
        let structure = structure(jambs.into_iter().chain(posts(count, width, lean)));
        let check = || clear_opening(&structure, &map.portals()[0], PUBLIC.height, BODY.step);
        let mut times = Vec::new();
        let before = ALLOCATIONS.load(Ordering::Relaxed);
        for _ in 0..RUNS {
            let start = Instant::now();
            for _ in 0..CALLS / 20 {
                black_box(check());
            }
            times.push(start.elapsed().as_secs_f64() * 1e6 / (CALLS / 20) as f64);
        }
        let allocations = ALLOCATIONS.load(Ordering::Relaxed) - before;
        times.sort_by(f64::total_cmp);
        println!(
            "| {name} | {:.2} | {:.0} | {:.4} |",
            times[RUNS / 2],
            allocations as f64 / (RUNS * (CALLS / 20)) as f64,
            check().width
        );
    }
}

fn main() {
    println!("Median of {RUNS} runs. A call is one frame of walking, {STRIDE:.3} m.\n");
    walking();
    route();
    doorways();
}
