//! Runs the Bevy layer without a window or a GPU.

use std::time::Duration;

use bevy::prelude::*;
use bevy::time::TimeUpdateStrategy;
use district_demo::{District, Landmark};

use crate::camera::{Orbit, Tracking, ViewMode, player_view};
use crate::explorer::Explorer;
use crate::occlusion::Hidden;
use crate::projection::{Projection as Shown, Section};
use crate::{LogicalWorld, camera, display, explorer, occlusion, projection, schedule};

fn app() -> App {
    let mut app = App::new();
    app.add_plugins(MinimalPlugins)
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
            16,
        )))
        .init_resource::<ButtonInput<KeyCode>>()
        .init_resource::<ButtonInput<MouseButton>>()
        .init_resource::<bevy::input::mouse::AccumulatedMouseMotion>()
        .init_resource::<bevy::input::mouse::AccumulatedMouseScroll>()
        .init_resource::<Assets<Mesh>>()
        .init_resource::<Assets<StandardMaterial>>()
        .insert_resource(LogicalWorld(District::reference()))
        .add_plugins((
            schedule::plugin,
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
    app.world_mut()
        .resource_mut::<ButtonInput<KeyCode>>()
        .press(key);
    for _ in 0..frames {
        app.update();
        // The input plugin is absent, so expire the edge-triggered state by hand.
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .clear();
    }
    app.world_mut()
        .resource_mut::<ButtonInput<KeyCode>>()
        .release(key);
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
        strate_core::surface::Footing {
            surface: surface.id,
            position: surface.at(Vec2::new(x, z)),
        }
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
    ids.iter()
        .map(|id| structure.part(*id).unwrap().name.clone())
        .collect()
}

fn camera_view(app: &mut App) -> Transform {
    let mut query = app
        .world_mut()
        .query_filtered::<&Transform, With<Camera3d>>();
    *query.single(app.world()).unwrap()
}

#[test]
fn walking_up_the_screen_moves_away_from_the_camera() {
    let mut app = app();
    let before = footing(&mut app).position;
    hold(&mut app, KeyCode::KeyW, 30);
    let moved = footing(&mut app).position - before;
    assert!(
        moved.x < -1.0 && (moved.x - moved.z).abs() < 1e-3,
        "{moved}"
    );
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
}

#[test]
fn hiding_or_rebuilding_entities_changes_nothing_logical() {
    let mut app = app();
    place(&mut app, "lane/bend", 3.0, -10.5);
    assert!(
        hidden_parts(&mut app)
            .iter()
            .any(|p| p.starts_with("great-bridge/")),
        "the bridge crosses the line of sight here"
    );
    let bridge = {
        let world = &app.world().resource::<LogicalWorld>().0;
        assert_eq!(world.map.revision(), 0);
        world.landmark(Landmark::WestDock)
    };
    let count = |app: &mut App| {
        app.world_mut()
            .query::<&Section>()
            .iter(app.world())
            .count()
    };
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
    assert_eq!(
        app.world()
            .resource::<LogicalWorld>()
            .0
            .landmark(Landmark::WestDock),
        bridge
    );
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
        assert!(
            !hidden.contains(&format!("plate/{surface}")),
            "{surface}: {hidden:?}"
        );
    }
}
