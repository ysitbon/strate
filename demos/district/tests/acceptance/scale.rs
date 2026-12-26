//! Acceptance tests for the section at human scale. No renderer is involved.

use std::collections::BTreeSet;

use crate::explorer::Explorer;
use district_demo::{BODY, CLEARANCE, CUT, District, Layout, PRIVATE, PUBLIC, STAIRS, Storey};
use glam::{Vec2, Vec3, Vec3Swizzles};
use strate_core::contract::{
    Drift, Purpose, Reserve, StairRule, clear_opening, drifts, entrance_fault, flights, headroom,
    measure, misfits, overhangs, shaft_blockers, stair_faults, window_fault,
};
use strate_core::convex::ConvexSolid;
use strate_core::geometry::{Bounds, OrientedBox};
use strate_core::id::{PassageId, SurfaceId};
use strate_core::routes::{reachable, shortest_route};
use strate_core::structure::{Era, Part, Role, Structure, all_obstructions};
use strate_core::surface::{Access, Footing, Surface};

fn district() -> District {
    District::of(Layout::Scale)
}

/// Floors of private doors, lower than public ways.
fn private(district: &District) -> BTreeSet<SurfaceId> {
    let doors = district.program.entrances.iter().filter(|e| e.required == PRIVATE);
    doors.map(|e| SurfaceId::from_name(&e.between[1])).collect()
}

fn part_name(district: &District, id: strate_core::id::PartId) -> &str {
    &district.structure.part(id).unwrap().name
}

#[test]
fn every_part_reaches_a_foundation() {
    let district = district();
    let floating: Vec<_> =
        district.structure.unsupported().into_iter().map(|id| part_name(&district, id)).collect();
    assert!(floating.is_empty(), "{} floating parts: {floating:#?}", floating.len());
}

#[test]
fn walking_space_is_free_of_solids() {
    let district = district();
    let doors = private(&district);
    let blocked: Vec<_> = all_obstructions(&district.structure, &district.map, CLEARANCE)
        .into_iter()
        .filter(|(surface, _)| !doors.contains(surface))
        .map(|(surface, part)| {
            let surface = &district.map.surface(surface).unwrap().name;
            format!("{surface} <- {}", part_name(&district, part))
        })
        .collect();
    assert!(blocked.is_empty(), "{} obstructions: {blocked:#?}", blocked.len());
}

#[test]
fn volumes_fit_and_keep_their_promise() {
    let district = district();
    let District { map, structure, program, .. } = &district;
    let found = misfits(&program.envelopes, &program.reserves, structure, map, CLEARANCE.headroom);
    assert!(found.is_empty(), "{} misfits: {found:#?}", found.len());
    for reserve in program.reserves.iter().filter(|r| r.purpose != Purpose::Interior) {
        let blockers: Vec<_> = shaft_blockers(structure, reserve)
            .into_iter()
            .map(|id| part_name(&district, id))
            .collect();
        assert!(blockers.is_empty(), "{} is crossed by {blockers:?}", reserve.name);
    }
}

#[test]
fn a_slab_added_to_a_stairwell_is_reported() {
    let district = district();
    for name in ["residence/first-stair", "residence/second-stair"] {
        let well = district.program.reserves.iter().find(|r| r.name == name).unwrap();
        let (min, max) = well.outline.bounds();
        let middle = well.base + well.height * 0.5;
        let across = Bounds::new(
            Vec3::new(min.x - 1.0, middle, min.y + 1.0),
            Vec3::new(max.x + 1.0, middle + 0.2, min.y + 1.4),
        );
        let slab =
            Part::new("late/slab", "late", Era(1), Role::Slab, OrientedBox::from_bounds(across));
        let parts = district.structure.parts().cloned().chain([slab.clone()]);
        let rebuilt = Structure::new(parts).unwrap();
        assert_eq!(shaft_blockers(&rebuilt, well), [slab.id].into(), "{name}");
    }
}

/// The areas of a storey divide its gross area. A rounding step of an `f32` is 1.2e-7 of its
/// value, and every storey takes some tens of cuts.
#[test]
fn the_areas_of_every_storey_add_up() {
    let district = district();
    for envelope in &district.program.envelopes {
        for Storey { floor, account } in district.storeys(envelope) {
            let (gross, divided) = (account.gross, account.divided());
            let rounding = gross * f32::EPSILON * 64.0;
            assert!(
                (gross - divided).abs() <= rounding,
                "{} at {floor}: {account:?}",
                envelope.name
            );
        }
    }
}

