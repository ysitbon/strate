//! What it costs to check the contracts of the section, and how that grows with its size.
//!
//! `cargo run --release -p district-demo --example contract_cost`. Copies of the section stand
//! side by side, so the density stays the same while the number of parts grows.

use std::alloc::{GlobalAlloc, Layout as Memory, System};
use std::hint::black_box;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

use district_demo::{BODY, CLEARANCE, District, Layout, PUBLIC, STAIRS};
use glam::{Vec2, Vec3};
use strate_core::contract::{
    Envelope, Occupant, Purpose, Reserve, clear_opening, drifts, flights, misfits, overhangs,
    shaft_blockers,
};
use strate_core::geometry::{Bounds, ConvexPolygon};
use strate_core::id::{GroupId, PartId, SurfaceId};
use strate_core::structure::{Part, Structure, all_obstructions};
use strate_core::surface::{Surface, WalkMap, WalkPlan};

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

struct World {
    parts: Vec<Part>,
    map: WalkMap,
    envelopes: Vec<Envelope>,
    reserves: Vec<Reserve>,
}

/// Several sections in a row, each with names of its own.
fn repeated(district: &District, copies: usize) -> World {
    let mut plan = WalkPlan::default();
    let (mut parts, mut envelopes, mut reserves) = (vec![], vec![], vec![]);
    for copy in 0..copies {
        // A power of two keeps every joint exact.
        let away = Vec2::new(256.0 * copy as f32, 0.0);
        let named = |name: &str| format!("{copy}/{name}");
        let moved = |outline: &ConvexPolygon| {
            ConvexPolygon::new(outline.points().iter().map(|p| *p + away).collect()).unwrap()
        };
        let group = |id: GroupId| {
            let owner = district.program.envelopes.iter().find(|e| e.owner() == id);
            GroupId::from_name(&owner.map_or_else(|| named(&format!("{id:?}")), |e| named(&e.name)))
        };
        for part in district.structure.parts() {
            let mut part = part.clone();
            part.name = named(&part.name);
            part.id = PartId::from_name(&part.name);
            part.group = group(part.group);
            part.shape.center += Vec3::new(away.x, 0.0, away.y);
            let floor = part.surface.and_then(|id| district.map.surface(id));
            part.surface = floor.map(|s| SurfaceId::from_name(&named(&s.name)));
            parts.push(part);
        }
        for surface in district.map.surfaces() {
            plan.add(shifted(surface, named(&surface.name), away));
        }
        for portal in district.map.portals() {
            let name = |id| named(&district.map.surface(id).unwrap().name);
            plan.link(&name(portal.a), &name(portal.b));
        }
        envelopes.extend(district.program.envelopes.iter().cloned().map(|mut e| {
            e.name = named(&e.name);
            e.tiers.iter_mut().for_each(|t| t.outline = moved(&t.outline));
            e
        }));
        reserves.extend(district.program.reserves.iter().cloned().map(|mut r| {
            (r.name, r.owner) = (named(&r.name), r.owner.as_deref().map(named));
            r.outline = moved(&r.outline);
            for occupant in &mut r.admits {
                let (Occupant::Walkway(name) | Occupant::Part(name)) = occupant;
                *name = named(name);
            }
            r
        }));
    }
    World { parts, map: plan.build().unwrap(), envelopes, reserves }
}

fn shifted(surface: &Surface, name: String, away: Vec2) -> Surface {
    let points = surface.boundary.points();
    if surface.is_flat() {
        let outline = points.iter().map(|p| *p + away).collect();
        return Surface::flat(name, ConvexPolygon::new(outline).unwrap(), surface.center().y);
    }
    let uphill = surface.gradient().normalize();
    let half = |axis: Vec2| {
        let along = points.iter().map(|p| axis.dot(*p - surface.boundary.center()));
        along.fold(0.0, f32::max)
    };
    let end = |side: f32| {
        let p = surface.boundary.center() + uphill * half(uphill) * side;
        surface.at(p) + Vec3::new(away.x, 0.0, away.y)
    };
    Surface::ramp(name, end(-1.0), end(1.0), 2.0 * half(uphill.perp()))
}

