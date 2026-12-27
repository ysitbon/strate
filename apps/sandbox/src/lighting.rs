//! Sunlight, fill, and depth haze.

use bevy::light::{CascadeShadowConfig, CascadeShadowConfigBuilder, DirectionalLightShadowMap};
use bevy::prelude::*;

use crate::camera::ViewMode;
use crate::occlusion::SHADOW_ONLY;

pub const HAZE: Color = Color::srgb(0.21, 0.225, 0.245);

/// The light that casts shadows.
#[derive(Component)]
pub struct Sun;

pub fn plugin(app: &mut App) {
    app.insert_resource(ClearColor(HAZE))
        .insert_resource(DirectionalLightShadowMap { size: 4096 })
        .insert_resource(GlobalAmbientLight {
            color: Color::srgb(0.9, 0.94, 1.0),
            brightness: 1_150.0,
            ..default()
        })
        .add_systems(Startup, spawn_lights)
        .add_systems(Update, fit_shadows.run_if(resource_changed::<ViewMode>));
}

fn spawn_lights(mut commands: Commands) {
    commands.spawn((
        Sun,
        DirectionalLight {
            illuminance: 6_000.0,
            color: Color::srgb(1.0, 0.97, 0.92),
            shadow_maps_enabled: true,
            ..default()
        },
        // Hidden occluders keep casting shadows through their own layer.
        SHADOW_ONLY.with(0),
        cascades(false),
        Transform::from_xyz(-0.49, 1.0, 0.67).looking_at(Vec3::ZERO, Vec3::Y),
    ));
    // Separates the faces turned away from the sun without a second shadow.
    commands.spawn((
        DirectionalLight {
            illuminance: 900.0,
            color: Color::srgb(0.86, 0.92, 1.0),
            shadow_maps_enabled: false,
            ..default()
        },
        Transform::from_xyz(1.0, 0.25, -0.2).looking_at(Vec3::ZERO, Vec3::Y),
    ));
}

fn cascades(wide: bool) -> CascadeShadowConfig {
    CascadeShadowConfigBuilder {
        num_cascades: if wide { 4 } else { 3 },
        minimum_distance: 1.0,
        maximum_distance: if wide { 420.0 } else { 110.0 },
        first_cascade_far_bound: if wide { 90.0 } else { 42.0 },
        ..default()
    }
    .build()
}

fn fit_shadows(mode: Res<ViewMode>, mut sun: Single<&mut CascadeShadowConfig, With<Sun>>) {
    **sun = cascades(*mode == ViewMode::Inspect);
}
