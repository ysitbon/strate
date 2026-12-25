//! Runs the Bevy layer without a window or a GPU.

use std::time::Duration;

use bevy::camera::visibility::RenderLayers;
use bevy::prelude::*;
use bevy::time::TimeUpdateStrategy;
use district_demo::{District, FOUNDRY_GROUPS, Landmark, Stage};
use strate_core::id::GroupId;

use crate::camera::{OVERVIEW, Orbit, Tracking, ViewMode, player_view};
use crate::explorer::{Autopilot, Explorer, Intent};
use crate::gates::Gate;
use crate::occlusion::{Hidden, SHADOW_ONLY, Sight};
use crate::preview::look_ahead;
use crate::projection::{Projection as Shown, Section};
use crate::region::Region;
use crate::{
    LogicalWorld, camera, cutaway, display, edits, explorer, gates, measure, occlusion, projection,
    region, schedule,
};

fn app() -> App {
    let mut app = App::new();
    app.add_plugins(MinimalPlugins)
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(16)))
        .init_resource::<ButtonInput<KeyCode>>()
        .init_resource::<ButtonInput<MouseButton>>()
        .init_resource::<bevy::input::mouse::AccumulatedMouseMotion>()
        .init_resource::<bevy::input::mouse::AccumulatedMouseScroll>()
        .init_resource::<Assets<Mesh>>()
        .init_resource::<Assets<StandardMaterial>>()
        .insert_resource(LogicalWorld(District::reference()))
        .add_plugins((
            schedule::plugin,
            measure::plugin,
            edits::plugin,
            gates::plugin,
            cutaway::plugin,
            projection::plugin,
            display::plugin,
            explorer::plugin,
            camera::plugin,
            region::plugin,
            occlusion::plugin,
        ));
    app.update();
    app.update();
    app
}

fn hold(app: &mut App, key: KeyCode, frames: u32) {
    app.world_mut().resource_mut::<ButtonInput<KeyCode>>().press(key);
    for _ in 0..frames {
        app.update();
        // The input plugin is absent, so expire the edge-triggered state by hand.
        app.world_mut().resource_mut::<ButtonInput<KeyCode>>().clear();
    }
    app.world_mut().resource_mut::<ButtonInput<KeyCode>>().release(key);
    app.update();
}

fn footing(app: &mut App) -> strate_core::surface::Footing {
    let mut query = app.world_mut().query::<&Explorer>();
    query.single(app.world()).unwrap().footing
}

fn place(app: &mut App, surface: &str, x: f32, z: f32) {
    let footing = {
        let map = &app.world().resource::<LogicalWorld>().0.map;
        let surface = map.surface_named(surface).unwrap();
        strate_core::surface::Footing { surface: surface.id, position: surface.at(Vec2::new(x, z)) }
    };
    let mut query = app.world_mut().query::<&mut Explorer>();
    query.single_mut(app.world_mut()).unwrap().footing = footing;
    app.world_mut().resource_mut::<Tracking>().snap();
    app.update();
    app.update();
}

fn hidden_parts(app: &mut App) -> Vec<String> {
    let mut query = app.world_mut().query_filtered::<&Section, With<Hidden>>();
    let ids: Vec<_> = query.iter(app.world()).map(|s| s.part).collect();
    let structure = &app.world().resource::<LogicalWorld>().0.structure;
    ids.iter().map(|id| structure.part(*id).unwrap().name.clone()).collect()
}

fn camera_view(app: &mut App) -> Transform {
    let mut query = app.world_mut().query_filtered::<&Transform, With<Camera3d>>();
    *query.single(app.world()).unwrap()
}

#[test]
fn walking_up_the_screen_moves_away_from_the_camera() {
    let mut app = app();
    let before = footing(&mut app).position;
    hold(&mut app, KeyCode::KeyW, 30);
    let moved = footing(&mut app).position - before;
    assert!(moved.x < -1.0 && (moved.x - moved.z).abs() < 1e-3, "{moved}");
    assert!((moved.length() - 4.3 * 0.016 * 31.0).abs() < 0.2, "{moved}");
}

