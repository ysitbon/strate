//! The material shared by every section, and the mask it reads.
//!
//! One buffer holds the mask for the whole scene. Updating it touches no material, and what
//! differs between sections travels in their mesh tag.

use bevy::asset::embedded_asset;
use bevy::pbr::{ExtendedMaterial, MaterialExtension};
use bevy::prelude::*;
use bevy::render::render_resource::AsBindGroup;
use bevy::render::storage::ShaderBuffer;
use bevy::shader::ShaderRef;

use crate::camera::ViewMode;
use crate::noise::{SIDE, blue_noise};
use crate::occlusion::OcclusionSettings;
use crate::region::{LOBES, Lobe, Region};
use crate::reveal::{Reveal, SLOTS, Shown};
use crate::schedule::Phase;
use crate::study::{Cone, Study, TIGHT_CONE};
use crate::transition::Pattern;
use crate::zoom::Zoom;

pub type SectionMaterial = ExtendedMaterial<StandardMaterial, Dissolve>;

const SHADER: &str = "embedded://strate_sandbox/dissolve.wesl";

/// Both handles are the same in every material.
#[derive(Asset, AsBindGroup, TypePath, Clone, Debug)]
#[bindless(index_table(range(50..52), binding(100)))]
pub struct Dissolve {
    #[storage(50, read_only, binding_array(101))]
    mask: Handle<ShaderBuffer>,
    #[storage(51, read_only, binding_array(102))]
    noise: Handle<ShaderBuffer>,
}

impl MaterialExtension for Dissolve {
    fn vertex_shader() -> ShaderRef {
        SHADER.into()
    }

    fn prepass_vertex_shader() -> ShaderRef {
        SHADER.into()
    }

    fn fragment_shader() -> ShaderRef {
        SHADER.into()
    }

    fn prepass_fragment_shader() -> ShaderRef {
        SHADER.into()
    }
}

/// Shape and grain of the openings.
#[derive(Resource, Clone, Copy, Debug, PartialEq)]
pub struct DissolveSettings {
    /// Fully clear up to this distance from the body or the path, in meters.
    pub inner_radius: f32,
    /// Untouched beyond this distance, in meters.
    pub outer_radius: f32,
    /// From 0, a hard edge, to 1, a full gradient of grain.
    pub noise_intensity: f32,
    /// Screen pixels covered by one cell of the pattern.
    pub noise_scale: f32,
    /// How the masses that give way disappear.
    pub pattern: Pattern,
}

impl Default for DissolveSettings {
    fn default() -> Self {
        Self {
            inner_radius: 1.5,
            outer_radius: 3.5,
            noise_intensity: 1.0,
            noise_scale: 1.0,
            pattern: Pattern::default(),
        }
    }
}

impl DissolveSettings {
    /// Both radii in a usable order, for a camera that is this close. See [`Zoom::opening`].
    pub fn radii(&self, opening: f32) -> [f32; 2] {
        [self.inner_radius, self.outer_radius.max(self.inner_radius + 0.05)].map(|r| r * opening)
    }
}

/// Diagnostic view drawn on top of the scene.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Paint {
    #[default]
    Nothing,
    /// Outline of what has to stay readable.
    Region,
    /// How much of each fragment would be removed, without removing it.
    Mask,
    /// The floor that nothing may open.
    Protected,
    /// Sections evaluated by the shader. Slender and nearby ones differ in color.
    Candidates,
    /// Openings colored by the target behind them, without removing anything.
    Targets,
    /// Every mass drawn whole, colored by the reason why it gives way.
    Reasons,
    /// The same, with one color for each mass.
    Masses,
    /// Outline of the spaces and of the open ground being shown.
    Spaces,
}

impl Paint {
    pub const ALL: [Self; 9] = [
        Self::Nothing,
        Self::Region,
        Self::Mask,
        Self::Protected,
        Self::Candidates,
        Self::Targets,
        Self::Reasons,
        Self::Masses,
        Self::Spaces,
    ];

