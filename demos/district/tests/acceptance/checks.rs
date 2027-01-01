//! What every layout with a program has to keep. Each check lists what is wrong, by name.

use std::collections::BTreeSet;

use crate::explorer::Explorer;
use district_demo::{BODY, CLEARANCE, District, PRIVATE, PUBLIC, STAIRS};
use glam::{Vec2, Vec3Swizzles};
use strate_core::contract::{
    Purpose, clear_opening, entrance_fault, headroom, misfits, overhangs, shaft_blockers,
};
use strate_core::id::{PartId, SurfaceId};
use strate_core::structure::all_obstructions;

pub fn part_name(district: &District, id: PartId) -> &str {
    &district.structure.part(id).unwrap().name
}

/// Floors of private doors, lower than public ways.
fn private(district: &District) -> BTreeSet<SurfaceId> {
    let doors = district.program.entrances.iter().filter(|e| e.required == PRIVATE);
    doors.map(|e| SurfaceId::from_name(&e.between[1])).collect()
}

pub fn floating(district: &District) -> Vec<String> {
    let found = district.structure.unsupported();
    found.into_iter().map(|id| part_name(district, id).into()).collect()
}

pub fn obstructions(district: &District) -> Vec<String> {
    let doors = private(district);
    all_obstructions(&district.structure, &district.map, CLEARANCE)
        .into_iter()
        .filter(|(surface, _)| !doors.contains(surface))
        .map(|(surface, part)| {
            let surface = &district.map.surface(surface).unwrap().name;
            format!("{surface} <- {}", part_name(district, part))
        })
        .collect()
}

/// S1: volumes that do not fit, and shafts or voids that something crosses.
pub fn broken_promises(district: &District) -> Vec<String> {
    let District { map, structure, program, .. } = district;
    let found = misfits(&program.envelopes, &program.reserves, structure, map, CLEARANCE.headroom);
    let mut out: Vec<String> = found.iter().map(|m| format!("{m:?}")).collect();
    for reserve in program.reserves.iter().filter(|r| r.purpose != Purpose::Interior) {
        let blockers = shaft_blockers(structure, reserve);
        let blockers = blockers.into_iter().map(|id| part_name(district, id));
        out.extend(blockers.map(|part| format!("{} <- {part}", reserve.name)));
    }
    out
}

/// S1: parts that leave their building by more than a balcony.
pub fn overhanging(district: &District) -> Vec<String> {
    let of = |envelope| overhangs(&district.structure, envelope, 1.35);
    let found = district.program.envelopes.iter().flat_map(of);
    found.map(|o| format!("{} by {}", part_name(district, o.part), o.reach)).collect()
}

/// S2: entrances out of order, and thresholds narrower than their kind requires.
pub fn narrow_ways(district: &District) -> Vec<String> {
    let District { map, structure, program, .. } = district;
    let start = district.spawn().surface;
    let fault = |e| entrance_fault(structure, map, e, start, BODY.step);
    let faults = program.entrances.iter().filter_map(|e| Some((e, fault(e)?)));
    let mut out: Vec<String> = faults.map(|(e, f)| format!("{}: {f:?}", e.name)).collect();
    let doors = private(district);
    for portal in map.portals() {
        let small = doors.contains(&portal.a) || doors.contains(&portal.b);
        let required = if small { PRIVATE } else { PUBLIC };
        let found = clear_opening(structure, portal, required.height, BODY.step);
        // Less than a millimeter is rounding.
        if found.width < required.width - 1e-3 {
            let names = [portal.a, portal.b].map(|id| &map.surface(id).unwrap().name);
            out.push(format!("{names:?}: {found:?}"));
        }
    }
    out
}

/// S3: floors with less free height than their doors.
pub fn low_ceilings(district: &District) -> Vec<String> {
    let District { map, structure, .. } = district;
    let doors = private(district);
    let low = |surface: &&strate_core::surface::Surface| {
        let least = if doors.contains(&surface.id) { PRIVATE.height } else { PUBLIC.height };
        headroom(structure, map, surface, BODY.step, STAIRS.edging) < least - 1e-3
    };
    map.surfaces().iter().filter(low).map(|s| s.name.clone()).collect()
}

/// Closed edges where nothing that a person can see stands in the way.
pub fn bare_edges(district: &District) -> Vec<String> {
    let District { map, structure, .. } = district;
    let mut bare = Vec::new();
    for surface in map.surfaces() {
        for barrier in map.barriers(surface.id) {
            let [a, b] = barrier.ends;
            let length = a.xz().distance(b.xz());
            if length < 0.7 {
                continue;
            }
            let along = (b - a).xz() / length;
            let mut outward = Vec2::new(-along.y, along.x);
            if outward.dot(surface.boundary.center() - a.xz()) > 0.0 {
                outward = -outward;
            }
            let count = (length / 0.5).ceil();
            let open = (0..count as u32)
                .filter(|i| {
                    let middle = a.lerp(b, (*i as f32 + 0.5) / count);
                    let near = [0.05, 0.2, 0.35].map(|d| middle.xz() + outward * d);
                    !near.iter().any(|p| {
                        structure.solids().blocks_body(*p, 0.05, middle.y + 0.4, middle.y + 1.0)
                    })
                })
                .count();
            if open as f32 * length / count > 0.6 {
                bare.push(format!("{}: {a} to {b}, {open} of {count}", surface.name));
            }
        }
    }
    bare
}

/// Crosses every threshold on foot, in both directions.
pub fn walk_every_link(district: &District) {
    for portal in district.map.portals() {
        for (from, to) in [(portal.a, portal.b), (portal.b, portal.a)] {
            let name = |id| district.map.surface(id).unwrap().name.as_str();
            let mut explorer = Explorer::on(district, name(from));
            explorer.travel(to, |p| p.id == portal.id);
            assert_eq!(explorer.visited, [from, to], "{} to {}", name(from), name(to));
        }
    }
}

/// Pushes the body against every edge in every direction, with steps far longer than a frame.
pub fn push_everywhere(district: &District) {
    let District { map, structure, .. } = district;
    for surface in map.surfaces() {
        for direction in 0..16 {
            let heading = Vec2::from_angle(direction as f32 * std::f32::consts::TAU / 16.0);
            let mut explorer = Explorer::on(district, &surface.name);
            for _ in 0..12 {
                explorer.push(heading * 1.7);
                let footing = explorer.footing;
                let floor = map.surface(footing.surface).unwrap();
                let plan = footing.position.xz();
                assert!(floor.boundary.contains(plan, 0.02), "left {}", floor.name);
                let low = footing.position.y + BODY.step + 0.02;
                let high = footing.position.y + BODY.height;
                assert!(
                    !structure.solids().blocks_body(plan, BODY.radius - 0.02, low, high),
                    "inside a solid at {} on {}",
                    footing.position,
                    floor.name,
                );
            }
        }
    }
}
