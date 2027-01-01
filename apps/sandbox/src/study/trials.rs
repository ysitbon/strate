//! The scenarios that ADR-0004 asks for, played frame by frame in the whole application.
//!
//! The streets here are made for one question each. The districts come after, as they are.

use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;

use bevy::prelude::*;
use bevy::time::TimeUpdateStrategy;
use district_demo::{District, Layout};
use strate_core::geometry::{Bounds, ConvexPolygon, OrientedBox};
use strate_core::space::Spaces;
use strate_core::structure::{Era, Part, Role, Structure};
use strate_core::surface::{Surface, WalkPlan};

use crate::LogicalWorld;
use crate::azimuth::{Azimuth, ORIGINAL};
use crate::explorer::{Autopilot, Intent};
use crate::headless::{app_in, camera_view, footing, hold, place};
use crate::occlusion::{Masking, OcclusionSettings};
use crate::projection::Section;
use crate::reveal::Slot;
use crate::route::Route;
use crate::study::blocks::Blocks;
use crate::study::section::Fate;
use crate::study::system::Study;
use crate::study::watch::Stuck;
use crate::verdict::Masses;
use crate::zoom::Zoom;

const TRIAL: [Masking; 2] = [Masking::Removal, Masking::Cone];
const STOREY: f32 = 3.2;
/// Height of a street of its own. Slabs of the world below do not matter there.
const STREET: f32 = 0.0;

fn solid(name: &str, role: Role, min: [f32; 3], max: [f32; 3]) -> Part {
    let shape = OrientedBox::from_bounds(Bounds { min: min.into(), max: max.into() });
    let owner = name.split('/').next().unwrap_or(name);
    Part::new(name, owner, Era(0), role, shape)
}

fn block(name: &str, min: [f32; 2], max: [f32; 2], height: f32) -> Part {
    let [low, high] = [[min[0], -0.5, min[1]], [max[0], height, max[1]]];
    solid(&format!("{name}/body"), Role::Volume, low, high)
}

/// A street four meters wide along z, and the camera on the side of positive x and z.
fn town(masking: Masking, blocks: impl IntoIterator<Item = Part>) -> App {
    let mut plan = WalkPlan::default();
    let street = ConvexPolygon::rect(Vec2::new(0.0, -30.0), Vec2::new(4.0, 30.0));
    plan.add(Surface::flat("street", street, STREET));
    let map = plan.build().unwrap();
    let mut paving = solid("walkways/street", Role::Deck, [0.0, -0.5, -30.0], [4.0, STREET, 30.0]);
    paving.surface = map.surface_named("street").map(|s| s.id);
    let bed = solid("ground/bed", Role::Foundation, [-60.0, -3.0, -60.0], [60.0, -0.5, 60.0]);
    let structure = Structure::new([bed, paving].into_iter().chain(blocks)).unwrap();
    let mut app = app_in(Layout::Reference, masking);
    {
        let mut world = app.world_mut().resource_mut::<LogicalWorld>();
        let district: &mut District = &mut world.0;
        district.spaces = Spaces::new(&map, []).unwrap();
        (district.map, district.structure) = (map, structure);
    }
    place(&mut app, "street", 2.0, 0.0);
    app
}

fn run(app: &mut App, frames: u32) {
    (0..frames).for_each(|_| app.update());
}

fn walk(app: &mut App, direction: Vec2, frames: u32) {
    app.insert_resource(Autopilot);
    *app.world_mut().resource_mut::<Intent>() = Intent { direction, slow: false };
    run(app, frames);
    *app.world_mut().resource_mut::<Intent>() = Intent::default();
}

fn study(app: &App) -> &Study {
    app.world().resource::<Study>()
}

fn names(app: &App, ids: impl Iterator<Item = usize>) -> BTreeSet<String> {
    let blocks = app.world().resource::<Blocks>();
    ids.map(|id| blocks.get(id).name.clone()).collect()
}

