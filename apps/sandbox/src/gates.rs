//! Boards across every closed passage, drawn from the same access state that stops the body.

use bevy::prelude::*;
use strate_core::surface::Portal;

use crate::LogicalWorld;
use crate::display::{Rgb, matte};
use crate::schedule::Phase;

const BOARDS: Rgb = [206, 146, 56];

#[derive(Component)]
pub struct Gate;

pub fn plugin(app: &mut App) {
    app.add_systems(Update, redraw.run_if(resource_changed::<LogicalWorld>).in_set(Phase::Project));
}

/// There are a handful of gates at most, so they are all redrawn. They use a plain material:
/// nothing opens a closed gate, not even for the view.
fn redraw(
    mut commands: Commands,
    world: Res<LogicalWorld>,
    old: Query<Entity, With<Gate>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    for gate in &old {
        commands.entity(gate).despawn();
    }
    let map = &world.0.map;
    let mut closed = map.portals().iter().filter(|p| !map.is_open(p.id)).peekable();
    if closed.peek().is_none() {
        return;
    }
    let cube = meshes.add(Cuboid::default());
    let material = materials.add(matte(BOARDS));
    for portal in closed {
        for board in boards(portal) {
            commands.spawn((Gate, Mesh3d(cube.clone()), MeshMaterial3d(material.clone()), board));
        }
    }
}

/// Three horizontal boards between two posts.
fn boards(portal: &Portal) -> [Transform; 5] {
    let [a, b] = portal.ends;
    let along = (b - a).normalize();
    let rotation = Quat::from_rotation_arc(Vec3::X, along);
    let place = |at: Vec3, scale: Vec3| Transform { translation: at, rotation, scale };
    let board = |height: f32| {
        place(portal.middle() + Vec3::Y * height, Vec3::new(portal.width(), 0.34, 0.08))
    };
    let post = |foot: Vec3, inward: f32| {
        place(foot + along * inward + Vec3::Y * 0.95, Vec3::new(0.14, 1.9, 0.14))
    };
    [board(0.45), board(1.0), board(1.55), post(a, 0.07), post(b, -0.07)]
}