#[test]
fn inspection_leaves_the_figure_alone_and_f1_restores_the_framing() {
    let mut app = app();
    let (start, view) = (footing(&mut app), camera_view(&mut app));
    hold(&mut app, KeyCode::F2, 1);
    assert_eq!(*app.world().resource::<ViewMode>(), ViewMode::Inspect);
    let orbit = *app.world().resource::<Orbit>();
    hold(&mut app, KeyCode::KeyW, 30);
    assert_ne!(*app.world().resource::<Orbit>(), orbit);
    assert_eq!(footing(&mut app), start);
    assert_ne!(camera_view(&mut app), view);
    hold(&mut app, KeyCode::F1, 1);
    assert_eq!(camera_view(&mut app), view);
    assert_eq!(view, player_view(start.position));

    place(&mut app, "upper-nave", -22.0, -22.0);
    hold(&mut app, KeyCode::F2, 1);
    hold(&mut app, KeyCode::Backspace, 1);
    assert_eq!((footing(&mut app), camera_view(&mut app)), (start, view));
    assert_eq!(*app.world().resource::<Orbit>(), OVERVIEW);
}

#[test]
fn hiding_or_rebuilding_entities_changes_nothing_logical() {
    let mut app = app();
    place(&mut app, "lane/bend", 3.0, -10.5);
    assert!(
        hidden_parts(&mut app).iter().any(|p| p.starts_with("great-bridge/")),
        "the bridge crosses the line of sight here"
    );
    let logical = |app: &App| {
        let world = &app.world().resource::<LogicalWorld>().0;
        (world.map.revision(), world.map.portals().to_vec(), world.landmark(Landmark::WestDock))
    };
    let state = logical(&app);
    let count = |app: &mut App| app.world_mut().query::<&Section>().iter(app.world()).count();
    let before = count(&mut app);
    // Drop every visual entity, then let the projection rebuild from logical state.
    let sections: Vec<Entity> = {
        let mut query = app.world_mut().query_filtered::<Entity, With<Section>>();
        query.iter(app.world()).collect()
    };
    for entity in sections {
        app.world_mut().despawn(entity);
    }
    *app.world_mut().resource_mut::<Shown>() = Shown::default();
    assert_eq!(count(&mut app), 0);
    app.world_mut().resource_mut::<LogicalWorld>().set_changed();
    app.update();
    assert_eq!(count(&mut app), before);
    assert_eq!(logical(&app), state);
}

#[test]
fn the_floor_under_the_figure_is_never_hidden() {
    let mut app = app();
    for (surface, x, z) in [
        ("lane/underpass", 3.0, -3.0),
        ("lane/descent", 8.0, 5.0),
        ("great-bridge", 3.0, -3.0),
        ("east-dock", 22.0, -22.0),
    ] {
        place(&mut app, surface, x, z);
        let hidden = hidden_parts(&mut app);
        assert!(!hidden.contains(&format!("plate/{surface}")), "{surface}: {hidden:?}");
    }
}

fn gates(app: &mut App) -> usize {
    app.world_mut().query::<&Gate>().iter(app.world()).count()
}

#[test]
fn f6_closes_the_view_the_collision_and_the_route_together() {
    let mut app = app();
    place(&mut app, "street/upper-flight", 22.0, -6.0);
    let revision = app.world().resource::<LogicalWorld>().0.map.revision();
    hold(&mut app, KeyCode::F6, 1);
    assert_eq!(gates(&mut app), 0, "someone is on the stairs");
    assert_eq!(app.world().resource::<LogicalWorld>().0.map.revision(), revision);

    place(&mut app, "street/terrace", 22.0, 0.0);
    hold(&mut app, KeyCode::F6, 1);
    assert!(gates(&mut app) > 0);
    // Up and to the right on the screen is north, straight into the gate.
    app.world_mut().resource_mut::<ButtonInput<KeyCode>>().press(KeyCode::KeyD);
    hold(&mut app, KeyCode::KeyW, 90);
    let stopped = footing(&mut app).position;
    assert!((stopped.y, stopped.z > -2.0) == (3.0, true), "{stopped}");

    hold(&mut app, KeyCode::F6, 1);
    assert_eq!(gates(&mut app), 0);
    hold(&mut app, KeyCode::KeyW, 60);
    assert!(footing(&mut app).position.y > 3.2);
}

