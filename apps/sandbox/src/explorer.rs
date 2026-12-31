//! The walking figure. Bevy owns its pose; `strate-core` resolves where it can go.

use std::time::Instant;

use bevy::prelude::*;
use district_demo::BODY;
use strate_core::surface::Footing;
use strate_core::walk::walk;

use crate::LogicalWorld;
use crate::azimuth::Azimuth;
use crate::camera::{ViewMode, plan_axes};
use crate::display::{EXPLORER, matte};
use crate::measure::Costs;
use crate::schedule::Phase;

pub const SPEED: f32 = 4.3;
const SLOW_SPEED: f32 = 2.0;
/// Longest frame that still advances the figure at full speed.
const LONGEST_FRAME: f32 = 0.25;
/// The figure has turned once it is this close, in radians.
const FACING: f32 = 1e-3;

/// Size and middle of each box of the figure, from a point between its feet.
pub const LIMBS: [([f32; 3], [f32; 3]); 6] = [
    ([0.51, 0.7, 0.32], [0.0, 1.1, 0.0]),
    ([0.32, 0.34, 0.32], [0.0, 1.63, 0.0]),
    ([0.19, 0.76, 0.22], [-0.14, 0.38, 0.06]),
    ([0.19, 0.76, 0.22], [0.14, 0.38, -0.06]),
    ([0.13, 0.62, 0.2], [-0.33, 1.08, 0.0]),
    ([0.13, 0.62, 0.2], [0.33, 1.08, 0.0]),
];

#[derive(Component)]
pub struct Explorer {
    pub footing: Footing,
    /// Last direction of travel in plan.
    pub heading: Vec2,
}

/// Plan direction requested this frame, already relative to the world. Length is at most 1.
#[derive(Resource, Default)]
pub struct Intent {
    pub direction: Vec2,
    pub slow: bool,
}

/// Present while a script drives the figure and the camera. Live input is ignored.
#[derive(Resource)]
pub struct Autopilot;

pub fn plugin(app: &mut App) {
    app.init_resource::<Intent>().add_systems(Startup, spawn).add_systems(
        Update,
        ((read_input, jump).chain().run_if(not(resource_exists::<Autopilot>)), advance, pose)
            .chain()
            .in_set(Phase::Move),
    );
}

fn spawn(
    mut commands: Commands,
    world: Res<LogicalWorld>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let footing = world.0.spawn();
    // A faint glow keeps the figure readable in deep shadow.
    let material = materials.add(StandardMaterial {
        emissive: Color::srgb_u8(EXPLORER[0], EXPLORER[1], EXPLORER[2]).to_linear() * 0.22,
        emissive_exposure_weight: 0.0,
        ..matte(EXPLORER)
    });
    let limbs = LIMBS.map(|(size, at)| {
        (
            Mesh3d(meshes.add(Cuboid::from_size(size.into()))),
            MeshMaterial3d(material.clone()),
            Transform::from_translation(at.into()),
        )
    });
    commands.spawn((
        Explorer { footing, heading: Vec2::NEG_Y },
        Transform::from_translation(footing.position),
        Visibility::default(),
        Children::spawn(SpawnIter(limbs.into_iter())),
    ));
}

/// Walks relative to the screen as it is in this frame, even while the view turns.
fn read_input(
    keys: Res<ButtonInput<KeyCode>>,
    mode: Res<ViewMode>,
    azimuth: Res<Azimuth>,
    mut intent: ResMut<Intent>,
) {
    let held = |codes: [KeyCode; 2]| f32::from(keys.any_pressed(codes));
    let forward =
        held([KeyCode::KeyW, KeyCode::ArrowUp]) - held([KeyCode::KeyS, KeyCode::ArrowDown]);
    let right =
        held([KeyCode::KeyD, KeyCode::ArrowRight]) - held([KeyCode::KeyA, KeyCode::ArrowLeft]);
    let (ahead, across) = plan_axes(azimuth.degrees());
    // Inspection never moves the figure.
    let walking = *mode == ViewMode::Player;
    intent.direction =
        if walking { (ahead * forward + across * right).normalize_or_zero() } else { Vec2::ZERO };
    intent.slow = keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]);
}

fn jump(
    keys: Res<ButtonInput<KeyCode>>,
    world: Res<LogicalWorld>,
    mut explorer: Single<&mut Explorer>,
) {
    const KEYS: [KeyCode; 6] = [
        KeyCode::Digit1,
        KeyCode::Digit2,
        KeyCode::Digit3,
        KeyCode::Digit4,
        KeyCode::Digit5,
        KeyCode::Digit6,
    ];
    let target = if keys.just_pressed(KeyCode::Backspace) {
        Some(world.0.spawn())
    } else {
        let mut places = KEYS.into_iter().zip(world.0.places());
        places.find(|(key, _)| keys.just_pressed(*key)).map(|(_, place)| world.0.footing(place))
    };
    if let Some(footing) = target {
        explorer.footing = footing;
    }
}

fn advance(
    time: Res<Time>,
    intent: Res<Intent>,
    world: Res<LogicalWorld>,
    mut explorer: Single<&mut Explorer>,
    mut costs: ResMut<Costs>,
) {
    if intent.direction == Vec2::ZERO {
        return;
    }
    let start = Instant::now();
    let speed = if intent.slow { SLOW_SPEED } else { SPEED };
    let step = intent.direction * speed * time.delta_secs().min(LONGEST_FRAME);
    let walked = walk(&world.0.map, world.0.structure.solids(), &BODY, explorer.footing, step);
    explorer.footing = walked.footing;
    costs.candidates = walked.candidates;
    costs.movement = start.elapsed();
    explorer.heading = intent.direction;
}

/// Turns part of the way, and ends exactly there: see how the camera arrives.
fn turn(from: Quat, to: Quat, share: f32) -> Quat {
    let next = from.slerp(to, share);
    if next.angle_between(to) < FACING { to } else { next }
}

fn pose(time: Res<Time>, explorer: Single<(&Explorer, &mut Transform)>) {
    let (explorer, mut transform) = explorer.into_inner();
    let facing = Quat::from_rotation_y(explorer.heading.x.atan2(explorer.heading.y));
    let blend = 1.0 - (-time.delta_secs() / 0.06).exp();
    let next = Transform {
        translation: explorer.footing.position,
        rotation: turn(transform.rotation, facing, blend),
        ..*transform
    };
    transform.set_if_neq(next);
}
