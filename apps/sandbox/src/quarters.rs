//! Small quarters that the districts do not contain: buildings over streets, sloping ground,
//! stacked flights, towers of any height. They keep the rules from leaning on one place.
//!
//! What shows is found by marching along lines of sight in short steps, so that the closed form
//! in `Prism` is never its own judge.

use std::collections::BTreeSet;

use bevy::math::Vec3Swizzles;
use bevy::prelude::*;
use strate_core::geometry::{Bounds, ConvexPolygon, OrientedBox};
use strate_core::id::PartId;
use strate_core::prism::TOUCH;
use strate_core::space::{SpacePlan, Spaces};
use strate_core::structure::{Era, Part, Role, Structure};
use strate_core::surface::{Access, Footing, Surface, WalkMap, WalkPlan};

use crate::camera::{Lens, player_view};
use crate::places::{self, Place, PlaceId, Reach};
use crate::sightlines::{Decision, Lonely, Sightlines, Unit};
use crate::verdict::{Masses, VerdictSettings};

const REACH: Reach = Reach { walk: 5.0, ground: 8.0, foot: 0.8 };

struct Quarter {
    map: WalkMap,
    spaces: Spaces,
    structure: Structure,
    masses: Masses,
}

struct Seen {
    eye: Vec3,
    places: Vec<Place>,
    decision: Decision,
}

fn solid(name: &str, role: Role, min: [f32; 3], max: [f32; 3]) -> Part {
    shaped(name, role, OrientedBox::from_bounds(Bounds::new(min.into(), max.into())))
}

fn shaped(name: &str, role: Role, shape: OrientedBox) -> Part {
    Part::new(name, name.split('/').next().unwrap(), Era(0), role, shape)
}

/// The slab that a floor is the top of.
fn plate(surface: &Surface, a: Vec3, b: Vec3, width: f32) -> Part {
    let down = Vec3::Y * 0.15;
    let shape = OrientedBox::beam(a - down, b - down, width, 0.3);
    let mut part = shaped(&format!("plates/{}", surface.name), Role::Deck, shape);
    part.surface = Some(surface.id);
    part
}

fn rect(min: [f32; 2], max: [f32; 2]) -> ConvexPolygon {
    ConvexPolygon::rect(min.into(), max.into())
}

fn room(name: &str, floors: &[&str], height: f32) -> SpacePlan {
    let floors = floors.iter().map(ToString::to_string).collect();
    SpacePlan { name: name.into(), floors, height, outline: None }
}

impl Quarter {
    fn new(plan: WalkPlan, rooms: Vec<SpacePlan>, mut parts: Vec<Part>) -> Self {
        let map = plan.build().unwrap();
        let spaces = Spaces::new(&map, rooms).unwrap();
        parts.push(solid("bed", Role::Foundation, [-900.0, -4.0, -900.0], [900.0, -0.5, 900.0]));
        let structure = Structure::new(parts).unwrap();
        let masses = Masses::of(&structure, &[]);
        Self { map, spaces, structure, masses }
    }

    fn footing(&self, floor: &str, at: [f32; 2]) -> Footing {
        let floor = self.map.surface_named(floor).unwrap();
        Footing { surface: floor.id, position: floor.at(at.into()) }
    }

    fn look(&self, footing: Footing, previous: Option<&Seen>) -> Seen {
        let feet = footing.position;
        let eye = player_view(feet, Lens::P1).translation;
        let known = |id| previous.is_some_and(|p| p.places.iter().any(|place| place.id == id));
        let mut places = places::around(&self.map, &self.spaces, footing, REACH, known);
        places[0].prism.face(eye, feet, places::GIRTH);
        let lines = Sightlines {
            structure: &self.structure,
            masses: &self.masses,
            places: &places,
            eye,
            ahead: Vec3::ZERO,
            obstruction: VerdictSettings::default().obstruction,
        };
        let nothing = Decision::default();
        let previous = previous.map_or(&nothing, |p| &p.decision);
        let decision = lines.decide(&[], previous, &mut Lonely::default());
        Seen { eye, places, decision }
    }

    fn part(&self, name: &str) -> &Part {
        self.structure.part(PartId::from_name(name)).unwrap()
    }

