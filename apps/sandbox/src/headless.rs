//! Runs the Bevy layer without a window or a GPU.

use std::any::TypeId;
use std::collections::HashMap;
use std::time::Duration;

use bevy::camera::visibility::RenderLayers;
use bevy::ecs::component::ComponentId;
use bevy::ecs::system::RunSystemOnce;
use bevy::input::mouse::AccumulatedMouseMotion;
use bevy::math::Vec3Swizzles;
use bevy::mesh::MeshTag;
use bevy::prelude::*;
use bevy::render::storage::ShaderBuffer;
use bevy::time::TimeUpdateStrategy;
use bevy::window::PrimaryWindow;
use district_demo::{District, FOUNDRY_GROUPS, Landmark, Layout, Stage};
use strate_core::geometry::OrientedBox;
use strate_core::id::GroupId;

use crate::azimuth::{Azimuth, NOTCH, ORIGINAL, shortest, wrapped};
use crate::camera::{Framing, Lens, Look, Orbit, Tracking, ViewMode, plan_axes, player_view};
use crate::clearance::Clearance;
use crate::display::Opacity;
use crate::dissolve::{DissolveSettings, SectionMaterial, TIGHT};
use crate::explorer::{Autopilot, Explorer, Intent};
use crate::gates::Gate;
use crate::ground::Ground;
use crate::joints::top_of;
use crate::measure::Costs;
use crate::occlusion::{
    Bulk, Hidden, Masking, OcclusionSettings, SHADOW_ONLY, Sight, bulk, sight_targets,
};
use crate::preview::look_ahead;
use crate::projection::{Projection as Shown, Section};
use crate::region::{Lobe, Region, RegionSettings, served};
use crate::replay::{self, Replay};
use crate::report::Report;
use crate::reveal::{Reveal, Shown as Row, Slot};
use crate::scenes::Scene;
use crate::snapshot::Scenery;
use crate::spots::Tour;
use crate::trace::{room, skin};
use crate::transition::Stand;
use crate::veil::{SLOT_SHIFT, Veil};
use crate::zoom::{Curve, Zoom, ZoomSettings};
use crate::{
    LogicalWorld, azimuth, camera, clearance, cutaway, display, dissolve, edits, explorer, gates,
    measure, occlusion, partitions, projection, region, reveal, schedule, study, trail, veil, zoom,
};

fn app() -> App {
    app_with(Masking::Dissolve)
}

/// The technique from P1, kept for comparison.
fn legacy_app() -> App {
    app_with(Masking::Legacy)
}

pub fn app_with(masking: Masking) -> App {
    app_in(Layout::Reference, masking)
}

/// A layout seen as it opens: with its own district and its own framing.
pub fn app_in(layout: Layout, masking: Masking) -> App {
    let mut app = App::new();
    app.add_plugins(MinimalPlugins)
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(16)))
        .init_resource::<ButtonInput<KeyCode>>()
        .init_resource::<ButtonInput<MouseButton>>()
        .init_resource::<AccumulatedMouseMotion>()
        .init_resource::<bevy::input::mouse::AccumulatedMouseScroll>()
        .init_resource::<Assets<Mesh>>()
        .init_resource::<Assets<StandardMaterial>>()
        .init_resource::<Assets<SectionMaterial>>()
        .init_resource::<Assets<ShaderBuffer>>()
        .insert_resource(LogicalWorld(District::of(layout)))
        .add_plugins((
            schedule::plugin,
            measure::plugin,
            edits::plugin,
            gates::plugin,
            cutaway::plugin,
            projection::plugin,
            display::plugin,
            explorer::plugin,
            (azimuth::plugin, camera::plugin, zoom::plugin, clearance::plugin),
            region::plugin,
            occlusion::plugin,
            dissolve::plugin,
            veil::plugin,
            reveal::plugin,
            (partitions::plugin, study::plugin),
        ))
        .insert_resource(OcclusionSettings::starting_with(masking));
    app.update();
    app.update();
    app
}

pub fn hold(app: &mut App, key: KeyCode, frames: u32) {
    app.world_mut().resource_mut::<ButtonInput<KeyCode>>().press(key);
    for _ in 0..frames {
        app.update();
        // The input plugin is absent, so expire the edge-triggered state by hand.
        app.world_mut().resource_mut::<ButtonInput<KeyCode>>().clear();
    }
    app.world_mut().resource_mut::<ButtonInput<KeyCode>>().release(key);
    app.update();
}

pub fn footing(app: &mut App) -> strate_core::surface::Footing {
    let mut query = app.world_mut().query::<&Explorer>();
    query.single(app.world()).unwrap().footing
}