    /// The views that show what an opening does, by their name on the command line.
    pub fn named(name: &str) -> Option<Self> {
        Some(match name {
            "mask" => Self::Mask,
            "protected" => Self::Protected,
            "candidates" => Self::Candidates,
            _ => return None,
        })
    }

    fn next(self) -> Self {
        match self {
            Self::Nothing => Self::Region,
            Self::Region => Self::Mask,
            Self::Mask => Self::Protected,
            Self::Protected => Self::Candidates,
            Self::Candidates => Self::Targets,
            Self::Targets => Self::Reasons,
            Self::Reasons => Self::Masses,
            Self::Masses => Self::Spaces,
            Self::Spaces => Self::Nothing,
        }
    }
}

/// Radii of slender parts and nearby floors, compared with everything else.
pub const TIGHT: f32 = 0.33;

#[derive(Resource)]
pub struct Shared(pub Dissolve);

impl FromWorld for Shared {
    fn from_world(world: &mut World) -> Self {
        let mut buffers = world.resource_mut::<Assets<ShaderBuffer>>();
        let mask = buffers.add(ShaderBuffer::from(encode(
            &[],
            &[],
            &DissolveSettings::default(),
            1.0,
            Paint::Nothing,
            (None, SECTION_SHADE),
        )));
        let tile = blue_noise();
        debug_assert_eq!(tile.len(), SIDE * SIDE);
        let noise = buffers.add(ShaderBuffer::from(tile));
        Self(Dissolve { mask, noise })
    }
}

pub fn plugin(app: &mut App) {
    app.init_resource::<DissolveSettings>()
        .init_resource::<Paint>()
        .init_resource::<Shared>()
        .add_systems(Update, (change_view, upload.after(Phase::Occlude)).chain());
}

/// Everything that needs a renderer.
pub fn render_plugin(app: &mut App) {
    embedded_asset!(app, "dissolve.wesl");
    app.add_plugins(MaterialPlugin::<SectionMaterial>::default());
}

fn change_view(keys: Res<ButtonInput<KeyCode>>, mut paint: ResMut<Paint>) {
    if keys.just_pressed(KeyCode::KeyV) {
        *paint = paint.next();
    }
}

fn upload(
    (region, reveal, study): (Res<Region>, Res<Reveal>, Res<Study>),
    mode: Res<ViewMode>,
    masking: Res<OcclusionSettings>,
    (settings, zoom): (Res<DissolveSettings>, Res<Zoom>),
    paint: Res<Paint>,
    shared: Res<Shared>,
    mut buffers: ResMut<Assets<ShaderBuffer>>,
) {
    let active = *mode == ViewMode::Player && masking.masking().opens_locally();
    let lobes: Vec<Lobe> = if active { region.lobes().collect() } else { Vec::new() };
    // Only one of them has rows at a time.
    let masses: Vec<Shown> = reveal.shown().chain(study.shown()).collect();
    let shade = if study.treatment().is_some() { STUDY_SHADE } else { SECTION_SHADE };
    let cone = study.cone();
    if let Some(mut buffer) = buffers.get_mut(&shared.0.mask) {
        buffer.clear();
        buffer.extend_from_slice(&encode(
            &lobes,
            &masses,
            &settings,
            zoom.opening(),
            *paint,
            (cone, shade),
        ));
    }
}

/// Two for each mass.
const MASSES: usize = 2 * SLOTS;
const ROWS: usize = 4 + 3 * LOBES + MASSES;
/// Solid matter shown by a cut, as a share of its own color. Dark, so that it never passes for a
/// floor or a roof.
const SECTION_SHADE: f32 = 0.22;
/// The same where walls stand up to the ceiling: their tops are thin, and a dark one would read as
/// a drawn outline.
const STUDY_SHADE: f32 = 0.6;