#[test]
fn stage_keys_keep_the_view_and_rescue_the_figure() {
    let mut app = app();
    hold(&mut app, KeyCode::F2, 1);
    hold(&mut app, KeyCode::Digit8, 1);
    place(&mut app, "foundry/loading-bay", -31.0, -2.0);
    let view = camera_view(&mut app);
    hold(&mut app, KeyCode::Digit9, 1);
    assert_eq!(camera_view(&mut app), view);
    let world = &app.world().resource::<LogicalWorld>().0;
    assert_eq!(world.stage(), Stage::Demolition);
    let dock = world.landmark(Landmark::WestDock);
    assert_eq!(footing(&mut app), dock);
}

#[test]
fn projected_sections_match_the_logical_parts_after_every_stage() {
    let mut app = app();
    for key in [KeyCode::Digit7, KeyCode::Digit8, KeyCode::Digit9, KeyCode::Digit0] {
        hold(&mut app, key, 1);
        let mut query = app.world_mut().query::<&Section>();
        let mut shown: Vec<_> = query.iter(app.world()).map(|s| s.part).collect();
        shown.sort_unstable();
        shown.dedup();
        let structure = &app.world().resource::<LogicalWorld>().0.structure;
        assert!(structure.parts().map(|p| p.id).eq(shown), "{key:?}");
    }
}

#[test]
fn the_cutaway_is_reversible() {
    let mut app = app();
    let foundry = |app: &mut App| -> Vec<(Transform, Visibility)> {
        let groups = FOUNDRY_GROUPS.map(GroupId::from_name);
        let mut query = app.world_mut().query::<(&Section, &Transform, &Visibility)>();
        let structure = &app.world().resource::<LogicalWorld>().0.structure;
        let ours = |s: &Section| groups.contains(&structure.part(s.part).unwrap().group);
        query.iter(app.world()).filter(|(s, ..)| ours(s)).map(|(_, t, v)| (*t, *v)).collect()
    };
    let before = foundry(&mut app);
    hold(&mut app, KeyCode::F8, 1);
    assert_ne!(foundry(&mut app), before);
    hold(&mut app, KeyCode::F8, 1);
    assert_eq!(foundry(&mut app), before);
}

#[test]
fn a_hidden_section_returns_gradually_once_the_view_is_clear() {
    let mut app = app();
    place(&mut app, "lane/bend", 3.0, -10.5);
    for _ in 0..12 {
        app.update();
    }
    let layers = |app: &mut App| {
        let mut query = app
            .world_mut()
            .query_filtered::<&bevy::camera::visibility::RenderLayers, With<Hidden>>();
        query.iter(app.world()).count()
    };
    assert!(layers(&mut app) > 0, "obstructions end up out of the camera layer");
    place(&mut app, "lower-plaza", 20.0, 20.0);
    assert!(!hidden_parts(&mut app).is_empty(), "nothing pops back at once");
    for _ in 0..40 {
        app.update();
    }
    assert_eq!(hidden_parts(&mut app), Vec::<String>::new());
}

#[test]
fn an_angled_beam_in_front_of_the_figure_is_hidden() {
    let mut app = app();
    place(&mut app, "lane/undercroft", 12.0, -20.0);
    let hidden = hidden_parts(&mut app);
    assert!(hidden.iter().any(|p| p.starts_with("great-bridge/near/brace/")), "{hidden:?}");
}

/// Every walkway, at its center and near each corner.
#[test]
fn the_figure_is_visible_all_over_the_district() {
    let mut app = app();
    let spots: Vec<(String, Vec2)> = {
        let map = &app.world().resource::<LogicalWorld>().0.map;
        let spots = map.surfaces().iter().flat_map(|s| {
            let center = s.boundary.center();
            let corners = s.boundary.points().iter().map(move |p| center.lerp(*p, 0.75));
            std::iter::once(center).chain(corners).map(|p| (s.name.clone(), p))
        });
        spots.collect()
    };
    for (surface, at) in spots {
        place(&mut app, &surface, at.x, at.y);
    }
    let defects = &app.world().resource::<Sight>().defects;
    assert!(defects.is_empty(), "{defects:?}");
}

/// Puts the figure on a surface without letting a frame pass.
fn stand(app: &mut App, surface: &str, x: f32, z: f32) {
    let footing = {
        let map = &app.world().resource::<LogicalWorld>().0.map;
        let surface = map.surface_named(surface).unwrap();
        strate_core::surface::Footing { surface: surface.id, position: surface.at(Vec2::new(x, z)) }
    };
    let mut query = app.world_mut().query::<&mut Explorer>();
    query.single_mut(app.world_mut()).unwrap().footing = footing;
}