    /// Whether a point of a part is drawn. Beyond an opened point, the line of sight goes on
    /// into the place, above the foot of the walls that touch it.
    fn draws(&self, seen: &Seen, part: &Part, point: Vec3) -> bool {
        let unit = seen.decision.homes.get(&part.id);
        let finding = unit.and_then(|unit| seen.decision.findings.get(unit));
        let Some(finding) = finding else { return true };
        let along = (point - seen.eye).normalize();
        !seen.places.iter().filter(|p| finding.opens.contains(&p.id)).any(|place| {
            let prism = &place.prism;
            let is_in = |p: Vec3| {
                let above = p.y - prism.base_at(p.xz());
                (0.0..=prism.height).contains(&above) && prism.outline().contains(p.xz(), 0.0)
            };
            let steps = (0..6000).map(|i| point + along * (i as f32 * 0.02));
            let mut inside = steps.skip_while(|p| !is_in(*p));
            let Some(first) = inside.next() else { return false };
            if first == point {
                // Inside already: only what is in front of the figure opens.
                return prism.front.xy().dot(point.xz()) + prism.front.z > 0.0;
            }
            let is_foot = first.y - prism.base_at(first.xz()) < prism.foot;
            !(is_foot && part.shape.distance(first) < TOUCH)
        })
    }

    /// The first part drawn in front of a point.
    fn blocker(&self, seen: &Seen, target: Vec3) -> Option<&str> {
        let way = seen.eye - target;
        let steps = (way.length() / 0.05) as usize;
        let line: Vec<Vec3> =
            (1..steps).map(|i| target + way * (i as f32 / steps as f32)).collect();
        let hides = |part: &&Part| {
            part.shape.meets_segment(target, seen.eye, 0.0)
                && line.iter().any(|p| part.shape.distance(*p) == 0.0 && self.draws(seen, part, *p))
        };
        self.structure.parts().find(hides).map(|part| part.name.as_str())
    }

    fn assert_figure(&self, seen: &Seen, feet: Vec3) {
        for up in [0.3, 0.9, 1.3] {
            let hidden = self.blocker(seen, feet + Vec3::Y * up);
            assert_eq!(hidden, None, "in front of the figure at {feet}, {up} m up");
        }
    }

    /// Share of the points of a place in sight.
    fn readable(&self, seen: &Seen, id: PlaceId) -> f32 {
        let place = seen.places.iter().find(|p| p.id == id).unwrap();
        let clear = place.samples.iter().filter(|p| self.blocker(seen, **p).is_none()).count();
        clear as f32 / place.samples.len() as f32
    }
}

fn opens(seen: &Seen, part: &Part) -> bool {
    let unit = seen.decision.homes.get(&part.id);
    unit.is_some_and(|u| seen.decision.findings.get(u).is_some_and(|f| !f.opens.is_empty()))
}

/// A room, and in front of it a tower of any height, seen at any angle.
fn tower(height: f32, extra: Vec<Part>) -> Quarter {
    let mut plan = WalkPlan::default();
    plan.add(Surface::flat("hall", rect([0.0, 0.0], [10.0, 8.0]), 0.0));
    let turned =
        OrientedBox::upright(Vec2::new(17.0, 16.0), Vec2::new(9.0, 6.0), -0.5, height, 0.5);
    let mut parts = vec![
        solid("house/south", Role::Wall, [0.0, -0.5, 8.0], [10.0, 5.0, 8.3]),
        solid("house/east", Role::Wall, [10.0, -0.5, 0.0], [10.3, 5.0, 8.3]),
        solid("house/north", Role::Wall, [0.0, -0.5, -0.3], [10.0, 5.0, 0.0]),
        solid("house/roof", Role::Slab, [-0.3, 5.0, -0.3], [10.3, 5.4, 8.3]),
        solid("house/attic", Role::Volume, [0.0, 5.4, 0.0], [10.0, 16.0, 8.0]),
        shaped("tower/body", Role::Volume, turned),
        solid("rear/body", Role::Volume, [-20.0, -0.5, -20.0], [-6.0, 40.0, -8.0]),
    ];
    parts.extend(extra);
    Quarter::new(plan, vec![room("hall", &["hall"], 5.0)], parts)
}

