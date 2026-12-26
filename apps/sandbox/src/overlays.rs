//! Route lines, portals, and labels drawn over the scene on request.

use bevy::prelude::*;
use strate_core::surface::Surface;

use crate::LogicalWorld;
use crate::camera::{Orbit, ViewMode};
use crate::display::DisplayMode;
use crate::explorer::Explorer;
use crate::schedule::Phase;

/// Labels shown at once. The nearest surfaces win.
const LABELS: usize = 28;
const ROUTE: Color = Color::srgb(1.0, 0.68, 0.33);
const PORTAL: Color = Color::srgb(0.4, 0.95, 0.8);
const CLOSED: Color = Color::srgb(1.0, 0.25, 0.2);

#[derive(Resource, Default)]
struct Overlays {
    routes: bool,
}

#[derive(Component)]
struct Label;

pub fn plugin(app: &mut App) {
    app.init_resource::<Overlays>()
        .add_systems(Startup, (spawn_labels, draw_in_front))
        .add_systems(Update, (toggle, draw_walkways, place_labels).chain().after(Phase::Camera));
}

/// Routes pass under roofs and behind facades, so lines ignore depth.
fn draw_in_front(mut store: ResMut<GizmoConfigStore>) {
    store.config_mut::<DefaultGizmoConfigGroup>().0.depth_bias = -1.0;
}

fn spawn_labels(mut commands: Commands) {
    for _ in 0..LABELS {
        commands.spawn((
            Label,
            Text::default(),
            TextFont::from_font_size(11.0),
            TextColor(Color::WHITE),
            Node { position_type: PositionType::Absolute, padding: px(3).all(), ..default() },
            BackgroundColor(Color::srgba(0.06, 0.08, 0.1, 0.72)),
            Visibility::Hidden,
        ));
    }
}

fn toggle(keys: Res<ButtonInput<KeyCode>>, mut overlays: ResMut<Overlays>) {
    if keys.just_pressed(KeyCode::F5) {
        overlays.routes = !overlays.routes;
    }
}

fn draw_walkways(
    overlays: Res<Overlays>,
    display: Res<DisplayMode>,
    world: Res<LogicalWorld>,
    mut gizmos: Gizmos,
) {
    if !overlays.routes && *display != DisplayMode::Portals {
        return;
    }
    let map = &world.0.map;
    let lift = Vec3::Y * 0.08;
    for portal in map.portals() {
        let open = map.is_open(portal.id);
        for side in [portal.a, portal.b].into_iter().filter(|_| overlays.routes && open) {
            if let Some(surface) = map.surface(side) {
                gizmos.line(portal.middle() + lift, surface.center() + lift, ROUTE);
            }
        }
        let color = if open { PORTAL } else { CLOSED };
        gizmos.line(portal.ends[0] + lift, portal.ends[1] + lift, color);
    }
}

fn place_labels(
    overlays: Res<Overlays>,
    world: Res<LogicalWorld>,
    mode: Res<ViewMode>,
    orbit: Res<Orbit>,
    explorer: Single<&Explorer>,
    camera: Single<(&Camera, &Transform), With<Camera3d>>,
    mut labels: Query<(&mut Text, &mut Node, &mut Visibility), With<Label>>,
) {
    let focus = match *mode {
        ViewMode::Player => explorer.footing.position,
        ViewMode::Inspect => orbit.focus,
    };
    let (camera, transform) = camera.into_inner();
    let eye = GlobalTransform::from(*transform);
    let mut near: Vec<(f32, &Surface, Vec2)> = Vec::new();
    if overlays.routes {
        for surface in world.0.map.surfaces() {
            let center = surface.center();
            if let Ok(at) = camera.world_to_viewport(&eye, center) {
                near.push((center.distance(focus), surface, at));
            }
        }
        near.sort_by(|a, b| a.0.total_cmp(&b.0));
    }
    let mut near = near.into_iter();
    for (mut text, mut node, mut visibility) in &mut labels {
        let Some((_, surface, at)) = near.next() else {
            visibility.set_if_neq(Visibility::Hidden);
            continue;
        };
        visibility.set_if_neq(Visibility::Inherited);
        let content = format!("{}\n{:016x}", surface.name, surface.id.value());
        if text.0 != content {
            text.0 = content;
        }
        (node.left, node.top) = (px(at.x), px(at.y));
    }
}
