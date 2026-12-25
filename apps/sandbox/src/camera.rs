//! Fixed three-quarter player camera and a free orbit for inspection.

use std::f32::consts::FRAC_PI_4;

use bevy::anti_alias::smaa::{Smaa, SmaaPreset};
use bevy::core_pipeline::tonemapping::Tonemapping;
use bevy::input::mouse::{AccumulatedMouseMotion, AccumulatedMouseScroll, MouseScrollUnit};
use bevy::pbr::{DistanceFog, FogFalloff, ScreenSpaceAmbientOcclusion};
use bevy::prelude::*;

use crate::explorer::{Autopilot, Explorer};
use crate::lighting::HAZE;
use crate::schedule::Phase;

const PITCH: f32 = 40.0;
const FIELD_OF_VIEW: f32 = 28.0;
const DISTANCE: f32 = 30.7;
/// The camera aims at the middle of the body.
const AIM_HEIGHT: f32 = 0.9;
/// Time constant of the tracking filter, in seconds.
const TRACKING: f32 = 0.12;

#[derive(Resource, Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum ViewMode {
    #[default]
    Player,
    Inspect,
}

/// Point currently framed by the player camera, after smoothing.
#[derive(Resource, Default)]
pub struct Tracking(Option<Vec3>);

impl Tracking {
    /// Forgets the current framing so that the next frame snaps to the figure.
    pub fn snap(&mut self) {
        self.0 = None;
    }
}

/// Inspection orbit. Angles are in degrees.
#[derive(Resource, Clone, Copy, Debug, PartialEq)]
pub struct Orbit {
    pub focus: Vec3,
    pub yaw: f32,
    pub pitch: f32,
    pub distance: f32,
}

pub const OVERVIEW: Orbit =
    Orbit { focus: Vec3::new(1.0, 6.0, 0.0), yaw: 31.0, pitch: 30.0, distance: 190.0 };

pub fn plugin(app: &mut App) {
    app.init_resource::<ViewMode>()
        .init_resource::<Tracking>()
        .insert_resource(OVERVIEW)
        .add_systems(Startup, spawn)
        .add_systems(
            Update,
            ((choose_mode, orbit).chain().run_if(not(resource_exists::<Autopilot>)), frame)
                .chain()
                .in_set(Phase::Camera),
        );
}

/// Unit vector from the target toward the camera.
fn direction(yaw: f32, pitch: f32) -> Vec3 {
    let (yaw, pitch) = (yaw.to_radians(), pitch.to_radians());
    Vec3::new(yaw.sin() * pitch.cos(), pitch.sin(), yaw.cos() * pitch.cos())
}

/// Screen-up and screen-right directions of the player camera, projected onto the ground.
pub fn plan_axes() -> (Vec2, Vec2) {
    let (sin, cos) = FRAC_PI_4.sin_cos();
    (Vec2::new(-sin, -cos), Vec2::new(cos, -sin))
}

/// Exact player framing around a point between the feet.
pub fn player_view(feet: Vec3) -> Transform {
    let target = feet + Vec3::Y * AIM_HEIGHT;
    Transform::from_translation(target + direction(45.0, PITCH) * DISTANCE)
        .looking_at(target, Vec3::Y)
}

fn spawn(mut commands: Commands) {
    commands.spawn((
        Camera3d::default(),
        Projection::Perspective(PerspectiveProjection {
            fov: FIELD_OF_VIEW.to_radians(),
            near: 0.5,
            far: 900.0,
            ..default()
        }),
        Tonemapping::AcesFitted,
        Msaa::Off,
        Smaa { preset: SmaaPreset::High },
        ScreenSpaceAmbientOcclusion { radius: 1.6, ..default() },
        DistanceFog {
            color: HAZE,
            falloff: FogFalloff::Linear { start: 40.0, end: 160.0 },
            ..default()
        },
    ));
}

fn choose_mode(
    keys: Res<ButtonInput<KeyCode>>,
    mut mode: ResMut<ViewMode>,
    mut tracking: ResMut<Tracking>,
    mut orbit: ResMut<Orbit>,
) {
    if keys.any_just_pressed([KeyCode::F1, KeyCode::Backspace]) {
        mode.set_if_neq(ViewMode::Player);
        tracking.snap();
    }
    if keys.just_pressed(KeyCode::Backspace) {
        orbit.set_if_neq(OVERVIEW);
    }
    if keys.just_pressed(KeyCode::F2) {
        mode.set_if_neq(ViewMode::Inspect);
    }
}