/// Why a section of the active floor is not fully drawn right now, if any is not.
///
/// Reads what the renderer extracts: the material and the layers, not the intended state.
fn flaw_of_active_floor(app: &mut App) -> Option<String> {
    let surface = footing(app).surface;
    let mut query = app.world_mut().query::<(
        &Section,
        &MeshMaterial3d<StandardMaterial>,
        Option<&RenderLayers>,
        &Visibility,
        Has<Hidden>,
    )>();
    let materials = app.world().resource::<Assets<StandardMaterial>>();
    let mut seen = 0;
    for (section, material, layers, visibility, stale) in query.iter(app.world()) {
        if section.surface != Some(surface) {
            continue;
        }
        seen += 1;
        let material = materials.get(&material.0).expect("sections are painted");
        let alpha = material.base_color.alpha();
        if material.alpha_mode != AlphaMode::Opaque || alpha < 1.0 {
            return Some(format!("drawn at {alpha}"));
        }
        if !layers.cloned().unwrap_or_default().intersects(&RenderLayers::default()) {
            return Some("out of the camera layer".into());
        }
        if *visibility == Visibility::Hidden || stale {
            return Some("stale hiding state".into());
        }
    }
    (seen == 0).then(|| "no section at all".into())
}

fn hidden_sections_of(app: &mut App, surface: &str) -> usize {
    let id = strate_core::id::SurfaceId::from_name(surface);
    let mut query = app.world_mut().query_filtered::<&Section, With<Hidden>>();
    query.iter(app.world()).filter(|s| s.surface == Some(id)).count()
}

/// Leaves every section of a floor as if it had finished fading.
fn conceal(app: &mut App, surface: strate_core::id::SurfaceId) {
    let mut query = app.world_mut().query::<(Entity, &Section)>();
    let floor: Vec<_> = query
        .iter(app.world())
        .filter(|(_, s)| s.surface == Some(surface))
        .map(|(entity, _)| entity)
        .collect();
    for entity in floor {
        app.world_mut().entity_mut(entity).insert((Hidden::gone(), SHADOW_ONLY));
    }
}

fn assert_floor_stays_drawn(app: &mut App, case: &str) {
    for frame in 1..=30 {
        app.update();
        assert_eq!(flaw_of_active_floor(app), None, "{case}, frame {frame}");
    }
}

/// The defect reported after P1: a deck hidden from below stayed so once stepped on.
#[test]
fn a_hidden_deck_is_whole_on_the_first_frame_it_is_stood_on() {
    // From a deck that only casts its shadow, then from every step of its fade.
    for frames in [40, 1, 2, 3, 4, 5, 6] {
        let mut app = app();
        stand(&mut app, "lane/bend", 3.0, -10.5);
        app.world_mut().resource_mut::<Tracking>().snap();
        for _ in 0..frames {
            app.update();
        }
        assert!(hidden_sections_of(&mut app, "great-bridge") > 0, "the deck starts hidden");
        stand(&mut app, "great-bridge", 3.0, -3.0);
        assert_floor_stays_drawn(&mut app, &format!("deck hidden for {frames} frames"));
    }
}

#[test]
fn a_returning_deck_is_whole_on_the_first_frame_it_is_stood_on() {
    let mut app = app();
    place(&mut app, "lane/bend", 3.0, -10.5);
    hold(&mut app, KeyCode::KeyW, 1);
    stand(&mut app, "lower-plaza", 20.0, 20.0);
    // Past the delay and halfway through the return.
    for _ in 0..20 {
        app.update();
    }
    assert!(hidden_sections_of(&mut app, "great-bridge") > 0, "the deck is still returning");
    stand(&mut app, "great-bridge", 3.0, -3.0);
    assert_floor_stays_drawn(&mut app, "returning deck");
}

#[test]
fn a_jump_onto_a_hidden_floor_shows_it_at_once() {
    let mut app = app();
    // The East Dock covers the end of the lane that passes behind it.
    place(&mut app, "lane/back-stairs", 21.0, -33.0);
    let dock = strate_core::id::SurfaceId::from_name("east-dock");
    conceal(&mut app, dock);
    app.world_mut().resource_mut::<ButtonInput<KeyCode>>().press(KeyCode::Digit4);
    app.update();
    assert_eq!(footing(&mut app).surface, dock);
    assert_eq!(flaw_of_active_floor(&mut app), None);
}