fn blockers(app: &App) -> BTreeSet<String> {
    names(app, study(app).watch().blockers())
}

fn far(app: &App) -> BTreeSet<String> {
    names(app, study(app).watch().far())
}

fn set<const N: usize>(of: [&str; N]) -> BTreeSet<String> {
    of.into_iter().map(Into::into).collect()
}

/// Every part whose sections are not all whole, by name.
fn altered(app: &mut App) -> BTreeSet<String> {
    let mut query = app.world_mut().query::<(&Section, &Slot)>();
    let ids: Vec<_> = query
        .iter(app.world())
        .filter(|(_, s)| **s != Slot::default())
        .map(|(s, _)| s.part)
        .collect();
    let structure = &app.world().resource::<LogicalWorld>().0.structure;
    ids.iter().filter_map(|id| structure.part(*id)).map(|p| p.name.clone()).collect()
}

fn turn(app: &mut App, degrees: f32) {
    let next = app.world().resource::<Azimuth>().at(degrees);
    app.insert_resource(next);
    app.update();
}

fn zoom(app: &mut App, offset: f32) {
    let next = app.world().resource::<Zoom>().at(offset);
    app.insert_resource(next);
    app.update();
}

fn switch(app: &mut App, masking: Masking) {
    app.insert_resource(OcclusionSettings::starting_with(masking));
    app.update();
}

#[test]
fn a_low_wall_only_hides_the_figure() {
    for masking in TRIAL {
        // It hides the figure behind it and leaves the street readable.
        let mut app = town(masking, [block("wall", [4.0, -6.0], [4.3, 6.0], 2.4)]);
        place(&mut app, "street", 3.6, 0.0);
        run(&mut app, 60);
        let [figure, ground] = study(&app).watch().loss;
        assert!(figure > 0.6 && ground < 0.6, "{figure} {ground}");
        walk(&mut app, Vec2::Y, 60);
        assert!(!study(&app).watch().is_severe());
        assert_eq!(altered(&mut app), set([]), "{masking:?}");
        let [left, _] = study(&app).outcome().after;
        // Treatment A leaves it to the silhouette. The cone goes through the wall.
        assert_eq!(left == 0.0, masking == Masking::Cone, "{masking:?} {left}");
    }
}

#[test]
fn an_alley_is_severe_from_three_to_twenty_storeys() {
    for storeys in [3, 4, 10, 20] {
        let height = storeys as f32 * STOREY;
        let street = || {
            [
                block("tower", [4.3, -12.0], [14.0, 12.0], height),
                block("rear", [-12.0, -12.0], [-0.3, 12.0], height),
            ]
        };
        for masking in TRIAL {
            let mut app = town(masking, street());
            run(&mut app, 60);
            let case = format!("{storeys} storeys, {masking:?}");
            assert!(study(&app).watch().is_severe(), "{case}");
            assert_eq!(blockers(&app), set(["tower"]), "{case}");
            assert_eq!(far(&app), set([]), "{case}");
            let gone = altered(&mut app);
            let after = study(&app).outcome().after;
            match masking {
                Masking::Removal => {
                    assert_eq!(gone, set(["tower/body"]), "{case}");
                    assert!(after[0] == 0.0 && after[1] < 0.1, "{case}: {after:?}");
                }
                _ => assert_eq!(gone, set([]), "{case}: the cone removes nothing"),
            }
            assert_eq!(after[0], 0.0, "{case}");
        }
    }
}

#[test]
fn a_tower_beside_the_view_or_behind_the_figure_changes_nothing() {
    for masking in TRIAL {
        let mut app = town(
            masking,
            [
                block("rear", [-9.0, -9.0], [-0.3, 9.0], 64.0),
                block("beside", [4.3, -30.0], [14.0, -8.0], 64.0),
            ],
        );
        run(&mut app, 60);
        assert!(!study(&app).watch().is_severe());
        assert_eq!(altered(&mut app), set([]), "{masking:?}");
    }
}

