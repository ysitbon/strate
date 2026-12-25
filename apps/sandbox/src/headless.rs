//! Runs the Bevy layer without a window or a GPU.

use std::time::Duration;

use bevy::prelude::*;
use bevy::time::TimeUpdateStrategy;
use district_demo::{District, FOUNDRY_GROUPS, Landmark, Stage};
use strate_core::id::GroupId;

use crate::camera::{OVERVIEW, Orbit, Tracking, ViewMode, player_view};
use crate::explorer::Explorer;
use crate::gates::Gate;
use crate::occlusion::{Hidden, Sight};
use crate::projection::{Projection as Shown, Section};
use crate::{
    LogicalWorld, camera, cutaway, display, edits, explorer, gates, measure, occlusion, projection,
    schedule,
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