#[test]
fn a_stage_change_that_moves_the_figure_shows_its_new_floor_at_once() {
    let mut app = app();
    hold(&mut app, KeyCode::Digit8, 1);
    place(&mut app, "foundry/loading-bay", -31.0, -2.0);
    let dock = strate_core::id::SurfaceId::from_name("west-dock");
    conceal(&mut app, dock);
    app.world_mut().resource_mut::<ButtonInput<KeyCode>>().press(KeyCode::Digit9);
    app.update();
    assert_eq!(footing(&mut app).surface, dock, "the loading bay is gone");
    assert_eq!(flaw_of_active_floor(&mut app), None);
}

#[test]
fn a_rebuilt_projection_draws_the_active_floor_on_its_first_frame() {
    let mut app = app();
    place(&mut app, "great-bridge", 3.0, -3.0);
    let sections: Vec<Entity> = {
        let mut query = app.world_mut().query_filtered::<Entity, With<Section>>();
        query.iter(app.world()).collect()
    };
    for entity in sections {
        app.world_mut().despawn(entity);
    }
    *app.world_mut().resource_mut::<Shown>() = Shown::default();
    app.world_mut().resource_mut::<LogicalWorld>().set_changed();
    assert_floor_stays_drawn(&mut app, "rebuilt projection");
}

/// Every portal of the district, both ways, with the far side hidden beforehand.
#[test]
fn walking_through_any_portal_shows_the_next_floor_at_once() {
    let mut app = app();
    let crossings: Vec<_> = {
        let map = &app.world().resource::<LogicalWorld>().0.map;
        let both =
            map.portals().iter().flat_map(|p| [(p.clone(), p.a, p.b), (p.clone(), p.b, p.a)]);
        both.map(|(portal, from, to)| {
            let [a, b] = [from, to].map(|id| map.surface(id).unwrap());
            let toward = (b.boundary.center() - a.boundary.center()).normalize();
            let middle = Vec2::new(portal.middle().x, portal.middle().z);
            (a.name.clone(), middle - toward * 0.2, toward, to)
        })
        .collect()
    };
    let mut crossed = 0;
    for (name, start, toward, to) in crossings {
        stand(&mut app, &name, start.x, start.y);
        app.update();
        conceal(&mut app, to);
        app.world_mut().insert_resource(Autopilot);
        app.world_mut().resource_mut::<Intent>().direction = toward;
        for _ in 0..8 {
            app.update();
            assert_eq!(flaw_of_active_floor(&mut app), None, "from {name}");
            if footing(&mut app).surface == to {
                crossed += 1;
                break;
            }
        }
        app.world_mut().resource_mut::<Intent>().direction = Vec2::ZERO;
    }
    let portals = app.world().resource::<LogicalWorld>().0.map.portals().len();
    assert!(crossed > portals * 3 / 2, "{crossed} crossings of {portals} portals");
}

/// Straddling a joint, the next floor is drawn under the feet but not over its whole length.
#[test]
fn a_joint_keeps_the_floor_on_both_sides() {
    let mut app = app();
    let bridge = strate_core::id::SurfaceId::from_name("great-bridge");
    let world = &app.world().resource::<LogicalWorld>().0;
    let (portal, dock) = world
        .map
        .exits(bridge)
        .map(|p| (p.middle(), p.other(bridge)))
        .find(|(_, side)| world.map.surface(*side).unwrap().name == "east-dock")
        .unwrap();
    let dock = world.map.surface(dock).unwrap().clone();
    let inward = (dock.boundary.center() - Vec2::new(portal.x, portal.z)).normalize();
    let at = Vec2::new(portal.x, portal.z) + inward * 0.2;
    conceal(&mut app, bridge);
    let all = hidden_sections_of(&mut app, "great-bridge");
    stand(&mut app, "east-dock", at.x, at.y);
    app.update();
    assert_eq!(flaw_of_active_floor(&mut app), None);
    let left = hidden_sections_of(&mut app, "great-bridge");
    assert!((1..all).contains(&left), "{left} of {all} sections still hidden");
}