#[test]
fn stacked_blockers_leave_the_background_alone() {
    // One neighbor, one further away behind it, a rear wall two meters behind the figure, and a
    // facade that the figure hides from nobody.
    let street = || {
        [
            block("near", [4.3, -14.0], [9.0, 14.0], 9.6),
            block("second", [13.0, -14.0], [20.0, 22.0], 25.0),
            block("rear", [-6.0, -14.0], [-0.3, 14.0], 12.8),
            block("facade", [-20.0, -14.0], [-10.0, 14.0], 20.0),
        ]
    };
    let mut seen = Vec::new();
    for masking in TRIAL {
        let mut app = town(masking, street());
        run(&mut app, 90);
        assert_eq!((blockers(&app), far(&app)), (set(["near"]), set(["second"])), "{masking:?}");
        let gone = altered(&mut app);
        let expected = match masking {
            Masking::Removal => set(["near/body", "second/body"]),
            _ => set([]),
        };
        assert_eq!(gone, expected, "{masking:?}");
        let masses = app.world().resource::<Masses>();
        let open = masses.structure.parts().filter(|p| study(&app).opens(p.id));
        let open: BTreeSet<String> = open.map(|p| p.name.clone()).collect();
        let all = ["facade/body", "ground/bed", "near/body", "rear/body", "second/body"];
        let cone = masking == Masking::Cone;
        assert_eq!(open, if cone { set(all) } else { set([]) }, "all but the street in use");
        // Behind the figure the cone has nothing to open: see the tests of `cone`.
        assert_eq!(study(&app).outcome().after[0], 0.0, "{masking:?}");
        // The same while walking, and once stopped again.
        walk(&mut app, Vec2::Y, 50);
        run(&mut app, 60);
        assert_eq!(altered(&mut app), expected, "{masking:?}, after a walk");
        seen.push(study(&app).watch().clone());
    }
    assert!(seen.windows(2).all(|w| w[0] == w[1]), "A and B agree on what the problem is");
}

#[test]
fn the_cone_goes_through_a_facade_however_far() {
    // A low step brings the building next to the figure. Its facade stands nine meters away.
    let street = || {
        [
            solid("mass/step", Role::Volume, [4.3, -0.5, -16.0], [12.0, 0.4, 16.0]),
            solid("mass/body", Role::Volume, [12.0, -0.5, -16.0], [15.0, 40.0, 26.0]),
        ]
    };
    for masking in TRIAL {
        let mut app = town(masking, street());
        run(&mut app, 60);
        assert_eq!(blockers(&app), set(["mass"]), "{masking:?}");
        assert_eq!(study(&app).outcome().after[0], 0.0, "{masking:?}");
    }
}

#[test]
fn a_post_that_crosses_the_figure_is_not_an_obstruction() {
    for masking in TRIAL {
        let post = solid("post/body", Role::Column, [4.2, -0.5, 3.0], [4.9, 9.0, 3.7]);
        let mut app = town(masking, [post]);
        place(&mut app, "street", 2.0, -4.0);
        for _ in 0..180 {
            walk(&mut app, Vec2::Y, 1);
            assert!(!study(&app).watch().is_severe());
        }
        assert_eq!(altered(&mut app), set([]), "{masking:?}");
    }
}

#[test]
fn a_switch_changes_neither_the_figure_nor_the_camera() {
    for layout in [Layout::Relief, Layout::Scale] {
        let mut app = app_in(layout, Masking::Hybrid);
        run(&mut app, 60);
        let pose = (footing(&mut app), camera_view(&mut app));
        let keys = [KeyCode::KeyB, KeyCode::KeyB, KeyCode::KeyB, KeyCode::KeyH];
        let shown = [Masking::Cone, Masking::Removal, Masking::Cone, Masking::Hybrid];
        for (key, masking) in keys.into_iter().zip(shown) {
            hold(&mut app, key, 1);
            assert_eq!(app.world().resource::<OcclusionSettings>().masking(), masking);
            assert_eq!((footing(&mut app), camera_view(&mut app)), pose, "{layout:?} {masking:?}");
        }
        assert!(study(&app).treatment().is_none(), "the baseline starts from a clean state");
        assert_eq!(study(&app).given_way(), 0);
    }
}