/// No storey is forgotten or counted twice, and nothing in a reserved room ends below the
/// cut. Both ways to measure a room then have to give the same area.
#[test]
fn every_reserved_room_is_accounted_for_once() {
    let district = district();
    let mut seen = 0;
    for envelope in &district.program.envelopes {
        let storeys = district.storeys(envelope);
        let own = |r: &&Reserve| {
            r.purpose == Purpose::Interior && r.owner.as_deref() == Some(envelope.name.as_str())
        };
        let rooms: Vec<_> = district.program.reserves.iter().filter(own).collect();
        for room in &rooms {
            let levels = storeys.iter().map(|s| s.floor + CUT);
            let cuts = levels.filter(|y| room.base <= *y && *y < room.top()).count();
            assert_eq!(cuts, 1, "{} is cut by {cuts} storeys", room.name);
        }
        let usable: f32 = rooms.iter().map(|r| measure(&district.structure, r).usable).sum();
        let reserved: f32 = storeys.iter().map(|s| s.account.reserved).sum();
        let rounding = usable * f32::EPSILON * 64.0;
        assert!((usable - reserved).abs() <= rounding, "{}: {usable}, {reserved}", envelope.name);
        seen += rooms.len();
    }
    let interiors = district.program.reserves.iter().filter(|r| r.purpose == Purpose::Interior);
    assert_eq!(seen, interiors.count(), "every room has a building");
}

#[test]
fn nothing_leaves_its_envelope_further_than_a_balcony() {
    let district = district();
    for envelope in &district.program.envelopes {
        let out: Vec<_> = overhangs(&district.structure, envelope, 1.35)
            .into_iter()
            .map(|o| (part_name(&district, o.part), o.reach))
            .collect();
        assert!(out.is_empty(), "{}: {out:#?}", envelope.name);
    }
}

#[test]
fn entrances_are_reachable_and_wide_enough() {
    let district = district();
    let District { map, structure, program, .. } = &district;
    let start = district.spawn().surface;
    let faults: Vec<_> = program
        .entrances
        .iter()
        .filter_map(|e| Some((&e.name, entrance_fault(structure, map, e, start, BODY.step)?)))
        .collect();
    assert!(faults.is_empty(), "{faults:#?}");
    let doors = private(&district);
    for portal in map.portals() {
        let small = doors.contains(&portal.a) || doors.contains(&portal.b);
        let required = if small { PRIVATE } else { PUBLIC };
        let found = clear_opening(structure, portal, required.height, BODY.step);
        let names = [portal.a, portal.b].map(|id| &map.surface(id).unwrap().name);
        // Less than a millimeter is rounding.
        assert!(found.width >= required.width - 1e-3, "{names:?}: {found:?}");
    }
}

#[test]
fn windows_light_the_room_they_belong_to() {
    let district = district();
    let District { map, structure, spaces, program, .. } = &district;
    let faults: Vec<_> = program
        .windows
        .iter()
        .filter_map(|w| {
            let fault = window_fault(structure, map, spaces, &program.reserves, w)?;
            Some(format!("{}: {fault:?}", w.name))
        })
        .collect();
    assert!(faults.is_empty(), "{} faults: {faults:#?}", faults.len());
}

#[test]
fn stairs_follow_the_reference_flight() {
    let district = district();
    let rule = StairRule { landing: 2.0, ..STAIRS };
    let found = flights(&district.structure, &district.map, &rule);
    for flight in &found {
        println!("{flight:?}");
    }
    let faults = stair_faults(&found, &rule);
    assert!(faults.is_empty(), "{faults:#?}");
    let reference = found.iter().find(|f| f.name == "residence/first/0/up").unwrap();
    assert_eq!(reference.risers, 10);
    assert!((reference.rise - 1.7).abs() < 1e-3 && (reference.tread - 0.3).abs() < 1e-3);
}

#[test]
fn every_floor_is_at_least_as_high_as_its_door() {
    let district = district();
    let doors = private(&district);
    for surface in district.map.surfaces() {
        let least = if doors.contains(&surface.id) { PRIVATE.height } else { PUBLIC.height };
        let found = headroom(&district.structure, &district.map, surface, BODY.step, STAIRS.edging);
        assert!(found >= least - 1e-3, "{}: {found}", surface.name);
    }
}

