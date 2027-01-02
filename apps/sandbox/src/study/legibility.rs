//! What has to stay readable around the figure while the cone opens the way to it.
//!
//! Each check reads the share really taken from a surface, see `audit`. Seeing one surface behind
//! another that gave way is not an opening of that surface.

use bevy::prelude::*;
use district_demo::{District, Layout};
use strate_core::geometry::ConvexPolygon;
use strate_core::space::Spaces;
use strate_core::structure::{Part, Role, Structure};
use strate_core::surface::{Surface as Floor, WalkPlan};

use crate::LogicalWorld;
use crate::azimuth::ORIGINAL;
use crate::explorer::{Autopilot, Explorer, Intent};
use crate::headless::{app_in, camera_view, footing, place};
use crate::occlusion::Masking;
use crate::route::Route;
use crate::scenes::Scene;
use crate::study::audit::{Audit, Place};
use crate::study::trials::{block, run, solid, study, switch, town, turn, walk, zoom};
use crate::verdict::Masses;

/// More than this is an opening that someone can see.
const TRACE: f32 = 0.02;

fn heading(app: &mut App, toward: Vec2) {
    let mut explorers = app.world_mut().query::<&mut Explorer>();
    explorers.single_mut(app.world_mut()).unwrap().heading = toward;
    // The camera has to move a little before anything looks again.
    run(app, 1);
}

fn settled(masking: Masking, blocks: impl IntoIterator<Item = Part>) -> App {
    let mut app = town(masking, blocks);
    heading(&mut app, Vec2::Y);
    run(&mut app, 60);
    app
}

#[test]
fn a_rear_wall_stays_whole_although_its_top_is_nearer_than_the_torso() {
    let mut app = settled(
        Masking::Cone,
        [
            block("near", [4.3, -14.0], [9.0, 14.0], 9.6),
            block("rear", [-6.0, -14.0], [-0.3, 14.0], 12.8),
        ],
    );
    let (eye, probe) = (camera_view(&mut app).translation, Vec3::new(-0.3, 1.1, 4.0));
    assert!(eye.distance(Vec3::new(18.629, 20.634, 16.629)) < 0.01, "{eye}");
    let cone = study(&app).cone().unwrap();
    assert!(cone.opening(eye, probe, 0.0) > 0.85, "the cone alone would take it");
    let audit = Audit::of(&mut app);
    assert_eq!(audit.most("rear/body"), 0.0);
    assert!(audit.most("near/body") > 0.95);
    assert_eq!(audit.hidden[0], 0.0);
}

#[test]
fn a_wall_beside_every_line_of_sight_stays_whole() {
    let beside = || block("beside", [6.0, -4.0], [7.0, -2.2], 5.0);
    for front in [false, true] {
        let near = front.then(|| block("near", [8.0, -1.0], [9.0, 14.0], 9.6));
        let mut app = settled(Masking::Cone, [beside()].into_iter().chain(near));
        let audit = Audit::of(&mut app);
        assert_eq!(audit.most("beside/body"), 0.0, "{:?}", audit.surfaces);
        assert_eq!(audit.most("near/body") > 0.95, front);
        assert_eq!(audit.hidden[0], 0.0);
    }
}

#[test]
fn every_blocker_in_a_row_opens_and_goes_on_doing_so() {
    let mut app = settled(
        Masking::Cone,
        [
            block("near", [4.3, -14.0], [6.0, 14.0], 9.6),
            block("second", [8.0, -14.0], [9.0, 14.0], 14.0),
            block("third", [11.0, -14.0], [13.0, 22.0], 25.0),
            block("rear", [-6.0, -14.0], [-0.3, 14.0], 12.8),
        ],
    );
    for _ in 0..3 {
        let audit = Audit::of(&mut app);
        for name in ["near/body", "second/body", "third/body"] {
            assert!(audit.most(name) > 0.95, "{name}");
        }
        assert_eq!(audit.most("rear/body"), 0.0);
        assert_eq!(audit.hidden[0], 0.0);
        // What it opened is no reason to close.
        walk(&mut app, Vec2::Y, 20);
        run(&mut app, 40);
    }
}

/// A tower is drawn in pieces. From inside, the next piece still shows.
#[test]
fn a_tower_around_the_camera_opens_too() {
    let mut app = settled(Masking::Cone, [block("tower", [11.0, 9.0], [33.0, 31.0], 30.0)]);
    let audit = Audit::of(&mut app);
    assert!(audit.before[0] > 0.9, "{:?}", audit.before);
    assert_eq!(audit.hidden[0], 0.0);
}