fn orbit(
    mode: Res<ViewMode>,
    buttons: Res<ButtonInput<MouseButton>>,
    keys: Res<ButtonInput<KeyCode>>,
    motion: Res<AccumulatedMouseMotion>,
    scroll: Res<AccumulatedMouseScroll>,
    time: Res<Time>,
    mut orbit: ResMut<Orbit>,
) {
    if *mode != ViewMode::Inspect {
        return;
    }
    let mut next = *orbit;
    if buttons.any_pressed([MouseButton::Left, MouseButton::Right]) {
        next.yaw -= motion.delta.x * 0.25;
        next.pitch = (next.pitch + motion.delta.y * 0.2).clamp(-10.0, 88.0);
    }
    let notches = match scroll.unit {
        MouseScrollUnit::Line => scroll.delta.y,
        MouseScrollUnit::Pixel => scroll.delta.y / 100.0,
    };
    next.distance = (next.distance * (-notches * 0.12).exp()).clamp(8.0, 420.0);
    let held = |codes: [KeyCode; 2]| f32::from(keys.any_pressed(codes));
    let ahead = held([KeyCode::KeyW, KeyCode::ArrowUp]) - held([KeyCode::KeyS, KeyCode::ArrowDown]);
    let right =
        held([KeyCode::KeyD, KeyCode::ArrowRight]) - held([KeyCode::KeyA, KeyCode::ArrowLeft]);
    let up = held([KeyCode::KeyE, KeyCode::PageUp]) - held([KeyCode::KeyQ, KeyCode::PageDown]);
    let (sin, cos) = next.yaw.to_radians().sin_cos();
    let pan = Vec3::new(-sin, 0.0, -cos) * ahead + Vec3::new(cos, 0.0, -sin) * right + Vec3::Y * up;
    next.focus += pan * time.delta_secs() * next.distance * 0.4;
    orbit.set_if_neq(next);
}

fn frame(
    mode: Res<ViewMode>,
    orbit: Res<Orbit>,
    time: Res<Time>,
    explorer: Single<&Explorer>,
    mut tracking: ResMut<Tracking>,
    camera: Single<(&mut Transform, &mut DistanceFog), With<Camera3d>>,
) {
    let (mut transform, mut fog) = camera.into_inner();
    let feet = explorer.footing.position;
    let blend = 1.0 - (-time.delta_secs() / TRACKING).exp();
    // A jump between landmarks is a cut, not a pan across the district.
    let tracked = match tracking.0 {
        Some(previous) if previous.distance(feet) < 12.0 => previous.lerp(feet, blend),
        _ => feet,
    };
    tracking.0 = Some(tracked);
    let (view, distance) = match *mode {
        ViewMode::Player => (player_view(tracked), DISTANCE),
        ViewMode::Inspect => {
            let offset = direction(orbit.yaw, orbit.pitch) * orbit.distance;
            let view =
                Transform::from_translation(orbit.focus + offset).looking_at(orbit.focus, Vec3::Y);
            (view, orbit.distance)
        }
    };
    transform.set_if_neq(view);
    // Haze starts behind the subject, whatever the distance of the camera.
    fog.falloff = FogFalloff::Linear { start: distance + 8.0, end: distance + 135.0 };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_figure_fills_about_nine_percent_of_the_screen() {
        let view = player_view(Vec3::ZERO).to_matrix().inverse();
        let screen_y = |p: Vec3| {
            let v = view.transform_point3(p);
            v.y / -v.z / (FIELD_OF_VIEW.to_radians() * 0.5).tan() * 0.5
        };
        let height = screen_y(Vec3::Y * 1.8) - screen_y(Vec3::ZERO);
        assert!((0.085..0.095).contains(&height), "{height}");
        assert!(screen_y(Vec3::Y * AIM_HEIGHT).abs() < 1e-4);
    }

    #[test]
    fn controls_follow_the_screen_axes() {
        let view = player_view(Vec3::ZERO);
        let (ahead, right) = plan_axes();
        let flat = |v: Vec3| Vec2::new(v.x, v.z).normalize();
        assert!(ahead.distance(flat(*view.forward())) < 1e-4);
        assert!(right.distance(flat(*view.right())) < 1e-4);
    }
}