#[test]
fn a_tower_opens_only_where_it_hides_the_room() {
    for height in [20.0, 60.0, 400.0] {
        let quarter = tower(height, Vec::new());
        let footing = quarter.footing("hall", [5.0, 4.0]);
        let seen = quarter.look(footing, None);
        quarter.assert_figure(&seen, footing.position);
        let hall = seen.places[1].id;
        assert!(quarter.readable(&seen, hall) > 0.8, "{height}");
        // The foot and the silhouette of the tower stay, whatever its height.
        let tower = quarter.part("tower/body");
        assert!(opens(&seen, tower));
        let center = tower.shape.center.xz();
        for y in [0.5, 1.5, height - 0.5].into_iter().filter(|y| *y < 3.0 || *y > 25.0) {
            assert!(quarter.draws(&seen, tower, center.extend(y).xzy()), "{height}: at {y}");
        }
        assert!(!opens(&seen, quarter.part("rear/body")), "nothing behind is concerned");
        // Upper storeys stay above the opening: their far corner still stands against the sky.
        let attic = quarter.part("house/attic");
        assert!(quarter.draws(&seen, attic, Vec3::new(0.1, 15.9, 0.1)));
    }
}

/// The decision reads what is near the lines of sight. The rest of the city costs nothing.
#[test]
fn a_larger_city_changes_nothing_here() {
    let far = (0..500).map(|i| {
        let at = Vec2::from_angle(i as f32 * 2.4) * (150.0 + i as f32);
        let shape = OrientedBox::upright(at, Vec2::splat(12.0), -0.5, 90.0, i as f32);
        shaped(&format!("far-{i}/body"), Role::Volume, shape)
    });
    let (small, large) = (tower(60.0, Vec::new()), tower(60.0, far.collect()));
    let look = |q: &Quarter| q.look(q.footing("hall", [5.0, 4.0]), None).decision;
    assert_eq!(look(&small), look(&large));
}

#[test]
fn the_order_of_parts_changes_nothing() {
    let extra = |reverse: bool| {
        let mut posts: Vec<Part> = (0..8)
            .map(|i| {
                let x = 11.5 + i as f32 * 0.9;
                solid(&format!("posts/{i}"), Role::Column, [x, -0.5, 9.0], [x + 0.3, 9.0, 9.3])
            })
            .collect();
        if reverse {
            posts.reverse();
        }
        posts
    };
    let look = |q: Quarter| q.look(q.footing("hall", [5.0, 4.0]), None).decision;
    assert_eq!(look(tower(30.0, extra(false))), look(tower(30.0, extra(true))));
}

/// Stepping to and fro where a mass starts to matter changes the picture once at most.
#[test]
fn hesitating_settles() {
    let quarter = tower(30.0, Vec::new());
    let mut last: Option<(Seen, BTreeSet<Unit>)> = None;
    let mut changes = 0;
    for step in 0..40 {
        let x = 5.0 + if step % 2 == 0 { 0.0 } else { 0.25 };
        let seen = quarter.look(quarter.footing("hall", [x, 4.0]), last.as_ref().map(|l| &l.0));
        let open: BTreeSet<Unit> = seen.decision.openings().map(|(unit, _)| *unit).collect();
        changes += usize::from(last.as_ref().is_some_and(|(_, before)| *before != open));
        last = Some((seen, open));
    }
    assert!(changes <= 1, "{changes}");
}

/// A street that runs below a building on piers.
#[test]
fn a_building_over_a_street_stays_above_it() {
    let mut plan = WalkPlan::default();
    plan.add(Surface::flat("street", rect([-30.0, 0.0], [30.0, 8.0]), 0.0));
    let mut parts = vec![solid("over/body", Role::Volume, [-10.0, 6.0, -6.0], [10.0, 45.0, 14.0])];
    for (i, x) in [-9.0, 0.0, 8.0].into_iter().enumerate() {
        for (side, z) in [("near", 9.0), ("far", -3.0)] {
            let name = format!("over/pier/{side}/{i}");
            parts.push(solid(&name, Role::Column, [x, -0.5, z], [x + 1.5, 6.0, z + 1.5]));
        }
    }
    let quarter = Quarter::new(plan, Vec::new(), parts);
    let mut previous = None;
    for step in 0..60 {
        let footing = quarter.footing("street", [-15.0 + step as f32 * 0.5, 4.0]);
        let seen = quarter.look(footing, previous.as_ref());
        quarter.assert_figure(&seen, footing.position);
        assert!(quarter.readable(&seen, seen.places[1].id) > 0.75, "at {}", footing.position);
        let body = quarter.part("over/body");
        for corner in [Vec3::new(-9.9, 44.9, -5.9), Vec3::new(9.9, 44.9, 13.9)] {
            assert!(quarter.draws(&seen, body, corner), "its top still closes the view");
        }
        previous = Some(seen);
    }
}