#[test]
fn nothing_opens_when_nothing_is_in_the_way() {
    let mut app = settled(
        Masking::Cone,
        [
            block("rear", [-6.0, -14.0], [-0.3, 14.0], 12.8),
            block("beside", [6.0, -9.0], [9.0, -5.0], 20.0),
            block("curb", [4.0, -14.0], [4.3, 14.0], 0.4),
        ],
    );
    let audit = Audit::of(&mut app);
    assert_eq!(audit.before[0], 0.0);
    assert!(audit.surfaces.values().all(|s| s.most == 0.0), "{:?}", audit.surfaces);
}

/// Two flights on both sides of a wall, joined by a landing where the figure stands. Low walls
/// edge the landing and the flights, and a tall wall hides everything from the camera.
fn stairwell(masking: Masking, front: bool) -> App {
    let mut plan = WalkPlan::default();
    let rect = |x: [f32; 2], z: [f32; 2]| {
        ConvexPolygon::rect(Vec2::new(x[0], z[0]), Vec2::new(x[1], z[1]))
    };
    plan.add(Floor::flat("landing", rect([0.0, 5.4], [0.0, 2.4]), 4.0));
    plan.add(Floor::ramp("up", Vec3::new(1.2, 4.0, 0.0), Vec3::new(1.2, 7.0, -5.0), 2.4));
    plan.add(Floor::ramp("down", Vec3::new(4.2, 1.0, -5.0), Vec3::new(4.2, 4.0, 0.0), 2.4));
    plan.add(Floor::flat("arrival", rect([0.0, 2.4], [-8.0, -5.0]), 7.0));
    plan.add(Floor::flat("departure", rect([3.0, 5.4], [-8.0, -5.0]), 1.0));
    for pair in [["landing", "up"], ["landing", "down"], ["up", "arrival"], ["down", "departure"]] {
        plan.link(pair[0], pair[1]);
    }
    let map = plan.build().unwrap();
    let mut parts = vec![
        solid("ground/bed", Role::Foundation, [-60.0, -3.0, -60.0], [60.0, 0.0, 60.0]),
        solid("stair/divider", Role::Wall, [2.45, 0.0, -5.0], [2.95, 6.2, 0.0]),
        solid("stair/parapet", Role::Trim, [0.0, 4.0, 2.3], [5.4, 5.0, 2.5]),
        solid("stair/post", Role::Column, [5.0, 0.0, 1.8], [5.4, 3.5, 2.2]),
        solid("rear/body", Role::Volume, [-4.0, 0.0, -9.0], [-0.2, 14.0, 3.0]),
    ];
    for name in ["landing", "up", "down", "arrival", "departure"] {
        let floor = map.surface_named(name).unwrap();
        let (low, high) = floor.elevation_range();
        let (min, max) = floor.boundary.bounds();
        let (from, to) = ([min.x, low - 0.4, min.y], [max.x, high, max.y]);
        let mut deck = solid(&format!("walkways/{name}"), Role::Deck, from, to);
        if !floor.is_flat() {
            let ends = [min.y, max.y].map(|z| floor.at(Vec2::new(floor.center().x, z)));
            let down = Vec3::Y * 0.2;
            deck.shape = strate_core::geometry::OrientedBox::beam(
                ends[0] - down,
                ends[1] - down,
                max.x - min.x,
                0.4,
            );
        }
        deck.surface = Some(floor.id);
        parts.push(deck);
    }
    if front {
        parts.push(block("front", [-1.0, 4.0], [12.0, 5.0], 12.0));
    }
    let structure = Structure::new(parts).unwrap();
    let mut app = app_in(Layout::Reference, masking);
    {
        let mut world = app.world_mut().resource_mut::<LogicalWorld>();
        let district: &mut District = &mut world.0;
        district.spaces = Spaces::new(&map, []).unwrap();
        (district.map, district.structure) = (map, structure);
    }
    place(&mut app, "landing", 1.2, 1.2);
    heading(&mut app, Vec2::NEG_Y);
    run(&mut app, 60);
    app
}

#[test]
fn a_landing_keeps_its_rail_its_flights_and_the_wall_between_them() {
    for front in [true, false] {
        let mut app = stairwell(Masking::Cone, front);
        for degrees in [0.0, -25.0, 25.0] {
            turn(&mut app, ORIGINAL + degrees);
            run(&mut app, 60);
            let audit = Audit::of(&mut app);
            assert_eq!(audit.most("front/body") > 0.95, front, "{degrees}");
            assert_eq!(audit.hidden[0], 0.0, "{degrees}");
            for name in [
                "stair/divider",
                "stair/parapet",
                "stair/post",
                "rear/body",
                "walkways/landing",
                "walkways/up",
                "walkways/down",
                "walkways/arrival",
            ] {
                assert_eq!(audit.most(name), 0.0, "{name}, front {front}, side {degrees}");
            }
        }
    }
}

