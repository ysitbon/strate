//! Keeps the figure and its surroundings in sight, by one of several techniques.
//!
//! The one in use opens masses along the lines of sight to the places within a few steps, see
//! `places`, `sightlines`, and `apertures`. The older ones stay available for comparison. The
//! first one, from P1, hides whole sections that meet a line of sight. The second one opens
//! them locally, see `veil` and `dissolve`. The third one also removes or cuts whole masses,
//! see `verdict` and `reveal`, and works with or without the local opening. Only the view
//! changes. Floors, collisions, and routes are untouched.

use std::time::Instant;

use bevy::camera::visibility::RenderLayers;
use bevy::prelude::*;
use strate_core::geometry::OrientedBox;

use crate::LogicalWorld;
use crate::camera::ViewMode;
use crate::display::Opacity;
use crate::explorer::Explorer;
use crate::ground::Ground;
use crate::measure::Costs;
use crate::projection::Section;
use crate::schedule::Phase;
use crate::veil;

/// Seen by the sun but not by the camera, so hidden masses still cast their shadow.
pub const SHADOW_ONLY: RenderLayers = RenderLayers::layer(1);
/// Sections thinner than this in two directions never hide the figure.
const THIN: f32 = 0.1;
/// Sections thinner than this in two directions only matter right in front of the figure.
const SLENDER: f32 = 0.2;
/// Extra room opened around the figure behind walls and roofs.
const GENEROUS: f32 = 0.6;
const STRICT: f32 = 0.05;
/// Seconds without obstruction before a section starts to return.
const LINGER: f32 = 0.25;
const FADE_OUT: f32 = 0.1;
const FADE_IN: f32 = 0.2;

/// A section that stands in the way, or did a moment ago.
#[derive(Component)]
pub struct Hidden {
    clear_for: f32,
    /// From 1, fully drawn, down to 0, only casting its shadow.
    level: f32,
}

#[cfg(test)]
impl Hidden {
    /// A section that has finished fading.
    pub fn gone() -> Self {
        Self { clear_for: 0.0, level: 0.0 }
    }
}

/// How obstructions give way.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Masking {
    Off,
    /// Whole sections fade, as in P1.
    Legacy,
    /// The shader opens a region around the body and the way ahead.
    Dissolve,
    /// Masses that hide the surroundings are removed or cut, then the shader opens the rest.
    Hybrid,
    /// The same masses are removed or cut, and nothing opens locally.
    Cuts,
    /// Masses open along the lines of sight to the places the figure can walk to.
    Sightlines,
}

impl Masking {
    /// Whether the shader opens what stands right in front of the figure.
    pub fn opens_locally(self) -> bool {
        matches!(self, Self::Dissolve | Self::Hybrid)
    }

    /// Whether whole masses are removed or cut.
    pub fn removes_masses(self) -> bool {
        matches!(self, Self::Hybrid | Self::Cuts)
    }

    pub fn opens_along_sight(self) -> bool {
        self == Self::Sightlines
    }

    /// Whether the shader realizes the decisions. The technique from P1 does without it.
    pub fn uses_shader(self) -> bool {
        self.opens_locally() || self.removes_masses() || self.opens_along_sight()
    }

    /// Order of the comparison key.
    fn next(self) -> Self {
        match self {
            Self::Sightlines => Self::Hybrid,
            Self::Hybrid => Self::Cuts,
            Self::Cuts => Self::Dissolve,
            Self::Dissolve => Self::Legacy,
            Self::Legacy | Self::Off => Self::Sightlines,
        }
    }
}

#[derive(Resource)]
pub struct OcclusionSettings {
    pub enabled: bool,
    /// Used while enabled.
    pub technique: Masking,
}

impl OcclusionSettings {
    /// `Off` keeps the new technique ready for the first toggle.
    pub fn starting_with(masking: Masking) -> Self {
        match masking {
            Masking::Off => Self { enabled: false, technique: Masking::Sightlines },
            technique => Self { enabled: true, technique },
        }
    }

    pub fn masking(&self) -> Masking {
        if self.enabled { self.technique } else { Masking::Off }
    }
}

/// What the player camera sees of the figure.
#[derive(Resource, Default)]
pub struct Sight {
    /// No part of the body is visible.
    pub lost: bool,
    /// Places where hiding was enabled and still failed.
    pub defects: Vec<Vec3>,
}