/// Follows a route of the relief and notes what happens at each frame.
fn follow(masking: Masking, from: (&str, [f32; 2]), route: &[&str]) -> Trace {
    let mut app = app_in(Layout::Relief, masking);
    place(&mut app, from.0, from.1[0], from.1[1]);
    app.insert_resource(Autopilot);
    let mut route = Route::through(app.world().resource::<LogicalWorld>(), route);
    let mut trace = Trace::default();
    while !route.is_done() {
        let feet = footing(&mut app).position;
        let direction = route.direction(feet);
        *app.world_mut().resource_mut::<Intent>() = Intent { direction, slow: false };
        app.update();
        trace.steps.push(footing(&mut app).position);
        trace.views.push(camera_view(&mut app));
        trace.states.push(study(&app).watch().clone());
        assert!(trace.steps.len() < 5000, "{route:?} never ends", route = trace.steps.last());
        if study(&app).treatment().is_some() {
            holds_together(&mut app);
        }
    }
    trace
}

#[derive(Default)]
struct Trace {
    steps: Vec<Vec3>,
    views: Vec<Transform>,
    states: Vec<crate::study::watch::Watch>,
}

/// The ground in use is whole, and nothing that shows has lost what carries it.
fn holds_together(app: &mut App) {
    let feet = footing(app);
    let study = study(app);
    let masses = app.world().resource::<Masses>();
    let blocks = app.world().resource::<Blocks>();
    for &i in blocks.furnished(feet.surface) {
        assert_eq!(study.fate(i), None, "{:?}", masses.assembly.parts()[i]);
    }
    for &i in blocks.floor(feet.surface) {
        assert!(!study.opens(masses.assembly.parts()[i]));
    }
    let gone: Vec<usize> =
        (0..masses.assembly.parts().len()).filter(|i| study.fate(*i) == Some(Fate::Gone)).collect();
    let stays = |support: usize, _| study.fate(support) != Some(Fate::Gone);
    let floating = masses.assembly.left_floating(&gone, stays);
    let floating: Vec<usize> = floating.into_iter().filter(|i| study.fate(*i).is_none()).collect();
    let name = |i: &usize| masses.structure.part(masses.assembly.parts()[*i]).unwrap().name.clone();
    assert!(floating.is_empty(), "{:?}", floating.iter().map(name).collect::<Vec<_>>());
    assert_eq!(study.overflow(), 0);
}

#[test]
fn a_walk_is_the_same_whatever_the_treatment() {
    let start = ("street/bend", [-8.4, -78.6]);
    let route = ["street/bend", "lane/gully", "passage/mouth", "passage/niche"];
    let base = follow(Masking::Hybrid, start, &route);
    let trials = TRIAL.map(|masking| follow(masking, start, &route));
    for trial in &trials {
        assert_eq!(trial.steps, base.steps);
        assert_eq!(trial.views, trials[0].views, "the camera does not depend on the treatment");
        assert_eq!(trial.states, trials[0].states, "nor does the decision");
    }
}

#[test]
fn the_exterior_stairs_of_the_relief_hold_both_ways() {
    let up = ["court/lower", "court/upper", "mill/gate", "mill/turn", "roof/north"];
    let down = ["roof/south", "service/landing", "service/alley", "street/rest"];
    std::thread::scope(|scope| {
        let walks = [&up[..], &down[..]].into_iter().flat_map(|way| {
            let back: Vec<&str> = way.iter().rev().copied().collect();
            [way.to_vec(), back]
        });
        for way in walks {
            scope.spawn(move || {
                let district = District::of(Layout::Relief);
                let center = district.map.surface_named(way[0]).unwrap().center();
                follow(Masking::Removal, (way[0], [center.x, center.z]), &way);
                follow(Masking::Cone, (way[0], [center.x, center.z]), &way);
            });
        }
    });
}