/// Rows of `Mask` in the shader, four numbers each.
fn encode(
    lobes: &[Lobe],
    masses: &[Shown],
    settings: &DissolveSettings,
    opening: f32,
    paint: Paint,
    (cone, shade): (Option<Cone>, f32),
) -> Vec<[f32; 4]> {
    let [inner, outer] = settings.radii(opening);
    let mut rows = Vec::with_capacity(ROWS);
    rows.push([inner, outer, TIGHT, lobes.len() as f32]);
    let softness = settings.pattern.softness();
    rows.push([settings.noise_intensity, settings.noise_scale, f32::from(paint as u8), softness]);
    let on = f32::from(u8::from(cone.is_some()));
    let Cone { torso, radii: [clear, rim] } =
        cone.unwrap_or(Cone { torso: Vec3::ZERO, radii: [0.0; 2] });
    rows.push([torso.x, torso.y, torso.z, on]);
    rows.push([clear, rim, shade, TIGHT_CONE]);
    for lobe in lobes {
        let [a, b] = lobe.ends;
        rows.push([a.x, a.y, a.z, lobe.scale[0]]);
        rows.push([b.x, b.y, b.z, lobe.scale[1]]);
        rows.push([lobe.lift[0], lobe.lift[1], lobe.weight, f32::from(lobe.target as u8)]);
    }
    rows.resize(ROWS, [0.0, 0.0, 0.0, f32::MAX]);
    for mass in masses {
        // The reason travels in the integer part.
        let share = mass.gone + 2.0 * f32::from(mass.reason as u8);
        let [low, high] = mass.planes;
        let row = ROWS - MASSES + 2 * usize::from(mass.slot);
        rows[row] = [share, high.x, high.y, high.z];
        rows[row + 1] = [mass.anchor, low.x, low.y, low.z];
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::region::CLEAR;
    use crate::study::{ABOVE, IN_FRONT, TORSO};
    use crate::veil::{BODY_ONLY, DEPTH_SHIFT, NOT_A_BOX, PROTECTED, SLOT_SHIFT};

    #[test]
    fn the_buffers_match_the_declarations_of_the_shader() {
        let shader = include_str!("dissolve.wesl");
        for line in [
            format!("const LOBES: u32 = {LOBES}u;"),
            format!("lobes: array<Lobe, {LOBES}>"),
            format!("const NOISE_SIDE: u32 = {SIDE}u;"),
            format!("cells: array<f32, {}>", SIDE * SIDE),
            format!("const PROTECTED: u32 = {PROTECTED:#x}u;"),
            format!("const BODY_ONLY: u32 = {BODY_ONLY:#x}u;"),
            format!("const SLOT_SHIFT: u32 = {SLOT_SHIFT}u;"),
            format!("const DEPTH_SHIFT: u32 = {DEPTH_SHIFT}u;"),
            format!("const NOT_A_BOX: u32 = {NOT_A_BOX}u;"),
            format!("const CLEAR: vec2<f32> = vec2({}, {});", CLEAR[0], CLEAR[1]),
            format!("const VIEW_TARGETS: u32 = {}u;", Paint::Targets as u32),
            format!("slots: array<vec4<f32>, {MASSES}>"),
            format!("const VIEW_REASONS: u32 = {}u;", Paint::Reasons as u32),
            format!("const VIEW_MASSES: u32 = {}u;", Paint::Masses as u32),
            format!("const VIEW_MASK: u32 = {}u;", Paint::Mask as u32),
            format!("const VIEW_PROTECTED: u32 = {}u;", Paint::Protected as u32),
            format!("const VIEW_CANDIDATES: u32 = {}u;", Paint::Candidates as u32),
        ] {
            assert!(shader.contains(&line), "{line}");
        }
        for line in [
            format!("const TORSO: f32 = {TORSO};"),
            format!("const IN_FRONT: vec2<f32> = vec2({}, {});", IN_FRONT[0], IN_FRONT[1]),
            format!("const ABOVE: vec2<f32> = vec2({}, {});", ABOVE[0], ABOVE[1]),
        ] {
            assert!(shader.contains(&line), "{line}");
        }
        let settings = DissolveSettings::default();
        let rows = encode(&[], &[], &settings, 1.0, Paint::Nothing, (None, SECTION_SHADE));
        assert_eq!(rows.len(), ROWS);
        assert!(SLOTS as u32 <= 1 << (32 - SLOT_SHIFT));
    }
}