/// Screen marker used only while the figure cannot be seen.
#[derive(Component)]
struct Marker;

pub fn plugin(app: &mut App) {
    app.insert_resource(OcclusionSettings::starting_with(Masking::Sightlines))
        .init_resource::<Sight>()
        .add_systems(Startup, spawn_marker)
        .add_systems(Update, toggle.in_set(Phase::Edit))
        .add_systems(
            Update,
            hide_occluders
                .run_if(|settings: Res<OcclusionSettings>| {
                    // One last pass after a switch restores what is still hidden.
                    !settings.masking().uses_shader() || settings.is_changed()
                })
                // Both report what they see. The one that no longer applies goes first.
                .after(veil::veil)
                .in_set(Phase::Occlude),
        )
        .add_systems(Update, (record_defect, place_marker).chain().after(Phase::Occlude));
}

fn toggle(keys: Res<ButtonInput<KeyCode>>, mut settings: ResMut<OcclusionSettings>) {
    if keys.just_pressed(KeyCode::F4) {
        settings.enabled = !settings.enabled;
    }
    if keys.just_pressed(KeyCode::F9) {
        settings.technique = settings.technique.next();
    }
}

/// Feet, torso, and head, then the ground just ahead.
pub fn sight_targets(explorer: &Explorer) -> [Vec3; 4] {
    let feet = explorer.footing.position;
    let ahead = Vec3::new(explorer.heading.x, 0.0, explorer.heading.y) * 1.5;
    [
        feet + Vec3::Y * 0.15,
        feet + Vec3::Y * 0.9,
        feet + Vec3::Y * 1.75,
        feet + ahead + Vec3::Y * 0.3,
    ]
}

/// How much a section can get in the way.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bulk {
    /// Rails and wires. The figure shows through them.
    Thin,
    /// Beams and posts. They only matter right in front of the figure.
    Slender,
    Massive,
}

pub fn bulk(shape: &OrientedBox) -> Bulk {
    let half = shape.half.to_array();
    let thinner = |limit: f32| half.into_iter().filter(|h| *h < limit).count() >= 2;
    match () {
        () if thinner(THIN) => Bulk::Thin,
        () if thinner(SLENDER) => Bulk::Slender,
        () => Bulk::Massive,
    }
}

/// Room to open around the figure, or `None` for sections that are never hidden.
fn margin(section: &Section) -> Option<f32> {
    match (bulk(&section.bounds), section.surface) {
        (Bulk::Thin, _) => None,
        // Keep floors right up to the figure.
        (_, Some(_)) | (Bulk::Slender, _) => Some(STRICT),
        (Bulk::Massive, None) => Some(GENEROUS),
    }
}

type Fading<'a> =
    (Entity, &'a Section, &'a mut Opacity, Option<&'a mut Hidden>, Option<&'a RenderLayers>);