/// From below, the wall between the flights really hides the figure. It opens around it, and
/// keeps its shape.
#[test]
fn a_divider_that_hides_the_figure_opens_around_it_only() {
    let mut app = stairwell(Masking::Cone, false);
    place(&mut app, "up", 1.2, -4.0);
    // The camera looks along the landing, across the wall.
    turn(&mut app, 90.0);
    run(&mut app, 60);
    let audit = Audit::of(&mut app);
    if audit.before[0] > 0.2 {
        assert!(audit.most("stair/divider") > 0.95 && audit.hidden[0] == 0.0);
    }
    place(&mut app, "down", 4.2, -4.0);
    turn(&mut app, 270.0);
    run(&mut app, 60);
    let audit = Audit::of(&mut app);
    assert!(audit.before[0] > 0.2, "the wall is in the way: {:?}", audit.before);
    assert_eq!(audit.hidden[0], 0.0);
    let taken = audit.area(|s| s.name == "stair/divider");
    assert!((0.5..9.0).contains(&taken), "{taken} square meters");
    assert_eq!(audit.most("walkways/down"), 0.0);
}

#[test]
fn a_new_footing_is_whole_at_once_with_its_rail() {
    let mut app = stairwell(Masking::Cone, true);
    for (floor, x, z) in [("down", 4.2, -4.0), ("landing", 1.2, 1.2), ("up", 1.2, -3.0)] {
        place(&mut app, floor, x, z);
        let first = Audit::of(&mut app);
        assert_eq!(first.area(|s| s.place == Place::Footing), 0.0, "{floor}");
        run(&mut app, 60);
        // The first frame after a jump already shows the result.
        let rest = Audit::of(&mut app);
        let open = |a: &Audit| -> Vec<String> {
            let open = a.surfaces.values().filter(|s| s.most > TRACE);
            open.map(|s| format!("{} {:.1}", s.name, s.open)).collect()
        };
        assert_eq!(open(&first), open(&rest), "{floor}");
    }
    for masking in [Masking::Hybrid, Masking::Removal, Masking::Cone] {
        switch(&mut app, masking);
        let first = Audit::of(&mut app);
        assert_eq!(first.area(|s| s.place == Place::Footing), 0.0, "{masking:?}");
    }
}

const MILL: [&str; 5] = ["court/lower", "court/upper", "mill/gate", "mill/turn", "roof/north"];
const SERVICE: [&str; 4] = ["roof/south", "service/landing", "service/alley", "street/rest"];

/// Follows a route and looks at every sixth frame, with a pause and a turn on each landing.
fn judge(masking: Masking, layout: Layout, way: &[&str], mut look: impl FnMut(&Audit, &str)) {
    let mut app = app_in(layout, masking);
    let world = app.world().resource::<LogicalWorld>();
    let start = world.0.map.surface_named(way[0]).unwrap().center();
    let mut route = Route::through(world, way);
    place(&mut app, way[0], start.x, start.z);
    app.insert_resource(Autopilot);
    let name = |app: &mut App| {
        let feet = footing(app);
        let floor = app.world().resource::<LogicalWorld>().0.map.surface(feet.surface);
        format!("{} {:.1}", floor.unwrap().name, feet.position)
    };
    for frame in 0..6000 {
        if route.is_done() {
            return;
        }
        let direction = route.direction(footing(&mut app).position);
        *app.world_mut().resource_mut::<Intent>() = Intent { direction, slow: false };
        app.update();
        if frame % 6 == 0 {
            let at = name(&mut app);
            look(&Audit::of(&mut app), &at);
        }
    }
    panic!("the route never ends");
}