/// Ground that climbs across the picture, with houses at levels of their own.
#[test]
fn a_sloping_street_shows_along_its_slope() {
    let (low, high) = (Vec3::new(-25.0, 0.0, 4.0), Vec3::new(25.0, 7.5, 4.0));
    let mut plan = WalkPlan::default();
    let street = plan.add(Surface::ramp("street", low, high, 8.0)).clone();
    let mut parts = vec![plate(&street, low, high, 8.0)];
    for i in 0..6 {
        let x = -24.0 + i as f32 * 8.0;
        let top = 9.0 + i as f32 * 1.7 + if i % 2 == 0 { 3.0 } else { 0.0 };
        parts.push(solid(
            &format!("row-{i}/body"),
            Role::Volume,
            [x, -0.5, 8.3],
            [x + 7.0, top, 18.0],
        ));
    }
    let quarter = Quarter::new(plan, Vec::new(), parts);
    for x in [-18.0, -5.0, 3.0, 17.0] {
        let footing = quarter.footing("street", [x, 4.0]);
        let seen = quarter.look(footing, None);
        quarter.assert_figure(&seen, footing.position);
        assert!(quarter.readable(&seen, seen.places[1].id) > 0.8, "at {x}");
        for i in 0..6 {
            let house = quarter.part(&format!("row-{i}/body"));
            let Bounds { min, max } = house.shape.bounds();
            assert!(quarter.draws(&seen, house, Vec3::new(min.x, 0.1, max.z)), "its foot");
        }
    }
}

/// Four flights that turn above each other, under a deck.
fn stairs() -> (Quarter, Vec<(String, [Vec2; 2])>) {
    let mut plan = WalkPlan::default();
    let mut parts = Vec::new();
    let mut route = Vec::new();
    let (rise, run) = (2.4, 4.0);
    let mut before: Option<String> = None;
    for i in 0..4 {
        let (near, y) = (i % 2 == 0, i as f32 * rise);
        // Up toward the far side on the left, back toward the camera on the right.
        let x = if near { 0.0 } else { 2.2 };
        let (from, to) = if near { (run, 0.0) } else { (0.0, run) };
        let (a, b) = (Vec3::new(x, y, from), Vec3::new(x, y + rise, to));
        let flight = plan.add(Surface::ramp(format!("flight/{i}"), a, b, 2.0)).clone();
        parts.push(plate(&flight, a, b, 2.0));
        if let Some(before) = &before {
            plan.link(before, &flight.name);
        }
        route.push((flight.name.clone(), [a.xz(), b.xz()]));
        let z = if near { [-2.0, 0.0] } else { [run, run + 2.0] };
        let top = y + rise;
        let landing = Surface::flat(format!("landing/{i}"), rect([-1.0, z[0]], [3.2, z[1]]), top);
        let landing = plan.add(landing).clone();
        plan.link(&flight.name, &landing.name);
        let middle = (z[0] + z[1]) * 0.5;
        let (a, b) = (Vec3::new(-1.0, top, middle), Vec3::new(3.2, top, middle));
        parts.push(plate(&landing, a, b, 2.0));
        let turn = [Vec2::new(x, middle), Vec2::new(2.2 - x, middle)];
        route.push((landing.name.clone(), turn));
        before = Some(landing.name);
    }
    parts.push(solid("deck/slab", Role::Slab, [-8.0, 14.0, -8.0], [12.0, 14.6, 12.0]));
    parts.push(solid("shaft/east", Role::Wall, [3.3, -0.5, -2.0], [3.6, 14.0, 6.0]));
    parts.push(solid("shaft/north", Role::Wall, [-1.0, -0.5, -2.3], [3.3, 14.0, -2.0]));
    (Quarter::new(plan, Vec::new(), parts), route)
}