/// Parts over an open floor that reach farther in than eaves or the edge of a deck.
fn eaves_beyond<'a>(district: &'a District, floor: &Surface, width: f32) -> Vec<&'a str> {
    let middle = floor.boundary.offset(-width).unwrap();
    let over = |part: &&Part| {
        let solid = ConvexSolid::from(&part.shape).within(&middle);
        solid.and_then(|s| s.clip(floor.plane().raised(BODY.step))).is_some()
    };
    district.structure.parts().filter(over).map(|p| p.name.as_str()).collect()
}

#[test]
fn nothing_hangs_below_the_declared_height() {
    let district = district();
    for space in district.spaces.iter() {
        for id in &space.floors {
            let floor = district.map.surface(*id).unwrap();
            if space.height.is_infinite() {
                let over = eaves_beyond(&district, floor, 0.35);
                assert!(over.is_empty(), "{} is not open to the sky: {over:?}", floor.name);
                continue;
            }
            let found =
                headroom(&district.structure, &district.map, floor, BODY.step, STAIRS.edging);
            assert!(found >= space.height - 0.02, "{} on {}: {found}", space.name, floor.name);
        }
    }
}

/// Upper street, courtyard, and lower street, in the order of the intended walk.
const ASCENT: [&str; 19] = [
    "low/east",
    "low/narrow",
    "low/street",
    "residence/porch",
    "residence/hall",
    "residence/corridor",
    "residence/first/0",
    "residence/first/0/half",
    "residence/first/1",
    "residence/first/2",
    "residence/first/3",
    "residence/wash-house",
    "residence/second/3",
    "residence/second/4",
    "residence/second/5",
    "high/forecourt",
    "high/passage",
    "high/south",
    "high/belvedere",
];

#[test]
fn one_walk_leads_from_the_lower_street_to_the_upper_one_and_back() {
    let district = district();
    let mut explorer = Explorer::on(&district, ASCENT[0]);
    let low = explorer.elevation();
    explorer.follow(&ASCENT[1..]);
    assert!(explorer.elevation() - low >= 15.0, "{}", explorer.elevation());
    // Back down through the works, then through the courtyard to the starting point.
    explorer.follow(&["works/catwalk", "works/gantry", "works/floor", "low/under"]);
    explorer.follow(&["low/passage", "court/terrace", "court/floor", "court/terrace"]);
    explorer.follow(&["residence/rear", "residence/hall", "low/street", "low/east"]);
    let mut back = ASCENT;
    explorer.follow(&back[1..]);
    back.reverse();
    explorer.follow(&back);
    assert_eq!(explorer.elevation(), low);
}

#[test]
fn every_link_can_be_walked_both_ways() {
    let district = district();
    for portal in district.map.portals() {
        for (from, to) in [(portal.a, portal.b), (portal.b, portal.a)] {
            let name = |id| district.map.surface(id).unwrap().name.as_str();
            let mut explorer = Explorer::on(&district, name(from));
            explorer.travel(to, |p| p.id == portal.id);
            assert_eq!(explorer.visited, [from, to], "{} to {}", name(from), name(to));
        }
    }
}

/// Neither way up depends on the other.
#[test]
fn both_streets_stay_joined_when_the_upper_door_is_closed() {
    let mut district = district();
    let [low, high] = [ASCENT[0], "high/forecourt"].map(SurfaceId::from_name);
    let length = |d: &District| shortest_route(&d.map, low, high, |_| true).unwrap().length;
    let through = length(&district);
    let gate = PassageId::from_name(district.closable().0);
    district.map.set_access(gate, Access::Closed, &[], BODY.radius).unwrap();
    let around = length(&district);
    println!("{through:.0} m through the residence, {around:.0} m through the works");
    let all = reachable(&district.map, low, |_| true);
    assert_eq!(all.len(), district.map.surfaces().len());
}

