//! Hides the sections that stand between the player camera and the figure.
//!
//! Only visibility changes. Floors, collisions, and routes are untouched.

use bevy::camera::visibility::RenderLayers;
use bevy::prelude::*;

use crate::camera::ViewMode;
use crate::explorer::Explorer;
use crate::projection::Section;
use crate::schedule::Phase;

/// Seen by the sun but not by the camera, so hidden masses still cast their shadow.
pub const SHADOW_ONLY: RenderLayers = RenderLayers::layer(1);
/// Sections thinner than this in two directions never hide the figure.
const SLENDER: f32 = 0.2;
/// Seconds without obstruction before a section is shown again.
const LINGER: f32 = 0.25;

/// Time since a hidden section last stood in the way.
#[derive(Component, Default)]
pub struct Hidden {
    clear_for: f32,
}

#[derive(Resource)]
pub struct OcclusionSettings {
    pub enabled: bool,
}

pub fn plugin(app: &mut App) {
    app.insert_resource(OcclusionSettings { enabled: true })
        .add_systems(Update, hide_occluders.in_set(Phase::Occlude));
}

/// Points of the figure that must stay visible, plus the ground just ahead.
fn sight_targets(explorer: &Explorer) -> [Vec3; 4] {
    let feet = explorer.footing.position;
    let ahead = Vec3::new(explorer.heading.x, 0.0, explorer.heading.y) * 1.5;
    [
        feet + Vec3::Y * 0.15,
        feet + Vec3::Y * 0.9,
        feet + Vec3::Y * 1.75,
        feet + ahead + Vec3::Y * 0.3,
    ]
}

fn obstructs(section: &Section, eye: Vec3, targets: &[Vec3]) -> bool {
    let half = section.bounds.half;
    let slender = half.to_array().into_iter().filter(|h| *h < SLENDER).count() >= 2;
    // Open a generous view through walls and roofs, but keep floors right up to the figure.
    let margin = if section.surface.is_some() { 0.05 } else { 0.6 };
    !slender
        && targets
            .iter()
            .any(|t| section.bounds.meets_segment(*t, eye, margin))
}

fn hide_occluders(
    mut commands: Commands,
    time: Res<Time>,
    mode: Res<ViewMode>,
    settings: Res<OcclusionSettings>,
    explorer: Single<&Explorer>,
    camera: Single<&Transform, With<Camera3d>>,
    mut sections: Query<(Entity, &Section, Option<&mut Hidden>)>,
) {
    let active = settings.enabled && *mode == ViewMode::Player;
    let eye = camera.translation;
    let targets = sight_targets(&explorer);
    let middle = targets[1];
    let (axis, reach) = ((eye - middle).normalize(), eye.distance(middle));
    for (entity, section, hidden) in &mut sections {
        // Cheap rejection: distance from the section to the line of sight.
        let offset = section.bounds.center - middle;
        let along = offset.dot(axis).clamp(0.0, reach);
        let near =
            offset.distance_squared(axis * along) < (section.bounds.half.length() + 3.0).powi(2);
        let obstructing = active
            && near
            && section.surface != Some(explorer.footing.surface)
            && obstructs(section, eye, &targets);
        match (obstructing, hidden) {
            (true, None) => {
                commands
                    .entity(entity)
                    .insert((Hidden::default(), SHADOW_ONLY));
            }
            (true, Some(mut hidden)) => hidden.clear_for = 0.0,
            (false, Some(mut hidden)) => {
                hidden.clear_for += time.delta_secs();
                if !active || hidden.clear_for > LINGER {
                    commands.entity(entity).remove::<(Hidden, RenderLayers)>();
                }
            }
            (false, None) => {}
        }
    }
}