#[test]
fn stairs_keep_what_shows_the_way_at_every_step() {
    let back = |way: &[&'static str]| way.iter().rev().copied().collect::<Vec<_>>();
    let scale = ["residence/hall", "residence/gallery"];
    let walks = [
        (Layout::Relief, MILL.to_vec()),
        (Layout::Relief, back(&MILL)),
        (Layout::Relief, SERVICE.to_vec()),
        (Layout::Relief, back(&SERVICE)),
        (Layout::Scale, scale.to_vec()),
        (Layout::Scale, back(&scale)),
    ];
    std::thread::scope(|scope| {
        for (layout, way) in walks {
            scope.spawn(move || {
                judge(Masking::Cone, layout, &way, |audit, at| {
                    for s in audit.surfaces.values().filter(|s| s.most > TRACE) {
                        assert_ne!(s.place, Place::Footing, "{at}: {} opens", s.name);
                    }
                });
            });
        }
    });
}

/// At rest, a surface only opens for what it hides.
#[test]
fn at_rest_only_what_is_in_the_way_opens() {
    let places = [
        ("mill/foot", [-8.0, -106.2]),
        ("mill/first", [-5.0, -106.2]),
        ("mill/turn", [-2.2, -106.2]),
        ("mill/second", [-2.2, -103.0]),
        ("mill/half", [-2.2, -99.9]),
        ("mill/third", [-5.4, -99.9]),
        ("roof/north", [-10.0, -98.4]),
        ("roof/crossing", [-11.2, -86.0]),
        ("service/first", [-12.4, -68.6]),
        ("service/turn", [-12.5, -65.4]),
        ("service/second", [-15.8, -65.4]),
        ("service/third", [-19.2, -67.6]),
        ("service/landing", [-19.2, -71.6]),
        ("service/alley", [-13.4, -73.4]),
        ("passage/south", [-38.9, -86.5]),
        ("street/bend", [-8.4, -79.0]),
    ];
    std::thread::scope(|scope| {
        for (floor, [x, z]) in places {
            scope.spawn(move || {
                let mut app = app_in(Layout::Relief, Masking::Cone);
                place(&mut app, floor, x, z);
                for (offset, side) in
                    [-0.8, 0.0, 0.8].into_iter().flat_map(|z| (0..8).map(move |s| (z, s)))
                {
                    zoom(&mut app, offset);
                    turn(&mut app, ORIGINAL + side as f32 * 45.0);
                    run(&mut app, 60);
                    let audit = Audit::of(&mut app);
                    let case = format!("{floor}, zoom {offset}, side {side}");
                    for s in audit.surfaces.values().filter(|s| s.most > TRACE) {
                        let why = match s.place {
                            Place::Footing | Place::Route => s.hides[0] > 0.0,
                            Place::Support => s.hides != [0.0; 2],
                            // A ledge opens with its wall.
                            Place::Elsewhere => s.is_ornament || s.hides != [0.0; 2],
                        };
                        assert!(why, "{case}: {} {:?} opens for nothing", s.name, s.place);
                    }
                    assert!(audit.hidden[0] <= 0.5, "{case}: {:?}", audit.hidden);
                }
            });
        }
    });
}

const LOOP: [&str; 9] = [
    "street/bend",
    "lane/gully",
    "passage/mouth",
    "passage/niche",
    "passage/lip",
    "court/lower",
    "mill/gate",
    "roof/north",
    "roof/south",
];

/// Prints what the figure and its next steps lose along each walk, and what opens for nothing.
///
/// `cargo test --release -p strate-sandbox along_the_stairs -- --ignored --nocapture`
#[test]
#[ignore = "a survey to read, not a check"]
fn along_the_stairs() {
    println!(
        "| Walk | View | Figure hidden | Worst | Behind a rail | Next steps hidden | Rails, route and dividers opened for nothing | Elsewhere for nothing |"
    );
    println!("|---|---|---|---|---|---|---|---|");
    let walks: [(&str, Layout, &[&str]); 5] = [
        ("Mill", Layout::Relief, &MILL),
        ("Service stair", Layout::Relief, &SERVICE),
        ("Loop, without the stairs", Layout::Relief, &LOOP[..6]),
        ("Crossing", Layout::Relief, &LOOP[7..]),
        ("Residence", Layout::Scale, &["residence/hall", "residence/gallery"]),
    ];
    std::thread::scope(|scope| {
        for (name, layout, way) in walks {
            for masking in [Masking::Cone, Masking::Removal] {
                scope.spawn(move || {
                    let mut sums = [0.0; 5];
                    let (mut worst, mut count) = (0.0_f32, 0.0);
                    let mut causes = std::collections::BTreeMap::<String, (usize, f32)>::new();
                    let back: Vec<&str> = way.iter().rev().copied().collect();
                    for way in [way, &back] {
                        judge(masking, layout, way, |audit, _| {
                            let vain = |route: bool| {
                                audit.area(|s| {
                                    (s.place != Place::Elsewhere) == route && s.hides == [0.0; 2]
                                })
                            };
                            let [figure, steps] = audit.hidden;
                            let next = [figure, steps, vain(true), vain(false), audit.railed[0]];
                            sums.iter_mut().zip(next).for_each(|(sum, next)| *sum += next);
                            (worst, count) = (worst.max(audit.hidden[0]), count + 1.0);
                            let vain = |s: &&crate::study::audit::Surface| {
                                s.open > 0.0 && s.hides == [0.0; 2]
                            };
                            for s in audit.surfaces.values().filter(vain) {
                                let cause = causes
                                    .entry(format!("{:?} {}", s.place, s.name))
                                    .or_default();
                                *cause = (cause.0 + 1, cause.1.max(s.open));
                            }
                        });
                    }
                    let [figure, next, route, other, rail] = sums.map(|sum| sum / count);
                    let mut causes: Vec<_> = causes.into_iter().collect();
                    causes.sort_by(|a, b| b.1.1.total_cmp(&a.1.1));
                    causes.truncate(8);
                    println!(
                        "| {name} | {masking:?} | {:.1}% | {:.0}% | {:.1}% | {:.1}% | {route:.1} m2 | {other:.1} m2 |\n  {causes:?}",
                        figure * 100.0,
                        worst * 100.0,
                        rail * 100.0,
                        next * 100.0,
                    );
                });
            }
        }
    });
}

/// Every place that the captures show, near, at the usual distance and far.
#[test]
fn the_figure_shows_at_every_place() {
    let hidden = std::sync::Mutex::new(Vec::new());
    std::thread::scope(|scope| {
        for (layout, share) in
            [Layout::Relief, Layout::Scale].into_iter().flat_map(|l| (0..6).map(move |n| (l, n)))
        {
            let hidden = &hidden;
            scope.spawn(move || {
                let mut app = app_in(layout, Masking::Cone);
                let places = Scene::of(layout).places().skip(share).step_by(6);
                for (name, floor, at, toward) in places {
                    for offset in [-0.8, 0.0, 0.8] {
                        zoom(&mut app, offset);
                        place(&mut app, floor, at.x, at.y);
                        heading(&mut app, toward);
                        run(&mut app, 60);
                        let audit = Audit::of(&mut app);
                        if audit.hidden[0] > 0.2 {
                            let line = format!("{name}, zoom {offset}: {:?}", audit.hidden);
                            hidden.lock().unwrap().push(line);
                        }
                    }
                }
            });
        }
    });
    let hidden = hidden.into_inner().unwrap();
    assert!(hidden.is_empty(), "{hidden:#?}");
}

/// Prints every part in the way of one place, what it hides and what becomes of it.
///
/// `cargo test --release -p strate-sandbox what_is_in_the_way -- --ignored --nocapture`
#[test]
#[ignore = "a survey to read, not a check"]
fn what_is_in_the_way() {
    let wanted = std::env::var("PLACES").unwrap_or("mill-stairs".into());
    for name in wanted.split(',') {
        let found = [Layout::Relief, Layout::Scale].into_iter().find_map(|layout| {
            let place = Scene::of(layout).places().find(|p| p.0 == name);
            place.map(|place| (layout, place))
        });
        let Some((layout, (_, floor, at, toward))) = found else { continue };
        let mut app = app_in(layout, Masking::Cone);
        place(&mut app, floor, at.x, at.y);
        heading(&mut app, toward);
        run(&mut app, 60);
        let audit = Audit::of(&mut app);
        let world = app.world();
        let (study, masses) = (study(&app), world.resource::<Masses>());
        let percent = |shares: [f32; 2]| shares.map(|s| (s * 100.0).round());
        println!(
            "\n{name}: on {floor}, hidden {:?} without the cone, {:?} with it",
            percent(audit.before),
            percent(audit.hidden)
        );
        println!("| Part | Hides figure, steps | Left | State | Open | Sections |");
        for f in study.findings(masses) {
            let s = audit.surfaces.get(&f.part);
            let name = s.map_or("", |s| s.name.as_str());
            println!(
                "| {name} | {:?} | {:?} | {:?} | {:.1} m2 | {:?} |",
                percent(study.shares(f.hides)),
                percent(study.shares(f.left)),
                f.state,
                s.map_or(0.0, |s| s.open),
                s.map_or(&[][..], |s| &s.sections[..]),
            );
        }
        for s in audit.surfaces.values().filter(|s| s.open > 0.0 && s.hides == [0.0; 2]) {
            println!(
                "| {} | fixed to one of them | | {:?} | {:.1} m2 | {:?} |",
                s.name, s.place, s.open, s.sections
            );
        }
    }
}