#[test]
fn a_figure_at_rest_sees_nothing_move() {
    let district = District::of(Layout::Relief);
    let floors: Vec<String> = district.map.surfaces().iter().map(|s| s.name.clone()).collect();
    std::thread::scope(|scope| {
        for (n, masking) in TRIAL.into_iter().enumerate() {
            let floors = &floors;
            scope.spawn(move || {
                let mut app = app_in(Layout::Relief, masking);
                for name in floors.iter().skip(n).step_by(3) {
                    let at = app.world().resource::<LogicalWorld>().0.map.surface_named(name);
                    let at = at.unwrap().center();
                    place(&mut app, name, at.x, at.z);
                    // A jump settles in the first frame, the floor in use included.
                    holds_together(&mut app);
                    let first = altered(&mut app);
                    assert!(study(&app).is_settled(), "{name}");
                    run(&mut app, 30);
                    assert_eq!(altered(&mut app), first, "{name}, {masking:?}");
                }
            });
        }
    });
}

#[test]
fn a_full_turn_never_takes_the_footing_away() {
    let places = [
        ("street/bend", [-8.4, -78.6]),
        ("roof/crossing", [-11.4, -84.0]),
        ("service/alley", [-13.4, -73.4]),
        ("lane/gully", [0.0, 0.0]),
    ];
    std::thread::scope(|scope| {
        for (name, at) in places {
            scope.spawn(move || {
                let mut app = app_in(Layout::Relief, Masking::Cone);
                let map = &app.world().resource::<LogicalWorld>().0.map;
                let center = map.surface_named(name).unwrap().center();
                let at = if at == [0.0, 0.0] { [center.x, center.z] } else { at };
                place(&mut app, name, at[0], at[1]);
                for offset in [-0.8, 0.0, 0.8] {
                    zoom(&mut app, offset);
                    for step in 0..120 {
                        if step == 60 {
                            switch(&mut app, Masking::Removal);
                        }
                        turn(&mut app, ORIGINAL + step as f32 * 3.0);
                        holds_together(&mut app);
                    }
                    switch(&mut app, Masking::Cone);
                }
            });
        }
    });
}

/// Rooms of the scale layout, with the level of their ceiling.
#[test]
fn a_room_opens_at_its_own_ceiling_whatever_the_camera_does() {
    let mut app = app_in(Layout::Scale, Masking::Cone);
    let rooms = [
        ("residence/hall", 6.4),
        ("residence/flat/living", 6.4),
        ("residence/corridor", 3.0),
        ("infill/shop", 3.5),
        ("works/floor", 25.0),
    ];
    for (name, ceiling) in rooms {
        let at = app.world().resource::<LogicalWorld>().0.map.surface_named(name).unwrap().center();
        place(&mut app, name, at.x, at.z);
        let cuts = |app: &App| -> BTreeMap<usize, String> {
            let masses = app.world().resource::<Masses>();
            let parts = 0..masses.assembly.parts().len();
            let cut = parts.filter_map(|i| match study(app).fate(i) {
                Some(Fate::Cut(level)) => Some((i, format!("{level:.2}"))),
                _ => None,
            });
            cut.collect()
        };
        let first = cuts(&app);
        assert!(!first.is_empty(), "{name}");
        assert!(first.values().all(|level| *level == format!("{ceiling:.2}")), "{name} {first:?}");
        for step in 0..8 {
            turn(&mut app, step as f32 * 45.0);
            zoom(&mut app, [-0.8, 0.0, 0.8][step % 3]);
            assert_eq!(cuts(&app), first, "{name}, step {step}");
            assert!(blockers(&app).is_empty(), "{name}");
            holds_together(&mut app);
        }
        zoom(&mut app, 0.0);
        turn(&mut app, ORIGINAL);
    }
    // Out in the street nothing of it remains.
    let spawn = app.world().resource::<LogicalWorld>().0.spawn();
    let map = &app.world().resource::<LogicalWorld>().0.map;
    let street = map.surface(spawn.surface).unwrap().name.clone();
    place(&mut app, &street, spawn.position.x, spawn.position.z);
    assert!(study(&app).room().is_none());
}

