//! Unobtrusive readout and optional overlays.

use bevy::prelude::*;

use crate::LogicalWorld;
use crate::camera::ViewMode;
use crate::display::DisplayMode;
use crate::explorer::Explorer;
use crate::occlusion::{Hidden, OcclusionSettings};
use crate::schedule::Phase;

#[derive(Component)]
struct Readout;

#[derive(Resource, Default)]
struct Overlays {
    routes: bool,
}

pub fn plugin(app: &mut App) {
    app.init_resource::<Overlays>()
        .add_systems(Startup, spawn)
        .add_systems(Update, (toggle, draw_walkways))
        .add_systems(Update, refresh.after(Phase::Occlude));
}

fn spawn(mut commands: Commands) {
    commands.spawn((
        Readout,
        Text::default(),
        TextFont::from_font_size(13.0),
        TextColor(Color::srgba(1.0, 1.0, 1.0, 0.8)),
        Node {
            position_type: PositionType::Absolute,
            top: px(12),
            left: px(14),
            padding: UiRect::axes(px(10), px(6)),
            ..default()
        },
        BackgroundColor(Color::srgba(0.06, 0.08, 0.1, 0.72)),
    ));
}

fn toggle(
    keys: Res<ButtonInput<KeyCode>>,
    mut overlays: ResMut<Overlays>,
    mut occlusion: ResMut<OcclusionSettings>,
) {
    if keys.just_pressed(KeyCode::F4) {
        occlusion.enabled = !occlusion.enabled;
    }
    if keys.just_pressed(KeyCode::F5) {
        overlays.routes = !overlays.routes;
    }
}

fn refresh(
    world: Res<LogicalWorld>,
    mode: Res<ViewMode>,
    display: Res<DisplayMode>,
    occlusion: Res<OcclusionSettings>,
    explorer: Single<&Explorer>,
    hidden: Query<(), With<Hidden>>,
    mut readout: Single<&mut Text, With<Readout>>,
) {
    let name = world
        .0
        .map
        .surface(explorer.footing.surface)
        .map_or("nowhere", |s| s.name.as_str());
    let camera = match *mode {
        ViewMode::Player => "player",
        ViewMode::Inspect => "inspection",
    };
    let hiding = if occlusion.enabled { "on" } else { "off" };
    let next = format!(
        "{:+.1} m   {name}\nview: {camera}   occlusion: {hiding} ({} hidden)   colors: {:?}",
        explorer.footing.position.y,
        hidden.iter().count(),
        *display,
    );
    if readout.0 != next {
        readout.0 = next;
    }
}

fn draw_walkways(
    overlays: Res<Overlays>,
    display: Res<DisplayMode>,
    world: Res<LogicalWorld>,
    mut gizmos: Gizmos,
) {
    let portals = *display == DisplayMode::Portals;
    if !overlays.routes && !portals {
        return;
    }
    let lift = Vec3::Y * 0.08;
    for portal in world.0.map.portals() {
        for side in [portal.a, portal.b].into_iter().filter(|_| overlays.routes) {
            if let Some(surface) = world.0.map.surface(side) {
                gizmos.line(
                    portal.middle() + lift,
                    surface.center() + lift,
                    Color::srgb(1.0, 0.68, 0.33),
                );
            }
        }
        gizmos.line(
            portal.ends[0] + lift,
            portal.ends[1] + lift,
            Color::srgb(0.4, 0.95, 0.8),
        );
    }
}