fn hide_occluders(
    mut commands: Commands,
    time: Res<Time>,
    world: Res<LogicalWorld>,
    mode: Res<ViewMode>,
    settings: Res<OcclusionSettings>,
    explorer: Single<&Explorer>,
    camera: Single<&Transform, With<Camera3d>>,
    mut sight: ResMut<Sight>,
    mut costs: ResMut<Costs>,
    mut sections: Query<Fading>,
) {
    let start = Instant::now();
    let playing = *mode == ViewMode::Player;
    let active = settings.masking() == Masking::Legacy && playing;
    let eye = camera.translation;
    let targets = sight_targets(&explorer);
    let middle = targets[1];
    let (axis, reach) = ((eye - middle).normalize(), eye.distance(middle));
    let ground = Ground::under(&world.0.map, explorer.footing);
    let mut covered = [false; 3];
    for (entity, section, mut opacity, hidden, layers) in &mut sections {
        if ground.holds(section) {
            // Footing outranks any delay or fade in progress. The commands apply before
            // visibility is computed, so this frame already shows the floor.
            opacity.set_if_neq(Opacity::FULL);
            if hidden.is_some() {
                commands.entity(entity).remove::<Hidden>();
                show(&mut commands, entity, layers);
            }
            continue;
        }
        // Cheap rejection: distance from the section to the line of sight.
        let offset = section.bounds.center - middle;
        let along = offset.dot(axis).clamp(0.0, reach);
        let range = section.bounds.half.length() + 3.0;
        let near = playing && offset.distance_squared(axis * along) < range * range;
        let meets = |target: Vec3, margin| section.bounds.meets_segment(target, eye, margin);
        let obstructing =
            near && active && margin(section).is_some_and(|m| targets.iter().any(|t| meets(*t, m)));
        if near && !obstructing {
            for (covered, target) in covered.iter_mut().zip(targets) {
                *covered |= meets(target, 0.0);
            }
        }
        if let Some(mut hidden) = hidden {
            let shown = fade(&mut hidden, obstructing, active, time.delta_secs());
            opacity.set_if_neq(Opacity::from_level(hidden.level));
            match shown {
                Shown::No => {
                    commands.entity(entity).insert_if_new(SHADOW_ONLY);
                }
                Shown::Partly => {
                    show(&mut commands, entity, layers);
                }
                Shown::Fully => {
                    commands.entity(entity).remove::<Hidden>();
                    show(&mut commands, entity, layers);
                }
            }
        } else if obstructing {
            commands.entity(entity).insert(Hidden { clear_for: 0.0, level: 1.0 });
        }
    }
    if settings.masking().uses_shader() {
        // Only here to restore. The local opening judges what it leaves in view.
        return;
    }
    let lost = playing && covered == [true; 3];
    if sight.lost != lost {
        sight.lost = lost;
    }
    costs.occlusion = start.elapsed();
}

/// Brings a section back in front of the camera. Layers set by anything else are kept.
fn show(commands: &mut Commands, entity: Entity, layers: Option<&RenderLayers>) {
    if layers == Some(&SHADOW_ONLY) {
        commands.entity(entity).remove::<RenderLayers>();
    }
}

enum Shown {
    No,
    Partly,
    Fully,
}

/// Advances one section. It leaves quickly, waits, then returns more slowly.
fn fade(hidden: &mut Hidden, obstructing: bool, active: bool, seconds: f32) -> Shown {
    if obstructing {
        hidden.clear_for = 0.0;
        hidden.level = (hidden.level - seconds / FADE_OUT).max(0.0);
    } else {
        hidden.clear_for += seconds;
        if !active {
            hidden.level = 1.0;
        } else if hidden.clear_for > LINGER {
            hidden.level = (hidden.level + seconds / FADE_IN).min(1.0);
        }
    }
    match hidden.level {
        level if level <= 0.0 => Shown::No,
        level if level >= 1.0 && !obstructing => Shown::Fully,
        _ => Shown::Partly,
    }
}

fn record_defect(
    settings: Res<OcclusionSettings>,
    world: Res<LogicalWorld>,
    explorer: Single<&Explorer>,
    mut sight: ResMut<Sight>,
) {
    let at = explorer.footing.position;
    if !sight.lost || !settings.enabled || sight.defects.iter().any(|d| d.distance(at) < 2.0) {
        return;
    }
    let name = world.0.map.surface(explorer.footing.surface).map_or("nowhere", |s| &s.name);
    warn!("the figure is hidden at {at:.1} on {name}");
    sight.defects.push(at);
}

fn spawn_marker(mut commands: Commands) {
    commands.spawn((
        Marker,
        Node {
            position_type: PositionType::Absolute,
            width: px(16),
            height: px(16),
            border: px(3).all(),
            ..default()
        },
        BorderColor::all(Color::srgb(1.0, 0.45, 0.15)),
        Visibility::Hidden,
    ));
}

fn place_marker(
    sight: Res<Sight>,
    explorer: Single<&Explorer>,
    camera: Single<(&Camera, &Transform), With<Camera3d>>,
    marker: Single<(&mut Node, &mut Visibility), With<Marker>>,
) {
    let (mut node, mut visibility) = marker.into_inner();
    let (camera, eye) = camera.into_inner();
    let body = explorer.footing.position + Vec3::Y * 0.9;
    let at = camera.world_to_viewport(&GlobalTransform::from(*eye), body);
    match at {
        Ok(at) if sight.lost => {
            (node.left, node.top) = (px(at.x - 8.0), px(at.y - 8.0));
            visibility.set_if_neq(Visibility::Inherited);
        }
        _ => {
            visibility.set_if_neq(Visibility::Hidden);
        }
    }
}