#[test]
fn what_is_lower_than_the_ceiling_keeps_its_height() {
    let mut app = app_in(Layout::Scale, Masking::Removal);
    let at = app.world().resource::<LogicalWorld>().0.map.surface_named("works/floor").unwrap();
    let at = at.center();
    place(&mut app, "works/floor", at.x, at.z);
    let (study, masses) = (study(&app), app.world().resource::<Masses>());
    let room = study.room().unwrap();
    let blocks = app.world().resource::<Blocks>();
    let mut low = 0;
    for &i in &blocks.get(room.wing).parts {
        let part = masses.structure.part(masses.assembly.parts()[i]).unwrap();
        if part.role == Role::Wall && part.shape.bounds().max.y < room.ceiling {
            assert_eq!(study.fate(i), None, "{}", part.name);
            low += 1;
        }
    }
    assert!(low > 0);
}

#[test]
fn a_climb_changes_storey_once_even_when_it_hesitates() {
    let mut app = app_in(Layout::Scale, Masking::Cone);
    let map = &app.world().resource::<LogicalWorld>().0.map;
    let bottom = map.surface_named("residence/hall").unwrap().center();
    place(&mut app, "residence/hall", bottom.x, bottom.z);
    app.insert_resource(Autopilot);
    let world = app.world().resource::<LogicalWorld>();
    let mut route = Route::through(world, &["residence/hall", "residence/gallery"]);
    let mut ceilings: Vec<String> = Vec::new();
    for _ in 0..4000 {
        if route.is_done() {
            break;
        }
        let direction = route.direction(footing(&mut app).position);
        *app.world_mut().resource_mut::<Intent>() = Intent { direction, slow: false };
        app.update();
        holds_together(&mut app);
        let Some(room) = study(&app).room() else { continue };
        let (ceiling, before) = (format!("{:.2}", room.ceiling), ceilings.last());
        if before != Some(&ceiling) {
            // Two steps back and two forth on the limit.
            for sign in [-1.0, 1.0, -1.0, 1.0] {
                walk(&mut app, direction * sign, 5);
                let now = study(&app).room().map(|r| format!("{:.2}", r.ceiling));
                assert_eq!(now.as_ref(), Some(&ceiling), "turning back changes nothing");
            }
            ceilings.push(ceiling);
        }
    }
    assert!(route.is_done(), "stopped at {:?}", footing(&mut app));
    assert!(ceilings.windows(2).all(|w| w[0] != w[1]) && ceilings.len() <= 4, "{ceilings:?}");
}

/// Nothing here hides a failure: what stays in the way is counted and told.
#[test]
fn what_no_treatment_resolves_is_reported() {
    let mut app = town(Masking::Removal, [block("tower", [4.3, -12.0], [14.0, 12.0], 30.0)]);
    run(&mut app, 60);
    assert_eq!(study(&app).stuck().count(), 0);
    let ground = solid("ground/cliff", Role::Volume, [4.3, -0.5, -12.0], [14.0, 30.0, 12.0]);
    let mut app = town(Masking::Removal, [ground]);
    run(&mut app, 60);
    let stuck: Vec<Stuck> = study(&app).stuck().map(|(stuck, _)| stuck).collect();
    assert_eq!(stuck, [Stuck::Ground]);
    assert!(study(&app).outcome().after[0] > 0.9);
}