/// The whole detour on foot. A door is only ever closed or opened from where the body stands,
/// and the body keeps that place: nothing puts it anywhere else.
#[test]
fn the_works_lead_up_and_back_on_foot_while_the_upper_door_is_closed() {
    let mut district = district();
    let [inside, outside] = ["residence/exit", "high/forecourt"].map(SurfaceId::from_name);
    let [low, works] = [ASCENT[0], "works/gantry"].map(SurfaceId::from_name);
    let gate = PassageId::from_name(district.closable().0);
    let threshold = district.map.exits(inside).find(|p| p.other(inside) == outside).unwrap().id;
    let turn = |district: &mut District, access: Access, footing: Footing| {
        assert_eq!(district.map.set_access(gate, access, &[footing], BODY.radius), Ok(true));
    };
    // Leans on the door at several angles and with steps of any length, then steps back.
    let lean = |explorer: &mut Explorer, touching: SurfaceId| {
        let side = explorer.footing.surface;
        let door = explorer.district.map.portals().iter().find(|p| p.id == threshold).unwrap();
        for turn in -4..=4 {
            for length in [0.07, 0.6, 1.7] {
                let heading = door.middle().xz() - explorer.footing.position.xz();
                let heading = Vec2::from_angle(turn as f32 * 0.2).rotate(heading.normalize());
                explorer.push(heading * length);
                // A long step could pass a narrow floor unseen, so the floor itself counts.
                let floor = explorer.footing.surface;
                assert!([side, touching].contains(&floor), "went through the closed door");
            }
        }
        assert!(explorer.visited.contains(&touching), "never reached the door");
        explorer.travel(side, |_| true);
    };

    let start = Explorer::on(&district, ASCENT[0]).footing;
    turn(&mut district, Access::Closed, start);

    // Through the residence, up to the closed door, and all the way down again.
    let mut explorer = Explorer::resume(&district, start);
    explorer.follow(&ASCENT[1..15]);
    lean(&mut explorer, inside);
    explorer.follow(&["residence/second/3", "residence/first/0", ASCENT[0]]);

    // The way that is left leads through the works.
    let route = shortest_route(&district.map, low, outside, |_| true).unwrap();
    assert!(route.surfaces.contains(&works) && !route.surfaces.contains(&inside));
    explorer.travel(outside, |_| true);
    assert!(explorer.visited.contains(&works));
    assert!(explorer.elevation() >= 15.0, "{}", explorer.elevation());
    let door = district.map.surface(inside).unwrap().center();
    explorer.walk_to(door.x - 1.0, door.z);
    lean(&mut explorer, outside);
    explorer.visited.clear();
    explorer.travel(low, |_| true);
    assert!(explorer.visited.contains(&works) && !explorer.visited.contains(&inside));
    assert!(!explorer.crossed(inside, outside));

    let footing = explorer.footing;
    turn(&mut district, Access::Open, footing);
    let mut explorer = Explorer::resume(&district, footing);
    explorer.travel(outside, |_| true);
    assert!(explorer.crossed(inside, outside), "the residence is the short way again");
    assert!(!explorer.visited.contains(&works));
    explorer.travel(low, |_| true);
}

/// A closed door is part of what a rebuild has to bring back.
#[test]
fn a_door_stays_closed_through_a_rebuild() {
    let mut before = district();
    let gate = PassageId::from_name(before.closable().0);
    before.map.set_access(gate, Access::Closed, &[], BODY.radius).unwrap();
    let mut after = district();
    let forgotten = drifts(&before.map, &after.map, 0.0);
    assert_eq!(forgotten, [Drift::Access(gate, Some(Access::Open))]);
    after.map.adopt_access(&before.map);
    let found = drifts(&before.map, &after.map, 0.0);
    let found: Vec<_> = found.iter().map(|d| d.describe(&before.map, &after.map)).collect();
    assert!(found.is_empty(), "{found:?}");

    let mut explorer = Explorer::on(&after, "residence/exit");
    for _ in 0..40 {
        explorer.push(Vec2::new(-0.2, 0.0));
    }
    assert_eq!(explorer.surface(), "residence/exit");
}

#[test]
fn a_rebuild_changes_nothing() {
    let (a, b) = (district(), district());
    assert!(a.structure.parts().eq(b.structure.parts()));
    assert_eq!(drifts(&a.map, &b.map, 0.0), []);
    assert_eq!(a.map.surfaces(), b.map.surfaces());
    assert_eq!(a.program.reserves, b.program.reserves);
}

/// Pushes the body against every edge in every direction, with steps far longer than a frame.
#[test]
fn no_push_escapes_the_walkways_or_enters_a_solid() {
    let district = district();
    let District { map, structure, .. } = &district;
    for surface in map.surfaces() {
        for direction in 0..16 {
            let heading = Vec2::from_angle(direction as f32 * std::f32::consts::TAU / 16.0);
            let mut explorer = Explorer::on(&district, &surface.name);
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

/// Every open edge of a floor is closed by something that a person can see.
#[test]
fn no_edge_stops_the_explorer_without_a_reason() {
    let district = district();
    let District { map, structure, .. } = &district;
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
    assert!(bare.is_empty(), "{} bare edges: {bare:#?}", bare.len());
}