#[test]
fn climbing_stacked_flights_keeps_the_way_in_sight() {
    let (quarter, route) = stairs();
    let mut previous: Option<Seen> = None;
    for (leg, (floor, [from, to])) in route.iter().enumerate() {
        for step in 0..=12 {
            let at = from.lerp(*to, 0.03 + 0.94 * step as f32 / 12.0);
            let footing = quarter.footing(floor, at.to_array());
            let seen = quarter.look(footing, previous.as_ref());
            quarter.assert_figure(&seen, footing.position);
            assert!(
                quarter.readable(&seen, PlaceId::Floor(footing.surface)) > 0.5,
                "{floor} {step}"
            );
            // The flight in use, the last landing and the next one are never taken apart.
            let near = leg.saturating_sub(1)..(leg + 2).min(route.len());
            for (name, _) in &route[near] {
                let part = quarter.part(&format!("plates/{name}"));
                let unit = seen.decision.homes.get(&part.id);
                let opens = unit.and_then(|u| seen.decision.findings.get(u)).map(|f| &f.opens);
                let for_a_place = |o: &BTreeSet<PlaceId>| o.iter().any(|id| *id != PlaceId::Body);
                assert!(!opens.is_some_and(for_a_place), "{name} from {floor}");
            }
            let north = quarter.part("shaft/north");
            for (x, y) in [(-0.8, 1.0), (1.0, 5.0), (3.0, 9.0), (1.0, 13.8)] {
                let stays = quarter.draws(&seen, north, Vec3::new(x, y, -2.0));
                assert!(stays, "the far wall still closes the stair");
            }
            previous = Some(seen);
        }
    }
}

/// A beam below a roof would hang in the air once the roof has opened. A lone column stays
/// whole beside the figure and opens only where it hides it.
#[test]
fn nothing_hangs_in_an_opening() {
    let column = |name: &str, [x, z]: [f32; 2]| {
        solid(name, Role::Column, [x, -0.5, z], [x + 1.0, 30.0, z + 1.0])
    };
    let quarter = tower(
        3.0,
        vec![
            solid("house/beam", Role::Beam, [0.0, 4.6, 6.0], [10.0, 5.0, 6.4]),
            solid("house/girder", Role::Beam, [0.0, 7.0, 8.4], [10.0, 7.4, 8.8]),
            column("mast/beside", [13.0, 8.5]),
            column("mast/before", [14.5, 13.5]),
        ],
    );
    let seen = quarter.look(quarter.footing("hall", [5.0, 4.0]), None);
    for name in ["house/beam", "house/girder", "mast/before"] {
        assert!(opens(&seen, quarter.part(name)), "{name}");
    }
    let beside = quarter.part("mast/beside");
    assert!(seen.decision.findings.contains_key(&Unit::Post(beside.id)), "it crosses the view");
    assert!(!opens(&seen, beside));
}

/// Two rooms with a gate between them, and a mass that hides only the second.
#[test]
fn a_closed_gate_reveals_nothing_beyond_it() {
    let mut plan = WalkPlan::default();
    plan.add(Surface::flat("first", rect([0.0, 0.0], [6.0, 6.0]), 0.0));
    plan.add(Surface::flat("second", rect([-9.0, 0.0], [0.0, 6.0]), 0.0));
    plan.link("first", "second");
    plan.passage("gate", &[("first", "second")], &[]);
    let rooms = vec![room("first", &["first"], 4.0), room("second", &["second"], 4.0)];
    let parts = vec![solid("vault/body", Role::Volume, [-9.0, -0.5, 6.3], [-3.0, 7.0, 9.0])];
    let mut quarter = Quarter::new(plan, rooms, parts);
    let footing = quarter.footing("first", [1.5, 3.0]);
    let vault = |q: &Quarter| opens(&q.look(footing, None), q.part("vault/body"));
    assert!(vault(&quarter), "the next room is part of the way on");
    let gate = quarter.map.passages()[0].id;
    quarter.map.set_access(gate, Access::Closed, &[footing], 0.3).unwrap();
    assert!(!vault(&quarter));
    assert_eq!(quarter.look(footing, None).places.len(), 2, "the figure and this room");
}