pub fn place(app: &mut App, surface: &str, x: f32, z: f32) {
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

pub fn camera_view(app: &mut App) -> Transform {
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
    assert_eq!(view, player_view(start.position, Lens::P1, ORIGINAL));

    place(&mut app, "upper-nave", -22.0, -22.0);
    hold(&mut app, KeyCode::F2, 1);
    hold(&mut app, KeyCode::Backspace, 1);
    assert_eq!((footing(&mut app), camera_view(&mut app)), (start, view));
    assert_eq!(*app.world().resource::<Orbit>(), Scene::of(Layout::Reference).overview);
}

pub fn azimuth(app: &App) -> f32 {
    app.world().resource::<Azimuth>().degrees()
}

/// Presses a key, then lets the view settle.
pub fn press(app: &mut App, key: KeyCode) {
    hold(app, key, 1);
    (0..40).for_each(|_| app.update());
}

pub fn mouse(app: &mut App, right: f32) {
    let mut motion = app.world_mut().resource_mut::<AccumulatedMouseMotion>();
    motion.delta = Vec2::new(right, 3.0);
    app.update();
    app.world_mut().resource_mut::<AccumulatedMouseMotion>().delta = Vec2::ZERO;
    app.world_mut().resource_mut::<ButtonInput<MouseButton>>().clear();
}

/// The camera of this frame stands where the azimuth and the zoom of this frame say, around the
/// same point.
pub fn agrees(app: &mut App) {
    let framed = app.world().resource::<Tracking>().point().unwrap();
    let expected = player_view(framed, shown_look(app), azimuth(app));
    assert_eq!(camera_view(app), expected);
}

/// The view that the framing, the zoom and the obstacles of this frame lead to.
pub fn shown_look(app: &App) -> Look {
    let lens = app.world().resource::<Framing>().lens();
    let curve = Curve::around(lens, app.world().resource::<ZoomSettings>());
    let lift = app.world().resource::<Clearance>().lift();
    curve.lifted(app.world().resource::<Zoom>().offset(), lift)
}

#[test]
fn keys_turn_the_camera_around_the_figure_and_bring_it_back() {
    let mut app = app();
    let (start, view) = (footing(&mut app), camera_view(&mut app));
    let distance = view.translation.distance(start.position);
    for k in 1..=8 {
        press(&mut app, KeyCode::KeyJ);
        assert_eq!(azimuth(&app), wrapped(ORIGINAL + NOTCH * k as f32));
        agrees(&mut app);
        let now = camera_view(&mut app);
        assert_eq!(now.translation.y, view.translation.y, "same pitch");
        assert!((now.translation.distance(start.position) - distance).abs() < 1e-4);
        assert_eq!(footing(&mut app), start);
    }
    assert_eq!(camera_view(&mut app), view, "all the way around");
    press(&mut app, KeyCode::KeyL);
    press(&mut app, KeyCode::KeyL);
    assert_eq!(azimuth(&app), 315.0);
    // It leaves smoothly, and arrives exactly.
    app.world_mut().resource_mut::<ButtonInput<KeyCode>>().press(KeyCode::KeyK);
    app.update();
    assert!(shortest(315.0, azimuth(&app)).abs() < 10.0);
    app.world_mut().resource_mut::<ButtonInput<KeyCode>>().reset_all();
    (0..40).for_each(|_| app.update());
    assert_eq!(camera_view(&mut app), view);
}

#[test]
fn the_right_button_turns_the_view_while_it_is_held() {
    let mut app = app();
    mouse(&mut app, 40.0);
    assert_eq!(azimuth(&app), ORIGINAL, "no button");
    app.world_mut().resource_mut::<ButtonInput<MouseButton>>().press(MouseButton::Right);
    mouse(&mut app, 40.0);
    assert_eq!(azimuth(&app), ORIGINAL, "it moved before the press");
    mouse(&mut app, 40.0);
    assert_eq!(azimuth(&app), 35.0);
    agrees(&mut app);
    (0..60).for_each(|_| app.update());
    assert_eq!(azimuth(&app), 35.0, "it stays there, held or not");
    app.world_mut().resource_mut::<ButtonInput<MouseButton>>().release(MouseButton::Right);
    mouse(&mut app, 40.0);
    (0..60).for_each(|_| app.update());
    assert_eq!(azimuth(&app), 35.0);
    agrees(&mut app);
}

/// The button goes up over another window, and nobody tells. The next press counts again.
#[test]
fn losing_the_focus_drops_the_drag() {
    let mut app = app();
    let window = app.world_mut().spawn((Window::default(), PrimaryWindow)).id();
    let press = |app: &mut App| {
        app.world_mut().resource_mut::<ButtonInput<MouseButton>>().press(MouseButton::Right);
        mouse(app, 0.0);
    };
    let focus = |app: &mut App, focused: bool| {
        app.world_mut().get_mut::<Window>(window).unwrap().focused = focused;
    };
    focus(&mut app, true);
    press(&mut app);
    mouse(&mut app, -20.0);
    assert_eq!(azimuth(&app), 50.0);
    focus(&mut app, false);
    mouse(&mut app, -400.0);
    mouse(&mut app, -400.0);
    focus(&mut app, true);
    mouse(&mut app, -400.0);
    assert_eq!(azimuth(&app), 50.0, "nothing turned meanwhile, nor on the way back");
    press(&mut app);
    mouse(&mut app, -20.0);
    assert_eq!(azimuth(&app), 55.0);
}

#[test]
fn an_inspection_keeps_the_side_of_the_player_camera() {
    let mut app = app();
    press(&mut app, KeyCode::KeyJ);
    let view = camera_view(&mut app);
    hold(&mut app, KeyCode::F2, 1);
    let orbit = *app.world().resource::<Orbit>();
    for key in [KeyCode::KeyJ, KeyCode::KeyL, KeyCode::KeyL, KeyCode::KeyK] {
        press(&mut app, key);
    }
    assert_eq!((azimuth(&app), *app.world().resource::<Orbit>()), (90.0, orbit));
    // The same button turns the inspection, and only that.
    app.world_mut().resource_mut::<ButtonInput<MouseButton>>().press(MouseButton::Right);
    mouse(&mut app, 0.0);
    mouse(&mut app, 80.0);
    let orbit = *app.world().resource::<Orbit>();
    assert_eq!(azimuth(&app), 90.0);
    // Still held, but pressed during the inspection.
    hold(&mut app, KeyCode::F1, 1);
    assert_eq!(camera_view(&mut app), view);
    mouse(&mut app, 80.0);
    mouse(&mut app, 80.0);
    assert_eq!(azimuth(&app), 90.0);
    app.world_mut().resource_mut::<ButtonInput<MouseButton>>().reset_all();

    // The orbit of the inspection turns alone.
    hold(&mut app, KeyCode::F2, 1);
    app.world_mut().resource_mut::<ButtonInput<MouseButton>>().press(MouseButton::Left);
    mouse(&mut app, 80.0);
    app.world_mut().resource_mut::<ButtonInput<MouseButton>>().reset_all();
    assert_ne!(app.world().resource::<Orbit>().yaw, orbit.yaw);
    assert_eq!(azimuth(&app), 90.0);
    hold(&mut app, KeyCode::Backspace, 1);
    assert_eq!(azimuth(&app), ORIGINAL);
    let start = footing(&mut app).position;
    assert_eq!(camera_view(&mut app), player_view(start, Lens::P1, ORIGINAL));
    // Even in the middle of a turn.
    hold(&mut app, KeyCode::KeyJ, 3);
    assert_ne!(azimuth(&app), ORIGINAL);
    press(&mut app, KeyCode::Backspace);
    assert_eq!(azimuth(&app), ORIGINAL);
}

/// Wherever the camera stands, up is away from it and right is to its right. Two keys together go
/// no faster than one.
#[test]
fn walking_follows_the_screen_from_every_side() {
    let mut app = app();
    for degrees in (0..48).map(|k| k as f32 * 7.5).chain([1.3, 123.4, 359.9]) {
        place(&mut app, "lower-plaza", 20.0, 20.0);
        *app.world_mut().resource_mut::<Azimuth>() = Azimuth::default().at(degrees);
        app.update();
        let start = footing(&mut app).position;
        let view = camera_view(&mut app);
        let flat = |way: Vec3| way.xz().normalize();
        let (up, right) = (flat(*view.forward()), flat(*view.right()));
        for (keys, way) in [
            (&[KeyCode::KeyW][..], up),
            (&[KeyCode::ArrowDown], -up),
            (&[KeyCode::KeyD], right),
            (&[KeyCode::ArrowLeft], -right),
            (&[KeyCode::KeyW, KeyCode::ArrowRight], (up + right).normalize()),
        ] {
            place(&mut app, "lower-plaza", 20.0, 20.0);
            let mut held = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
            keys.iter().for_each(|key| held.press(*key));
            (0..5).for_each(|_| app.update());
            app.world_mut().resource_mut::<ButtonInput<KeyCode>>().reset_all();
            app.update();
            let moved = (footing(&mut app).position - start).xz();
            assert!(moved.normalize().distance(way) < 1e-3, "{degrees}, {keys:?}: {moved}");
            assert!((moved.length() - 4.3 * 0.016 * 5.0).abs() < 1e-3, "{degrees}, {keys:?}");
        }
    }
}

/// The figure, the camera and what gives way read one angle in each frame, whatever its length.
#[test]
fn walking_and_turning_at_once_agree_in_every_frame() {
    let mut app = app_with(Masking::Hybrid);
    place(&mut app, "lower-plaza", 20.0, 20.0);
    app.world_mut().resource_mut::<ButtonInput<KeyCode>>().press(KeyCode::KeyW);
    app.world_mut().resource_mut::<ButtonInput<MouseButton>>().press(MouseButton::Right);
    app.update();
    let mut turned = 0.0;
    for update in 0..160_u32 {
        let step =
            Duration::from_micros(3_000 + u64::from(update.wrapping_mul(2_654_435_769) >> 16));
        app.insert_resource(TimeUpdateStrategy::ManualDuration(step));
        let (from, before) = (footing(&mut app).position, azimuth(&app));
        if update == 80 {
            app.world_mut().resource_mut::<ButtonInput<MouseButton>>().reset_all();
        }
        if update >= 80 && update % 9 == 0 {
            let key = if update % 27 == 0 { KeyCode::KeyL } else { KeyCode::KeyJ };
            app.world_mut().resource_mut::<ButtonInput<KeyCode>>().release(key);
            app.world_mut().resource_mut::<ButtonInput<KeyCode>>().press(key);
        }
        mouse(&mut app, if update < 80 { 11.0 } else { 0.0 });
        app.world_mut().resource_mut::<ButtonInput<KeyCode>>().clear();
        turned += shortest(before, azimuth(&app)).abs();
        agrees(&mut app);
        let ahead = plan_axes(azimuth(&app)).0;
        assert_eq!(app.world().resource::<Intent>().direction, ahead.normalize());
        let moved = (footing(&mut app).position - from).xz();
        // Nothing in the way, or a slide along it.
        assert!(moved.dot(ahead) > -1e-5, "update {update}: {moved} for {ahead}");
        let judged = app.world().resource::<Azimuth>().judged();
        assert_eq!(app.world().resource::<Reveal>().side().azimuth, judged, "update {update}");
    }
    assert!(turned > 300.0, "{turned}");
    // Turning alone never moves the figure, nor what it faces.
    app.world_mut().resource_mut::<ButtonInput<KeyCode>>().reset_all();
    app.update();
    let pose = |app: &mut App| {
        let mut query = app.world_mut().query::<&Explorer>();
        let explorer = query.single(app.world()).unwrap();
        (explorer.footing, explorer.heading)
    };
    let rest = pose(&mut app);
    for key in [KeyCode::KeyJ, KeyCode::KeyJ, KeyCode::KeyL, KeyCode::KeyK] {
        press(&mut app, key);
        assert_eq!(pose(&mut app), rest);
    }
    // And nothing goes on once the view has settled.
    let settled = camera_view(&mut app);
    for _ in 0..200 {
        app.update();
        assert_eq!(camera_view(&mut app), settled);
    }
}

#[test]
fn hiding_or_rebuilding_entities_changes_nothing_logical() {
    let mut app = legacy_app();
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
    let mut app = legacy_app();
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
    assert_eq!(world.stage(), Some(Stage::Demolition));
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

/// The cutaway owns transforms too. Once it wrote exact shapes back over the joints.
#[test]
fn flush_parts_stay_told_apart_on_screen() {
    let mut app = app();
    let check = |app: &mut App, when: &str| {
        let mut sections = app.world_mut().query::<(&Section, &Transform)>();
        let mut moved = 0;
        for (section, at) in sections.iter(app.world()) {
            if section.surface.is_none() {
                assert_eq!(*at, crate::projection::unit_box(&section.drawn), "{when}");
                moved += usize::from(section.drawn != section.bounds);
            }
        }
        assert!(moved > 50, "{when}: {moved} sections have a joint");
    };
    check(&mut app, "at startup");
    for key in [KeyCode::Digit7, KeyCode::Digit8, KeyCode::Digit9, KeyCode::Digit0] {
        hold(&mut app, key, 1);
        app.update();
        check(&mut app, "after a stage change");
    }
    for _ in 0..2 {
        hold(&mut app, KeyCode::F8, 1);
        app.update();
    }
    check(&mut app, "after the cutaway");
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
    let mut app = legacy_app();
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
    let mut app = legacy_app();
    place(&mut app, "lane/undercroft", 12.0, -20.0);
    let hidden = hidden_parts(&mut app);
    assert!(hidden.iter().any(|p| p.starts_with("great-bridge/near/brace/")), "{hidden:?}");
}

#[test]
fn framing_presets_change_only_the_camera() {
    let mut app = app();
    let feet = footing(&mut app);
    hold(&mut app, KeyCode::KeyC, 1);
    assert_eq!(camera_view(&mut app), player_view(feet.position, Lens::RAISED, ORIGINAL));
    hold(&mut app, KeyCode::KeyC, 1);
    assert_eq!(camera_view(&mut app), player_view(feet.position, Lens::P1, ORIGINAL));
    let own = Lens { distance: 40.0, pitch: 55.0, field_of_view: 24.0 };
    *app.world_mut().resource_mut::<Framing>() = Framing::Custom(own);
    app.update();
    let shown = |app: &mut App| {
        let mut query = app.world_mut().query::<&Projection>();
        let Projection::Perspective(lens) = query.single(app.world()).unwrap() else { panic!() };
        lens.fov.to_degrees()
    };
    assert!((shown(&mut app) - 24.0).abs() < 1e-3);
    hold(&mut app, KeyCode::KeyC, 1);
    assert!((shown(&mut app) - 28.0).abs() < 1e-3);
    hold(&mut app, KeyCode::KeyC, 1);
    hold(&mut app, KeyCode::KeyC, 1);
    assert_eq!(camera_view(&mut app), player_view(feet.position, own, ORIGINAL), "it comes back");
    assert_eq!(footing(&mut app), feet);
}

/// Every walkway, at its center and near each corner.
#[test]
fn the_figure_is_visible_all_over_the_district() {
    let mut app = legacy_app();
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
pub fn flaw_of_active_floor(app: &mut App) -> Option<String> {
    let surface = footing(app).surface;
    let mut query = app.world_mut().query::<(
        &Section,
        &MeshMaterial3d<SectionMaterial>,
        &MeshTag,
        Option<&RenderLayers>,
        &Visibility,
        Has<Hidden>,
    )>();
    let materials = app.world().resource::<Assets<SectionMaterial>>();
    let mut seen = 0;
    for (section, material, tag, layers, visibility, stale) in query.iter(app.world()) {
        if section.surface != Some(surface) {
            continue;
        }
        seen += 1;
        let material = &materials.get(&material.0).expect("sections are painted").base;
        let alpha = material.base_color.alpha();
        if material.alpha_mode != AlphaMode::Opaque || alpha < 1.0 {
            return Some(format!("drawn at {alpha}"));
        }
        if tag.value & 0xff != 0 {
            return Some("open to the shader".into());
        }
        if tag.value >> SLOT_SHIFT != 0 {
            return Some("part of a mass that gives way".into());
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
        let masking = app.world().resource::<OcclusionSettings>().masking();
        let mut entity = app.world_mut().entity_mut(entity);
        if masking.opens_locally() {
            entity.insert((Veil::OPEN, Slot(1), MeshTag::new(1 << SLOT_SHIFT | 0xffff)));
        } else {
            entity.insert((Hidden::gone(), SHADOW_ONLY));
        }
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
        let mut app = legacy_app();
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
    let mut app = legacy_app();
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
    for masking in [Masking::Legacy, Masking::Dissolve, Masking::Hybrid] {
        let mut app = app_with(masking);
        // The East Dock covers the end of the lane that passes behind it.
        place(&mut app, "lane/back-stairs", 21.0, -33.0);
        let dock = strate_core::id::SurfaceId::from_name("east-dock");
        conceal(&mut app, dock);
        app.world_mut().resource_mut::<ButtonInput<KeyCode>>().press(KeyCode::Digit4);
        app.update();
        assert_eq!(footing(&mut app).surface, dock);
        assert_eq!(flaw_of_active_floor(&mut app), None);
    }
}

#[test]
fn a_stage_change_that_moves_the_figure_shows_its_new_floor_at_once() {
    for masking in [Masking::Legacy, Masking::Dissolve, Masking::Hybrid] {
        let mut app = app_with(masking);
        hold(&mut app, KeyCode::Digit8, 1);
        place(&mut app, "foundry/loading-bay", -31.0, -2.0);
        let dock = strate_core::id::SurfaceId::from_name("west-dock");
        conceal(&mut app, dock);
        app.world_mut().resource_mut::<ButtonInput<KeyCode>>().press(KeyCode::Digit9);
        app.update();
        assert_eq!(footing(&mut app).surface, dock, "the loading bay is gone");
        assert_eq!(flaw_of_active_floor(&mut app), None);
    }
}

#[test]
fn a_rebuilt_projection_draws_the_active_floor_on_its_first_frame() {
    for masking in [Masking::Legacy, Masking::Dissolve, Masking::Hybrid] {
        let mut app = app_with(masking);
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
}

/// Every portal of the district, both ways, with the far side hidden beforehand.
#[test]
fn walking_through_any_portal_shows_the_next_floor_at_once() {
    let modes = [Masking::Legacy, Masking::Dissolve, Masking::Hybrid];
    let reference = modes.map(|masking| (Layout::Reference, masking));
    for (layout, masking) in reference.into_iter().chain([(Layout::Scale, Masking::Hybrid)]) {
        let mut app = app_in(layout, masking);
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
}

/// Straddling a joint, the next floor is drawn under the feet but not over its whole length.
#[test]
fn a_joint_keeps_the_floor_on_both_sides() {
    let mut app = legacy_app();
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
    let mut app = legacy_app();
    place(&mut app, "lane/underpass", 3.0, -3.0);
    conceal(&mut app, strate_core::id::SurfaceId::from_name("great-bridge"));
    let before = hidden_sections_of(&mut app, "great-bridge");
    app.update();
    assert_eq!(hidden_sections_of(&mut app, "great-bridge"), before);
}

#[test]
fn layers_set_by_other_features_survive_the_restoration() {
    let mut app = legacy_app();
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
                let space = room(world.structure.solids(), node);
                assert!(space > district_demo::BODY.radius - 0.03, "{name}: {node} at {space} m");
            }
        }
    }
}

/// The part a section was cut from, unless it is a floor.
fn solid(app: &App, section: &Section) -> Option<OrientedBox> {
    let structure = &app.world().resource::<LogicalWorld>().0.structure;
    structure.part(section.part).filter(|p| p.surface.is_none()).map(|p| p.shape)
}

/// The largest share the shader would remove from a section, before its own strength.
fn opening(app: &App, eye: Vec3, section: &Section, veil: &Veil) -> f32 {
    let radii = app.world().resource::<DissolveSettings>().radii(1.0);
    let radii = radii.map(|r| r * (1.0 + (TIGHT - 1.0) * veil.tightness()));
    let lobes: Vec<_> = app.world().resource::<Region>().lobes().collect();
    let points = skin(&section.bounds);
    let solid = solid(app, section);
    let lobes = served(&lobes, bulk(&section.bounds));
    let share = |(l, p): (&Lobe, &Vec3)| l.opening(eye, *p, solid.as_ref(), radii);
    let all = lobes.iter().flat_map(|l| points.iter().map(move |p| (l, p))).map(share);
    all.fold(0.0, f32::max)
}

/// Sections in front of the figure that are not ready when the opening reaches them, and parts
/// whose sections differ, which would show an outline.
fn unready_sections(app: &mut App) -> Vec<String> {
    let eye = camera_view(app).translation;
    let feet = footing(app);
    let explorer = app.world_mut().query::<&Explorer>().single(app.world()).unwrap();
    let targets = sight_targets(explorer);
    let mut query = app.world_mut().query::<(&Section, &Veil)>();
    let world = &app.world().resource::<LogicalWorld>().0;
    let ground = Ground::under(&world.map, feet);
    let concerned = query.iter(app.world()).filter(|(section, _)| {
        let near = section.bounds.center.distance(feet.position) < 25.0;
        near && bulk(&section.bounds) != Bulk::Thin && !ground.holds(section)
    });
    let concerned: Vec<_> = concerned.collect();
    let strongest = |section: &Section| {
        let same = concerned.iter().filter(|(s, _)| s.part == section.part);
        same.map(|(_, veil)| veil.strength()).fold(0.0, f32::max)
    };
    let mut unready = Vec::new();
    for (section, veil) in &concerned {
        let part = world.structure.part(section.part).unwrap();
        let hides = targets[..3].iter().any(|t| part.shape.meets_segment(*t, eye, 0.0));
        let expected = if hides { 1.0 } else { strongest(section) };
        if veil.strength() < expected - 1e-3 && opening(app, eye, section, veil) > 0.02 {
            unready.push(format!("{} at {} of {expected}", part.name, veil.strength()));
        }
    }
    unready
}

fn centers(app: &App) -> Vec<(String, Vec2)> {
    let map = &app.world().resource::<LogicalWorld>().0.map;
    map.surfaces().iter().map(|s| (s.name.clone(), s.boundary.center())).collect()
}

#[test]
fn every_section_the_opening_reaches_is_a_candidate() {
    let mut app = app();
    for (surface, at) in centers(&app) {
        place(&mut app, &surface, at.x, at.y);
        assert_eq!(unready_sections(&mut app), Vec::<String>::new(), "on {surface}");
    }
}

/// Otherwise the outline of a section would show while it eases in.
fn assert_sections_are_ready_before_a_walk_reaches_them(rate: f32, easing: RegionSettings) {
    let mut app = app();
    app.insert_resource(easing);
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f32(1.0 / rate)));
    place(&mut app, "lane/bend", 3.0, -10.5);
    app.world_mut().insert_resource(Autopilot);
    app.world_mut().resource_mut::<Intent>().direction = Vec2::Y;
    for frame in 0..(2.5 * rate) as u32 {
        app.update();
        // The route turns at the start. It opens together with its sections.
        if frame as f32 > (0.3 + easing.timing.fade_out) * rate {
            assert_eq!(unready_sections(&mut app), Vec::<String>::new(), "{rate} Hz, {frame}");
        }
    }
}

#[test]
fn sections_are_ready_before_a_walk_reaches_them_at_30_hz() {
    assert_sections_are_ready_before_a_walk_reaches_them(30.0, default());
}

/// The tuning panel allows much slower transitions than the default.
#[test]
fn sections_are_ready_before_a_walk_reaches_them_with_a_slow_fade() {
    let mut slow = RegionSettings::default();
    slow.timing.fade_out = 0.8;
    assert_sections_are_ready_before_a_walk_reaches_them(30.0, slow);
}

#[test]
fn sections_are_ready_before_a_walk_reaches_them_at_60_hz() {
    assert_sections_are_ready_before_a_walk_reaches_them(60.0, default());
}

#[test]
fn sections_are_ready_before_a_walk_reaches_them_at_120_hz() {
    assert_sections_are_ready_before_a_walk_reaches_them(120.0, default());
}

/// The body stays in sight everywhere: whatever crosses the sight line is fully open there.
#[test]
fn the_shader_opens_everything_in_front_of_the_body() {
    assert_the_body_is_in_sight(app());
}

/// The same once whole masses have left the view, across the section at human scale.
#[test]
fn what_the_verdicts_leave_opens_in_front_of_the_body() {
    assert_the_body_is_in_sight(app_in(Layout::Scale, Masking::Hybrid));
}

fn assert_the_body_is_in_sight(mut app: App) {
    let mut blocked = Vec::new();
    for (surface, at) in centers(&app) {
        place(&mut app, &surface, at.x, at.y);
        let eye = camera_view(&mut app).translation;
        let explorer = app.world_mut().query::<&Explorer>().single(app.world()).unwrap();
        let target = sight_targets(explorer)[1];
        let radii = app.world().resource::<DissolveSettings>().radii(1.0);
        let lobes: Vec<_> = app.world().resource::<Region>().lobes().collect();
        let mut query = app.world_mut().query::<(&Section, &Veil, &Slot)>();
        for (section, veil, slot) in query.iter(app.world()) {
            // What gives way as a whole is judged with the verdicts.
            if slot.0 != 0
                || bulk(&section.bounds) == Bulk::Thin
                || !section.bounds.meets_segment(target, eye, 0.0)
            {
                continue;
            }
            let radii = radii.map(|r| r * (1.0 + (TIGHT - 1.0) * veil.tightness()));
            // The point where the sight line enters the section, seen from the body.
            let enters =
                (1..600).map(|i| target + (eye - target).normalize() * i as f32 * 0.05).find(|p| {
                    let local = section.bounds.rotation.inverse() * (*p - section.bounds.center);
                    local.abs().cmple(section.bounds.half + 0.03).all()
                });
            let Some(point) = enters else { continue };
            let solid = solid(&app, section);
            let open = served(&lobes, bulk(&section.bounds))
                .iter()
                .map(|l| l.opening(eye, point, solid.as_ref(), radii))
                .fold(0.0, f32::max);
            if open * veil.strength() < 0.99 {
                blocked.push(format!(
                    "{surface}: {:?} open {open} strength {}",
                    section.bounds,
                    veil.strength()
                ));
            }
        }
    }
    assert!(blocked.is_empty(), "{blocked:#?}");
}

/// The way ahead runs along the parapet, but a narrow beam hides no route.
#[test]
fn a_slender_parapet_never_opens_for_the_way_ahead() {
    let mut app = app();
    app.world_mut().query::<&mut Explorer>().single_mut(app.world_mut()).unwrap().heading = Vec2::Y;
    place(&mut app, "great-bridge", 3.0, -3.0);
    let eye = camera_view(&mut app).translation;
    let lobes: Vec<_> = app.world().resource::<Region>().lobes().collect();
    let mut query = app.world_mut().query::<(&Section, &Veil)>();
    let world = &app.world().resource::<LogicalWorld>().0;
    let parapet = |s: &Section| {
        world.structure.part(s.part).unwrap().name.starts_with("great-bridge/near/top")
    };
    let radii = app.world().resource::<DissolveSettings>().radii(1.0).map(|r| r * TIGHT);
    let mut ahead: f32 = 0.0;
    for (section, veil) in query.iter(app.world()).filter(|(s, _)| parapet(s)) {
        let reached = |lobe: &Lobe| {
            skin(&section.bounds)
                .iter()
                .map(|p| lobe.opening(eye, *p, None, radii))
                .fold(0.0, f32::max)
        };
        let (body, way) = (reached(&lobes[0]), lobes[1..].iter().map(reached).fold(0.0, f32::max));
        assert!(opening(&app, eye, section, veil) <= body + 1e-3, "only the body opens it");
        ahead = ahead.max(way - body);
    }
    assert!(ahead > 0.5, "the way ahead does run behind the parapet: {ahead}");
}

/// Shadow maps and other views keep every section: only the tag of a section changes.
#[test]
fn opening_adds_no_material_and_hides_no_entity() {
    let mut app = app();
    let materials = |app: &App| app.world().resource::<Assets<SectionMaterial>>().len();
    let before = materials(&app);
    place(&mut app, "lane/undercroft", 12.0, -20.0);
    walk_toward(&mut app, Vec2::NEG_Y, 60);
    assert_eq!(materials(&app), before);
    let mut query =
        app.world_mut().query::<(&Opacity, &Veil, Option<&RenderLayers>, Has<Hidden>)>();
    let mut open = 0;
    for (opacity, veil, layers, hidden) in query.iter(app.world()) {
        assert!(*opacity == Opacity::FULL && layers.is_none() && !hidden);
        open += usize::from(veil.strength() > 0.0);
    }
    assert!(open > 0);
}

/// The same walk, with the view masked in every way.
#[test]
fn masking_never_changes_the_walk() {
    let walk = |masking| {
        let mut app = app_with(masking);
        place(&mut app, "lane/bend", 3.0, -10.5);
        let mut trace = Vec::new();
        for (direction, frames) in
            [(Vec2::Y, 90), (Vec2::NEG_Y, 40), (Vec2::ONE.normalize(), 40), (Vec2::ZERO, 10)]
        {
            for _ in 0..frames {
                walk_toward(&mut app, direction, 1);
                trace.push(footing(&mut app));
            }
        }
        let world = &app.world().resource::<LogicalWorld>().0;
        let parts: Vec<_> = world.structure.parts().map(|p| p.id).collect();
        (trace, world.map.revision(), world.map.portals().to_vec(), parts)
    };
    let reference = walk(Masking::Off);
    assert_eq!(walk(Masking::Legacy), reference);
    assert_eq!(walk(Masking::Dissolve), reference);
    assert_eq!(walk(Masking::Hybrid), reference);
}

#[test]
fn switching_techniques_leaves_nothing_behind() {
    let mut app = app();
    place(&mut app, "lane/bend", 3.0, -10.5);
    let marks = |app: &mut App| {
        let mut query = app.world_mut().query::<(&MeshTag, Has<Hidden>)>();
        let tagged = query.iter(app.world()).filter(|(tag, _)| tag.value != 0).count();
        (tagged > 0, query.iter(app.world()).any(|(_, hidden)| hidden))
    };
    let settle = |app: &mut App| (0..60).for_each(|_| app.update());
    settle(&mut app);
    assert_eq!(marks(&mut app), (true, false));
    hold(&mut app, KeyCode::F9, 1);
    settle(&mut app);
    assert_eq!(marks(&mut app), (false, true), "legacy");
    hold(&mut app, KeyCode::F4, 1);
    settle(&mut app);
    assert_eq!(marks(&mut app), (false, false), "off");
    hold(&mut app, KeyCode::F4, 1);
    hold(&mut app, KeyCode::F9, 1);
    settle(&mut app);
    assert!(rows(&app) > 0, "whole masses give way");
    hold(&mut app, KeyCode::F9, 1);
    settle(&mut app);
    assert_eq!((rows(&app), slotted(&mut app).len()), (0, 0));
    assert_eq!(marks(&mut app), (true, false), "back to the shader");
    // The inspection view shows whole buildings, then the figure is in sight again at once.
    hold(&mut app, KeyCode::F2, 1);
    assert_eq!(marks(&mut app), (false, false), "inspection");
    app.world_mut().resource_mut::<ButtonInput<KeyCode>>().press(KeyCode::F1);
    app.update();
    assert_eq!(unready_sections(&mut app), Vec::<String>::new());
}

fn rows(app: &App) -> usize {
    app.world().resource::<Reveal>().shown().count()
}

/// Names of the parts that read a row of the table, with that row.
fn slotted(app: &mut App) -> Vec<(String, u16)> {
    let mut query = app.world_mut().query::<(&Section, &Slot)>();
    let structure = &app.world().resource::<LogicalWorld>().0.structure;
    let used = query.iter(app.world()).filter(|(_, slot)| slot.0 != 0);
    used.map(|(s, slot)| (structure.part(s.part).unwrap().name.clone(), slot.0)).collect()
}

pub fn row_of(app: &mut App, name: &str) -> Option<Row> {
    let slot = slotted(app).into_iter().find(|(part, _)| part == name)?.1;
    app.world().resource::<Reveal>().shown().find(|row| row.slot == slot)
}

#[test]
fn entering_a_room_opens_it_and_leaving_closes_it() {
    let mut app = app_with(Masking::Hybrid);
    place(&mut app, "lower-plaza", 14.0, 24.0);
    let roof = "toll-house/hall/ceiling/1/1";
    assert!(row_of(&mut app, roof).is_none(), "seen from the far side of the plaza");
    place(&mut app, "house/hall", 35.0, 18.0);
    assert_eq!(
        row_of(&mut app, roof).map(|r| r.planes),
        Some([Stand::Gone.plane(); 2]),
        "a cut settles at once"
    );
    // The near wall stops at the common height above the floor of the hall, or right under the
    // ledge at the same height.
    let wall = row_of(&mut app, "toll-house/hall/wall/east").unwrap();
    let [low, high] = wall.planes;
    assert_eq!((low, low.xy()), (high, Vec2::ZERO));
    assert!((1.78..=1.8).contains(&low.z), "{low}");
    place(&mut app, "lower-plaza", 14.0, 24.0);
    assert!(row_of(&mut app, roof).is_none());
}

#[test]
fn walls_beside_a_stair_are_cut_along_its_slope() {
    let mut app = app_with(Masking::Hybrid);
    place(&mut app, "house/lower-stairs", 39.0, 6.0);
    let world = &app.world().resource::<LogicalWorld>().0;
    let flight = world.map.surface_named("house/lower-stairs").unwrap();
    let (slope, origin) = (flight.gradient(), flight.height_at(Vec2::ZERO) + 1.8);
    assert!(slope.length() > 0.1, "a real slope");
    let expected = slope.extend(origin);
    let planes: Vec<Vec3> =
        app.world().resource::<Reveal>().shown().map(|row| row.planes[1]).collect();
    assert!(planes.iter().any(|p| p.distance(expected) < 1e-3), "{expected} in {planes:?}");
}

#[test]
fn details_give_way_with_their_mass() {
    let mut app = app_with(Masking::Hybrid);
    place(&mut app, "house/hall", 35.0, 18.0);
    let slots = slotted(&mut app);
    let slot = |name: &str| slots.iter().find(|(n, _)| n == name).map(|(_, slot)| *slot);
    let mass = slot("toll-house/lodging");
    assert!(mass.is_some());
    for i in 0..=6 {
        assert_eq!(slot(&format!("toll-house/lodging/skin/east/pilaster/{i}")), mass);
    }
    // These run along the storey below, which is only cut.
    assert!(slot("toll-house/lodging/base/skin/east/pilaster/3").is_some());
}

#[test]
fn a_rebuilt_projection_keeps_giving_way() {
    let mut app = app_with(Masking::Hybrid);
    place(&mut app, "upper-nave", -21.0, -21.0);
    let before = slotted(&mut app);
    app.world_mut().resource_mut::<LogicalWorld>().set_changed();
    app.update();
    assert_eq!(slotted(&mut app), before);
    for (key, name) in [(KeyCode::Digit8, "second"), (KeyCode::Digit9, "third")] {
        hold(&mut app, key, 1);
        let reveal = app.world().resource::<Reveal>();
        let used: Vec<u16> = reveal.shown().map(|r| r.slot).collect();
        assert_eq!(reveal.overflow, 0);
        assert!(!used.is_empty(), "{name}");
        assert!(slotted(&mut app).iter().all(|(_, slot)| used.contains(slot)), "{name}");
        assert_eq!(flaw_of_active_floor(&mut app), None);
    }
}

#[test]
fn turning_back_reverses_a_transition_where_it_stands() {
    let mut app = app_with(Masking::Hybrid);
    let roof = "toll-house/lobby/ceiling/1/0";
    place(&mut app, "house/hall", 36.0, 18.0);
    let mut last = 0.0;
    let mut course = Vec::new();
    // Toward the lobby, back to the far end before its ceiling is gone, then a while at rest.
    for (direction, frames) in
        [(Vec2::NEG_Y, 30), (Vec2::Y, 30), (Vec2::NEG_Y, 10), (Vec2::Y, 75), (Vec2::ZERO, 80)]
    {
        for _ in 0..frames {
            walk_toward(&mut app, direction, 1);
            let removal = row_of(&mut app, roof).map_or(0.0, |row| match row.planes {
                [low, high] if low == high => f32::from(low == Stand::Gone.plane()),
                _ => row.gone,
            });
            assert!((removal - last).abs() < 0.12, "jumps from {last} to {removal}");
            last = removal;
            course.push(removal);
        }
    }
    assert!(course.iter().any(|r| *r > 0.3), "it did start");
    assert_eq!(last, 0.0, "whole again");
}

#[test]
fn nothing_changes_while_standing_still() {
    assert_rest(
        app_with(Masking::Hybrid),
        &[
            ("upper-nave", -21.0, -21.0),
            ("gallery", 27.0, 0.0),
            ("house/courtyard", 35.5, -5.5),
            ("lane/undercroft", 12.0, -20.0),
            ("lane/pump-room", 7.5, -10.0),
            ("street/terrace", 22.0, 0.5),
        ],
    );
}

#[test]
fn nothing_changes_while_standing_still_at_human_scale() {
    let scene = Scene::of(Layout::Scale);
    let places: Vec<_> = scene.places().map(|(_, floor, at, _)| (floor, at.x, at.y)).collect();
    assert_rest(app_in(Layout::Scale, Masking::Hybrid), &places);
}

fn assert_rest(mut app: App, places: &[(&str, f32, f32)]) {
    for &(surface, x, z) in places {
        place(&mut app, surface, x, z);
        (0..60).for_each(|_| app.update());
        let state = |app: &mut App| {
            let rows: Vec<Row> = app.world().resource::<Reveal>().shown().collect();
            (slotted(app), rows)
        };
        let before = state(&mut app);
        (0..120).for_each(|_| app.update());
        assert_eq!(state(&mut app), before, "{surface}");
    }
}

#[test]
fn the_table_has_room_for_every_place() {
    for layout in Layout::ALL {
        assert_room_in_the_table(app_in(layout, Masking::Hybrid));
    }
}

fn assert_room_in_the_table(mut app: App) {
    let district = app.world().resource::<LogicalWorld>().0.clone();
    let mut most = 0;
    for surface in district.map.surfaces() {
        let at = surface.boundary.center();
        place(&mut app, &surface.name.clone(), at.x, at.y);
        assert_eq!(app.world().resource::<Reveal>().overflow, 0, "{}", surface.name);
        most = most.max(rows(&app));
    }
    // A storey that closes while another opens needs a few more.
    assert!((20..reveal::SLOTS * 2 / 3).contains(&most), "room to spare: {most}");
}

/// What the shader makes of the solids around the figure.
#[derive(Debug, Default)]
struct Openings {
    /// Solids opened although no line of sight to a target comes near them.
    needless: Vec<String>,
    /// The same, had the side of the wall on which a target stands been ignored.
    tempting: usize,
    /// Solids opened right where they cross a line of sight.
    needed: usize,
}

fn openings(app: &mut App) -> Openings {
    let eye = camera_view(app).translation;
    let radii = app.world().resource::<DissolveSettings>().radii(1.0);
    let lobes: Vec<Lobe> = app.world().resource::<Region>().lobes().collect();
    let targets: Vec<Vec3> = lobes
        .iter()
        .flat_map(|l| (0..5).map(|i| l.ends[0].lerp(l.ends[1], i as f32 / 4.0)))
        .collect();
    let mut found = Openings::default();
    let mut query = app.world_mut().query::<(&Section, &Veil)>();
    let structure = &app.world().resource::<LogicalWorld>().0.structure;
    for (section, veil) in query.iter(app.world()) {
        let far = section.bounds.center.distance(targets[0]) > 14.0;
        let Some(solid) =
            solid(app, section).filter(|_| !far && bulk(&section.bounds) == Bulk::Massive)
        else {
            continue;
        };
        let largest = |solid: Option<&OrientedBox>| {
            let points = skin(&section.bounds);
            let all = lobes.iter().flat_map(|l| points.iter().map(move |p| (l, p)));
            all.map(|(l, p)| l.opening(eye, *p, solid, radii)).fold(0.0, f32::max)
        };
        let opened = largest(Some(&solid)) * veil.strength();
        if targets.iter().any(|t| solid.meets_segment(*t, eye, 0.0)) {
            found.needed += usize::from(opened > 0.9);
        } else if stands_behind(&solid, eye, &targets) {
            found.tempting += usize::from(largest(None) > 0.5);
            if opened > 0.02 {
                let name = &structure.part(section.part).unwrap().name;
                found.needless.push(format!("{name}: {opened}"));
            }
        }
    }
    found
}

/// Whether a plane through one side of a solid leaves the eye and every target in front of it.
pub fn stands_behind(solid: &OrientedBox, eye: Vec3, targets: &[Vec3]) -> bool {
    let corners = solid.corners();
    solid.axes().into_iter().flat_map(|axis| [axis, -axis]).any(|out| {
        let front = corners.iter().map(|c| c.dot(out)).fold(f32::MIN, f32::max);
        targets.iter().chain([&eye]).all(|p| p.dot(out) > front + 0.3)
    })
}

pub fn face(app: &mut App, surface: &str, at: [f32; 2], heading: Vec2) {
    app.world_mut().query::<&mut Explorer>().single_mut(app.world_mut()).unwrap().heading = heading;
    place(app, surface, at[0], at[1]);
}

/// Straight up the screen, toward the walls that stand behind the figure.
const AWAY: Vec2 = Vec2::NEG_ONE;

#[test]
fn a_wall_behind_the_figure_stays_whole_whatever_it_faces() {
    for masking in [Masking::Dissolve, Masking::Hybrid] {
        let mut app = app_with(masking);
        for (case, surface, at) in [
            ("a wall", "house/rear-arcade", [33.0, -12.0]),
            ("a dead end", "lane/sump", [12.0, -27.0]),
            ("beside a doorway", "gallery", [30.0, 0.0]),
            ("a corner of a courtyard", "house/courtyard", [33.0, -3.0]),
            ("a tall core", "upper-nave", [-27.0, -18.0]),
        ] {
            let mut tempting = 0;
            for heading in [AWAY, Vec2::ONE, Vec2::NEG_X, Vec2::NEG_Y] {
                face(&mut app, surface, at, heading);
                let found = openings(&mut app);
                assert!(found.needless.is_empty(), "{masking:?}, {case}, {heading}: {found:?}");
                tempting += found.tempting;
            }
            // The hybrid mode opens for the body only, which fewer walls come close to.
            let safe = masking == Masking::Hybrid;
            assert!(safe || tempting > 0, "{case}: no wall was at risk");
        }
    }
}

#[test]
fn no_wall_of_the_district_opens_without_hiding_anything() {
    // The hybrid mode removes most masses in the way before anything has to open.
    for (masking, enough) in [(Masking::Dissolve, 100), (Masking::Hybrid, 15)] {
        let mut app = app_with(masking);
        let mut needed = 0;
        for (surface, at) in centers(&app) {
            for heading in [AWAY, Vec2::X, Vec2::Y] {
                face(&mut app, &surface, at.to_array(), heading);
                let found = openings(&mut app);
                assert!(found.needless.is_empty(), "{masking:?}, {surface}, {heading}: {found:?}");
                needed += found.needed;
            }
        }
        assert!(needed > enough, "{masking:?}: what does hide the way still opens: {needed}");
    }
}

/// Climbing, going down, and passing under the bridge, with the walls checked on the way.
#[test]
fn walls_stay_whole_along_slopes_and_under_the_bridge() {
    for (surface, at, direction) in [
        ("street/terrace", [22.0, 0.5], Vec2::NEG_Y),
        ("lane/descent", [9.5, 5.0], Vec2::NEG_X),
        ("lane/underpass", [3.0, 0.0], Vec2::NEG_Y),
    ] {
        let mut app = app_with(Masking::Dissolve);
        face(&mut app, surface, at, direction);
        let start = footing(&mut app).position;
        for _ in 0..6 {
            walk_toward(&mut app, direction, 20);
            let found = openings(&mut app);
            assert!(found.needless.is_empty(), "{surface}: {found:?}");
        }
        assert!(footing(&mut app).position.distance(start) > 3.0, "{surface}: it walks");
    }
}

/// A closed gate ends the route, and nothing opens to show what lies behind it.
#[test]
fn facing_a_closed_gate_opens_nothing_behind_it() {
    let mut app = app_with(Masking::Dissolve);
    hold(&mut app, KeyCode::F6, 1);
    face(&mut app, "street/terrace", [22.0, 0.5], Vec2::NEG_Y);
    for heading in [Vec2::NEG_Y, AWAY, Vec2::Y] {
        face(&mut app, "street/terrace", [22.0, 0.5], heading);
        let found = openings(&mut app);
        assert!(found.needless.is_empty(), "{heading}: {found:?}");
    }
}

/// The pass of the older modes runs once after every switch, to restore what it had hidden. It
/// used to report the figure as lost on the first frame, behind masses already on their way out.
#[test]
fn opening_a_layout_reports_no_defect() {
    for layout in [Layout::Reference, Layout::Scale] {
        for masking in [Masking::Dissolve, Masking::Hybrid] {
            let app = app_in(layout, masking);
            let sight = app.world().resource::<Sight>();
            assert!(sight.defects.is_empty(), "{layout:?}, {masking:?}: {:?}", sight.defects);
        }
    }
}

/// Real frames never last exactly as long as one another. Once the figure stands still, the
/// image must not depend on it.
#[test]
fn nothing_moves_at_rest_when_frames_vary_in_length() {
    let mut app = app_with(Masking::Hybrid);
    // Far from the origin, where rounding is coarse enough to matter.
    for (surface, x, z) in [("street/terrace", 22.0, 0.5), ("lane/descent", 9.5, 5.0)] {
        place(&mut app, surface, x, z);
        for direction in [Vec2::NEG_Y, Vec2::new(-0.6, 0.8)] {
            walk_toward(&mut app, direction, 30);
            app.world_mut().resource_mut::<Intent>().direction = Vec2::ZERO;
            let mut settled = None;
            for update in 0..900_u32 {
                let scattered = u64::from(update.wrapping_mul(2_654_435_769) >> 16) % 1200;
                let step = Duration::from_micros(16_066 + scattered);
                app.insert_resource(TimeUpdateStrategy::ManualDuration(step));
                app.update();
                let mut body = app.world_mut().query_filtered::<&Transform, With<Explorer>>();
                let body = *body.single(app.world()).unwrap();
                let pose = (camera_view(&mut app), body);
                // Every transition is over after two seconds.
                if update > 120 {
                    let expected = *settled.get_or_insert(pose);
                    assert_eq!(pose, expected, "{surface}, {direction}, update {update}");
                }
            }
            let at = footing(&mut app).position;
            let view = player_view(at, app.world().resource::<Framing>().lens(), ORIGINAL);
            assert_eq!(camera_view(&mut app), view, "the camera ends where it aims");
        }
    }
}

/// Two systems that share data without an order run either way round. The picture then differs
/// from one run to the next, by a frame that shows an outdated decision.
#[test]
fn systems_that_share_data_have_an_order() {
    let mut app = app_with(Masking::Hybrid);
    // Measurements, and storage for meshes that nobody else touches.
    let harmless = [TypeId::of::<Costs>(), TypeId::of::<Assets<Mesh>>()];
    app.world_mut().schedule_scope(Update, |world, schedule| {
        // Release builds of Bevy keep no names. The rank in the schedule and the shared types
        // are enough to find the pair: `--features bevy/debug` names both.
        let ranks: HashMap<_, _> =
            schedule.systems().unwrap().enumerate().map(|(i, (key, _))| (key, i)).collect();
        let info = |id: &ComponentId| world.components().get_info(*id).unwrap();
        let conflicts = schedule.graph().conflicting_systems().iter();
        let found: Vec<String> = conflicts
            .filter(|(.., data)| {
                data.iter().any(|id| !info(id).type_id().is_some_and(|t| harmless.contains(&t)))
            })
            .map(|(a, b, data)| {
                let data: Vec<String> = data.iter().map(|id| info(id).name().to_string()).collect();
                format!("{} and {}: {data:?}", ranks[a], ranks[b])
            })
            .collect();
        assert!(found.is_empty(), "{} {found:#?}", found.len());
    });
}

/// A report is only worth sending if it brings the same view back, on a machine whose frames
/// have nothing in common with the first one.
#[test]
fn a_report_brings_back_the_walk_the_view_and_the_masses() {
    for (layout, surface, at, direction) in [
        (Layout::Reference, "lower-plaza", [20.0, 20.0], Vec2::NEG_X),
        (Layout::Reference, "street/terrace", [22.0, 0.5], Vec2::NEG_Y),
        (Layout::Scale, "low/street", [10.0, 3.0], Vec2::new(0.8, -0.6)),
    ] {
        let mut app = app_in(layout, Masking::Hybrid);
        app.insert_resource(Autopilot).add_plugins(trail::plugin);
        place(&mut app, surface, at[0], at[1]);
        let pace = |app: &mut App, update: u32| {
            let scattered = u64::from(update.wrapping_mul(2_654_435_769) >> 16) % 9000;
            let step = Duration::from_micros(12_000 + scattered);
            app.insert_resource(TimeUpdateStrategy::ManualDuration(step));
            app.update();
        };
        let start = footing(&mut app).position;
        // Turns while it walks, then on the spot, then back and forth. The last side is no diagonal.
        for (leg, (sign, turn, closer)) in [
            (1.0, 0.0, 0.0),
            (-1.0, 1.3, 0.04),
            (0.0, -2.9, 0.0),
            (1.0, 4.1, -0.02),
            (0.0, 0.7, 0.021),
        ]
        .into_iter()
        .enumerate()
        {
            app.world_mut().resource_mut::<Intent>().direction = direction * sign;
            for update in 0..40 {
                let mut azimuth = app.world_mut().resource_mut::<Azimuth>();
                let next = azimuth.at(azimuth.degrees() + turn);
                azimuth.set_if_neq(next);
                let mut zoom = app.world_mut().resource_mut::<Zoom>();
                let next = zoom.at(zoom.offset() - closer);
                zoom.set_if_neq(next);
                pace(&mut app, leg as u32 * 40 + update);
            }
        }
        let zoom = *app.world().resource::<Zoom>();
        assert!(zoom.offset() < -1.5, "{zoom:?}");
        let side = *app.world().resource::<Azimuth>();
        assert!((side.degrees() - 173.0).abs() < 0.01, "{side:?}");
        assert!(footing(&mut app).position.distance(start) > 0.5, "{surface}: it walks");
        let report = app
            .world_mut()
            .run_system_once(|scenery: Scenery| scenery.report(Vec::new(), UVec2::new(1600, 900)))
            .unwrap();
        let (read, district) = Report::read(&report.to_string()).unwrap();

        let mut again = app_in(layout, Masking::Dissolve);
        again.insert_resource(LogicalWorld(district));
        again.add_plugins(replay::plugin(read, false));
        // A study plays the same walk once for each variant.
        for pass in 0..2 {
            for _ in 0..240 {
                again.update();
            }
            assert_eq!(*again.world().resource::<Azimuth>(), side);
            assert_eq!(*again.world().resource::<Zoom>(), zoom);
            let mut replay = again.world_mut().resource_mut::<Replay>();
            let outcome = replay.outcome().expect("it ends");
            assert!(outcome.is_faithful(), "{surface}, pass {pass}: {outcome}");
            replay.rewind();
        }
    }
}

/// Pairs of visible faces where the cut of one mass lies in the natural top of another part.
fn cuts_in_a_natural_top(app: &mut App) -> Vec<String> {
    let world = &app.world().resource::<LogicalWorld>().0;
    let structure = world.structure.clone();
    let planes: HashMap<u16, Row> =
        app.world().resource::<Reveal>().shown().map(|row| (row.slot, row)).collect();
    let mut query = app.world_mut().query::<(&Section, &Slot)>();
    let mut sections: HashMap<_, Vec<_>> = HashMap::new();
    for (section, slot) in query.iter(app.world()) {
        let row = planes.get(&slot.0).copied();
        if row.is_none_or(|row| row.planes[1] != Stand::Gone.plane()) {
            sections
                .entry(section.part)
                .or_default()
                .push((section.drawn, row.map(|r| r.planes[1])));
        }
    }
    let level = |plane: Vec3, at: Vec2| plane.xy().dot(at) + plane.z;
    let mut out = Vec::new();
    for (part, pieces) in &sections {
        for (piece, plane) in pieces {
            let (Some(plane), Some(ground)) = (plane, piece.footprint()) else { continue };
            let bounds = piece.bounds();
            for other in structure.solids().parts_near(&bounds, 0.01) {
                for (near, own) in sections.get(&other).into_iter().flatten() {
                    let (Some(shared), Some(top)) =
                        (near.footprint().and_then(|f| f.intersection(&ground)), top_of(near))
                    else {
                        continue;
                    };
                    let tied = shared.area() > 1e-4
                        && shared.points().iter().all(|&at| {
                            let cut = level(*plane, at);
                            let natural = own.is_none_or(|p| level(p, at) > level(top, at) + 0.005);
                            natural
                                && (bounds.min.y..bounds.max.y).contains(&cut)
                                && (cut - level(top, at)).abs() < 0.002
                        });
                    if tied {
                        let name = |id| structure.part(id).unwrap().name.clone();
                        out.push(format!("{} in {}", name(*part), name(other)));
                    }
                }
            }
        }
    }
    out.sort();
    out.dedup();
    out
}

/// A wall cut at sill height next to a sill used to share its plane, and both fought for it.
#[test]
fn no_cut_lies_in_the_natural_top_of_a_neighbor() {
    let mut found = Vec::new();
    for layout in [Layout::Reference, Layout::Scale] {
        let mut app = app_in(layout, Masking::Hybrid);
        let tour = Tour { everywhere: true, ..Tour::default() };
        for spot in tour.spots(&app.world().resource::<LogicalWorld>().0) {
            let mut query = app.world_mut().query::<&mut Explorer>();
            let mut explorer = query.single_mut(app.world_mut()).unwrap();
            (explorer.footing, explorer.heading) = (spot.footing, spot.heading);
            app.world_mut().resource_mut::<Tracking>().snap();
            app.world_mut().resource_mut::<Region>().forget();
            app.update();
            let ties = cuts_in_a_natural_top(&mut app);
            found.extend(ties.into_iter().map(|tie| format!("{}: {tie}", spot.name)));
        }
    }
    assert!(found.is_empty(), "{} {found:#?}", found.len());
}