/// Median time in milliseconds and allocations of one run.
fn cost<T>(mut run: impl FnMut() -> T) -> String {
    let mut times = Vec::new();
    let before = ALLOCATIONS.load(Ordering::Relaxed);
    for _ in 0..7 {
        let start = Instant::now();
        black_box(run());
        times.push(start.elapsed().as_secs_f64() * 1e3);
    }
    let allocations = (ALLOCATIONS.load(Ordering::Relaxed) - before) / 7;
    times.sort_by(f64::total_cmp);
    format!("{:.2} ms, {:.0}k", times[3], allocations as f64 / 1e3)
}

fn main() {
    let district = District::of(Layout::Scale);
    println!(
        "The whole district from its authored rules: {}\n",
        cost(|| District::of(Layout::Scale))
    );
    println!("Median of seven runs, and heap allocations of one run.\n");
    let mut columns: Vec<Vec<(&str, String)>> = Vec::new();
    for copies in [1, 2, 4, 8] {
        let World { parts, map, envelopes, reserves } = repeated(&district, copies);
        let structure = Structure::new(parts.clone()).unwrap();
        let kept: Vec<_> = reserves.iter().filter(|r| r.purpose != Purpose::Interior).collect();
        let faults = misfits(&envelopes, &reserves, &structure, &map, CLEARANCE.headroom);
        assert!(faults.is_empty(), "{faults:?}");
        assert!(kept.iter().all(|r| shaft_blockers(&structure, r).is_empty()));

        // What the index hands to the exact test, for every volume up to the sky.
        let near = |r: &Reserve| {
            let (min, max) = r.outline.bounds();
            let (low, high) = (Vec3::new(min.x, r.base, min.y), Vec3::new(max.x, 1e5, max.y));
            structure.solids().parts_near(&Bounds::new(low, high), 0.0).len()
        };
        let candidates: Vec<usize> = reserves.iter().map(near).collect();
        let cut: usize = candidates.iter().sum();
        let most = candidates.iter().max().unwrap();
        columns.push(vec![
            ("Parts", parts.len().to_string()),
            ("Walkways", map.surfaces().len().to_string()),
            ("Reserved volumes", reserves.len().to_string()),
            ("Candidates for all volumes", format!("{cut}, {most} at most")),
            ("Every pair of volume and part", (reserves.len() * parts.len()).to_string()),
            ("Pairs of volumes", (reserves.len() * (reserves.len() - 1) / 2).to_string()),
            ("Index and supports", cost(|| Structure::new(parts.iter().cloned()).unwrap())),
            (
                "S1 volumes",
                cost(|| misfits(&envelopes, &reserves, &structure, &map, CLEARANCE.headroom)),
            ),
            (
                "S1 occupants of shafts and voids",
                cost(|| kept.iter().map(|r| shaft_blockers(&structure, r).len()).sum::<usize>()),
            ),
            (
                "S2 widths of thresholds",
                cost(|| {
                    let portals = map.portals().iter();
                    let width = |p| clear_opening(&structure, p, PUBLIC.height, BODY.step).width;
                    portals.map(width).sum::<f32>()
                }),
            ),
            ("S3 flights", cost(|| flights(&structure, &map, &STAIRS))),
            ("Free space over walkways", cost(|| all_obstructions(&structure, &map, CLEARANCE))),
            (
                "S6 overhangs",
                cost(|| {
                    let out = envelopes.iter().map(|e| overhangs(&structure, e, 1.35).len());
                    out.sum::<usize>()
                }),
            ),
            ("S6 drift", cost(|| drifts(&map, &map, 0.0))),
        ]);
    }
    println!("| Copies of the section | 1 | 2 | 4 | 8 |\n|---|---|---|---|---|");
    for (i, (label, _)) in columns[0].iter().enumerate() {
        let values: Vec<&str> = columns.iter().map(|c| c[i].1.as_str()).collect();
        println!("| {label} | {} |", values.join(" | "));
    }
}