/// A deck that crosses above a lane, with the ground of the lane going on behind it.
#[test]
fn a_bridge_opens_over_the_lane_and_keeps_its_ends() {
    let mut plan = WalkPlan::default();
    plan.add(Surface::flat("lane", rect([-20.0, 0.0], [20.0, 7.0]), 0.0));
    let deck = plan.add(Surface::flat("deck", rect([3.0, -25.0], [8.0, 35.0]), 7.0)).clone();
    let ends = [Vec3::new(5.5, 7.0, -25.0), Vec3::new(5.5, 7.0, 35.0)];
    let quarter = Quarter::new(plan, Vec::new(), vec![plate(&deck, ends[0], ends[1], 5.0)]);
    let footing = quarter.footing("lane", [-1.0, 3.5]);
    let seen = quarter.look(footing, None);
    quarter.assert_figure(&seen, footing.position);
    let bridge = quarter.part("plates/deck");
    assert!(opens(&seen, bridge));
    for z in [-24.0, -10.0, 25.0, 34.0] {
        assert!(quarter.draws(&seen, bridge, Vec3::new(5.5, 6.9, z)), "still a bridge at {z}");
    }
    // Once on it, it is ground.
    let on = quarter.footing("deck", [5.5, 10.0]);
    let seen = quarter.look(on, Some(&seen));
    let unit = seen.decision.homes.get(&bridge.id);
    assert!(unit.is_none_or(|u| *u == Unit::Floor(deck.id)) && !opens(&seen, bridge));
}

/// A gallery above the far end of a hall. It hides none of the ground, only the doorway below.
/// The same gallery over a plain wall hides nothing that a person needs.
#[test]
fn a_gallery_opens_when_it_hides_the_way_out() {
    for has_door in [true, false] {
        let mut plan = WalkPlan::default();
        plan.add(Surface::flat("hall", rect([0.0, 0.0], [6.0, 8.0]), 0.0));
        plan.add(Surface::flat("beyond", rect([1.0, -30.0], [5.0, 0.0]), 0.0));
        if has_door {
            plan.link("hall", "beyond");
        }
        let parts = vec![solid("gallery/parapet", Role::Trim, [-2.0, 2.2, 2.4], [9.0, 4.4, 2.7])];
        let quarter = Quarter::new(plan, vec![room("hall", &["hall"], 2.6)], parts);
        let seen = quarter.look(quarter.footing("hall", [3.0, 6.0]), None);
        let gallery = quarter.part("gallery/parapet");
        assert_eq!(opens(&seen, gallery), has_door);
        let mut shares = seen.decision.findings.values().flat_map(|f| f.hides.values());
        assert!(shares.all(|share| *share < 0.06), "the ground shows either way");
        let sees = |up: f32| quarter.blocker(&seen, Vec3::new(3.0, up, 0.0)).is_none();
        assert_eq!([0.5, 1.1].map(sees), [has_door; 2]);
    }
}

/// Two flights with a wall between them. Behind it, the figure needs it open. In front of it,
/// the wall is the back of the stair: opened, it would show what the figure has already left.
#[test]
fn a_wall_between_two_flights_opens_from_one_side_only() {
    let (mut quarter, route) = stairs();
    let mut parts: Vec<Part> = quarter.structure.parts().cloned().collect();
    parts.push(solid("divider/wall", Role::Wall, [1.0, -0.5, 0.0], [1.2, 10.0, 4.0]));
    quarter.structure = Structure::new(parts).unwrap();
    quarter.masses = Masses::of(&quarter.structure, &[]);
    let mut previous = None;
    let flights = route.iter().filter(|(name, _)| name.starts_with("flight"));
    for (i, (flight, [a, b])) in flights.enumerate() {
        for share in [0.1, 0.3, 0.5, 0.7, 0.9] {
            let footing = quarter.footing(flight, a.lerp(*b, share).to_array());
            let seen = quarter.look(footing, previous.as_ref());
            quarter.assert_figure(&seen, footing.position);
            let wall = quarter.part("divider/wall");
            let is_behind = i % 2 == 0;
            assert_eq!(opens(&seen, wall), is_behind, "{flight} at {share}");
            previous = Some(seen);
        }
    }
}