#[test]
fn nothing_between_the_camera_and_the_figure_hides_it() {
    const WORKERS: usize = 4;
    let found = std::sync::Mutex::new(Vec::new());
    std::thread::scope(|scope| {
        for (layout, worker) in [Layout::Scale, Layout::Relief]
            .into_iter()
            .flat_map(|layout| (0..WORKERS).map(move |worker| (layout, worker)))
        {
            let found = &found;
            scope.spawn(move || {
                let mut app = app_in(layout, Masking::Cone);
                let map = &app.world().resource::<LogicalWorld>().0.map;
                let floors = map.surfaces().iter().skip(worker).step_by(WORKERS);
                let floors: Vec<(String, Vec3)> =
                    floors.map(|s| (s.name.clone(), s.center())).collect();
                for (name, at) in floors {
                    place(&mut app, &name, at.x, at.z);
                    for side in 0..8 {
                        turn(&mut app, ORIGINAL + side as f32 * 45.0);
                        run(&mut app, 40);
                        let [figure, _] = study(&app).outcome().after;
                        if figure > 0.2 {
                            let case = format!("{layout:?} {name} side {side}: {figure:.2}");
                            found.lock().unwrap().push(case);
                        }
                    }
                }
            });
        }
    });
    let found = found.into_inner().unwrap();
    assert!(found.is_empty(), "{} views\n{}", found.len(), found.join("\n"));
}

/// Prints what stays hidden on every floor, from eight sides and at three distances.
///
/// `cargo test --release -p strate-sandbox every_side -- --ignored --nocapture`
#[test]
#[ignore = "a survey to read, not a check"]
fn every_side_of_every_floor() {
    const SIDES: usize = 8;
    println!("| Layout | Treatment | Views | Severe | Still hidden | No side helps |");
    println!("|---|---|---|---|---|---|");
    std::thread::scope(|scope| {
        for layout in [Layout::Scale, Layout::Relief] {
            for masking in TRIAL {
                scope.spawn(move || survey(layout, masking, SIDES));
            }
        }
    });
}

fn survey(layout: Layout, masking: Masking, sides: usize) {
    let mut app = app_in(layout, masking);
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(240)));
    let map = &app.world().resource::<LogicalWorld>().0.map;
    let floors: Vec<(String, Vec3)> =
        map.surfaces().iter().map(|s| (s.name.clone(), s.center())).collect();
    let [mut views, mut severe, mut hidden, mut inside, mut shut] = [0; 5];
    let mut causes: BTreeMap<String, usize> = BTreeMap::new();
    let mut lost = Vec::new();
    for (name, at) in &floors {
        place(&mut app, name, at.x, at.z);
        for offset in [-0.8, 0.0, 0.8] {
            zoom(&mut app, offset);
            let mut blind = 0;
            for side in 0..sides {
                turn(&mut app, ORIGINAL + 360.0 * side as f32 / sides as f32);
                // Long enough for every wait and every fade.
                run(&mut app, 9);
                let (watch, outcome) = (study(&app).watch(), study(&app).outcome());
                views += 1;
                severe += usize::from(watch.is_severe());
                let still = outcome.after[0] > 0.6 && outcome.after[1] > 0.6;
                blind += usize::from(still);
                let indoors = study(&app).room().is_some();
                inside += usize::from(indoors);
                shut += usize::from(indoors && still);
                if still && !indoors {
                    let blocks = app.world().resource::<Blocks>();
                    let why: Vec<String> = study(&app)
                        .stuck()
                        .map(|(stuck, why)| match stuck {
                            Stuck::Kept(id) => format!("{} {why:?}", blocks.get(id).name),
                            other => format!("{other:?}"),
                        })
                        .collect();
                    *causes.entry(format!("{name} {why:?}")).or_default() += 1;
                }
            }
            hidden += blind;
            if blind == sides {
                lost.push(format!("{name} {offset:+.1}"));
            }
        }
    }
    let percent = |n: usize| 100.0 * n as f32 / views as f32;
    println!(
        "| {layout:?} | {masking:?} | {views} | {:.1}% | {:.1}% | {} |\n{lost:?}\nindoors {shut}/{inside}, outdoors {}/{}\n{causes:?}",
        percent(severe),
        percent(hidden),
        lost.len(),
        hidden - shut,
        views - inside,
    );
}