/// The lane passes below the bridge without touching it.
#[test]
fn a_deck_overhead_is_not_ground() {
    let mut app = app();
    place(&mut app, "lane/underpass", 3.0, -3.0);
    conceal(&mut app, strate_core::id::SurfaceId::from_name("great-bridge"));
    let before = hidden_sections_of(&mut app, "great-bridge");
    app.update();
    assert_eq!(hidden_sections_of(&mut app, "great-bridge"), before);
}

#[test]
fn layers_set_by_other_features_survive_the_restoration() {
    let mut app = app();
    let dock = strate_core::id::SurfaceId::from_name("east-dock");
    conceal(&mut app, dock);
    let own = RenderLayers::layer(0).with(5);
    let mut query = app.world_mut().query::<(Entity, &Section)>();
    let tagged = query.iter(app.world()).find(|(_, s)| s.surface == Some(dock)).unwrap().0;
    app.world_mut().entity_mut(tagged).insert(own.clone());
    stand(&mut app, "east-dock", 22.0, -22.0);
    app.update();
    assert_eq!(app.world().get::<RenderLayers>(tagged), Some(&own));
}

/// Ground the region keeps in view, body excluded.
fn previewed_ground(app: &App) -> Vec<Vec3> {
    let lobes = app.world().resource::<Region>().lobes().skip(1);
    lobes.map(|lobe| lobe.ends[1] - Vec3::Y * lobe.lift[1]).collect()
}

fn walk_toward(app: &mut App, direction: Vec2, frames: u32) {
    app.world_mut().insert_resource(Autopilot);
    app.world_mut().resource_mut::<Intent>().direction = direction;
    for _ in 0..frames {
        app.update();
    }
}

#[test]
fn the_way_ahead_stays_below_the_bridge_in_both_directions() {
    let mut app = app();
    for heading in [Vec2::NEG_Y, Vec2::Y] {
        place(&mut app, "lane/underpass", 3.0, -3.0);
        walk_toward(&mut app, heading, 40);
        let ground = previewed_ground(&app);
        let feet = footing(&mut app).position;
        assert!(ground.iter().any(|g| (g.z - feet.z) * heading.y > 3.0), "{ground:?}");
        assert!(ground.iter().all(|g| g.y < 1.0), "the deck is at +6 m: {ground:?}");
    }
}

#[test]
fn closing_the_stairs_shortens_the_way_ahead() {
    let mut app = app();
    let highest = |app: &App| previewed_ground(app).iter().map(|g| g.y).fold(f32::MIN, f32::max);
    place(&mut app, "street/terrace", 22.0, 0.0);
    walk_toward(&mut app, Vec2::NEG_Y, 12);
    assert!(highest(&app) > 3.4, "the flight ahead is part of the way");

    app.world_mut().remove_resource::<Autopilot>();
    app.world_mut().resource_mut::<Intent>().direction = Vec2::ZERO;
    place(&mut app, "street/terrace", 22.0, 0.0);
    hold(&mut app, KeyCode::F6, 1);
    walk_toward(&mut app, Vec2::NEG_Y, 60);
    assert!(highest(&app) < 3.1, "nothing beyond the gate: {:?}", previewed_ground(&app));
}

/// Everything shown ahead can be reached from the feet through open portals.
#[test]
fn the_way_ahead_never_leaves_reachable_ground() {
    let mut app = app();
    app.world_mut().insert_resource(Autopilot);
    let spots: Vec<_> = {
        let map = &app.world().resource::<LogicalWorld>().0.map;
        map.surfaces().iter().map(|s| (s.name.clone(), s.boundary.center())).collect()
    };
    for (name, at) in spots {
        for turn in 0..8 {
            let heading = Vec2::from_angle(turn as f32 * std::f32::consts::FRAC_PI_4);
            let world = &app.world().resource::<LogicalWorld>().0;
            let surface = world.map.surface_named(&name).unwrap();
            let from =
                strate_core::surface::Footing { surface: surface.id, position: surface.at(at) };
            let ahead = look_ahead(
                &world.map,
                world.structure.solids(),
                &district_demo::BODY,
                from,
                heading,
                5.0,
            );
            let near = |p: Vec3| {
                world.map.surfaces().iter().any(|s| {
                    let plan = Vec2::new(p.x, p.z);
                    s.boundary.contains(plan, 0.3) && (s.height_at(plan) - p.y).abs() < 0.2
                })
            };
            for node in ahead.path.nodes {
                assert!(near(node), "{name}, heading {heading}: {node} is not on a floor");
            }
        }
    }
}
