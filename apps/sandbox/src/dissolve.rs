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

use crate::apertures::{Apertures, Opened};
use crate::camera::ViewMode;
use crate::noise::{SIDE, blue_noise};
use crate::occlusion::OcclusionSettings;
use crate::places::{PLACES, SIDES};
use crate::region::{LOBES, Lobe, Region};
use crate::reveal::{Reveal, SLOTS, Shown};
use crate::schedule::Phase;

pub type SectionMaterial = ExtendedMaterial<StandardMaterial, Dissolve>;

const SHADER: &str = "embedded://strate_sandbox/dissolve.wesl";

/// Both handles are the same in every material.
#[derive(Asset, AsBindGroup, TypePath, Clone, Debug)]
#[bindless(index_table(range(50..52), binding(100)))]
pub struct Dissolve {
    #[storage(50, read_only, binding_array(101))]
    pub mask: Handle<ShaderBuffer>,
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
}

impl Default for DissolveSettings {
    fn default() -> Self {
        Self { inner_radius: 1.5, outer_radius: 3.5, noise_intensity: 1.0, noise_scale: 1.0 }
    }
}

impl DissolveSettings {
    /// Both radii in a usable order.
    pub fn radii(&self) -> [f32; 2] {
        [self.inner_radius, self.outer_radius.max(self.inner_radius + 0.05)]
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
            &Apertures::default(),
            &DissolveSettings::default(),
            Paint::Nothing,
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

pub fn change_view(keys: Res<ButtonInput<KeyCode>>, mut paint: ResMut<Paint>) {
    if keys.just_pressed(KeyCode::KeyV) {
        *paint = paint.next();
    }
}

fn upload(
    (region, reveal, apertures): (Res<Region>, Res<Reveal>, Res<Apertures>),
    mode: Res<ViewMode>,
    masking: Res<OcclusionSettings>,
    settings: Res<DissolveSettings>,
    paint: Res<Paint>,
    shared: Res<Shared>,
    mut buffers: ResMut<Assets<ShaderBuffer>>,
) {
    let active = *mode == ViewMode::Player && masking.masking().opens_locally();
    let lobes: Vec<Lobe> = if active { region.lobes().collect() } else { Vec::new() };
    let masses: Vec<Shown> = reveal.shown().collect();
    if let Some(mut buffer) = buffers.get_mut(&shared.0.mask) {
        buffer.clear();
        buffer.extend_from_slice(&encode(&lobes, &masses, &apertures, &settings, *paint));
    }
}

/// Reasons to open come after the reasons to remove, in the numbers of the shader.
const FIRST_REASON: u8 = 4;
pub const LOBE_ROWS: usize = 3 * LOBES;
pub const PLACE_ROWS: usize = 2 + SIDES;
pub const FIRST_SLOT: usize = 2 + LOBE_ROWS + PLACE_ROWS * PLACES;
const ROWS: usize = FIRST_SLOT + 2 * SLOTS;

/// Rows of `Mask` in the shader, four numbers each.
fn encode(
    lobes: &[Lobe],
    masses: &[Shown],
    apertures: &Apertures,
    settings: &DissolveSettings,
    paint: Paint,
) -> Vec<[f32; 4]> {
    let [inner, outer] = settings.radii();
    let mut rows = Vec::with_capacity(ROWS);
    rows.push([inner, outer, TIGHT, lobes.len() as f32]);
    rows.push([settings.noise_intensity, settings.noise_scale, f32::from(paint as u8), 0.0]);
    for lobe in lobes {
        let [a, b] = lobe.ends;
        rows.push([a.x, a.y, a.z, lobe.scale[0]]);
        rows.push([b.x, b.y, b.z, lobe.scale[1]]);
        rows.push([lobe.lift[0], lobe.lift[1], lobe.weight, f32::from(lobe.target as u8)]);
    }
    rows.resize(FIRST_SLOT, [0.0; 4]);
    for (index, prism) in apertures.prisms() {
        let first = 2 + LOBE_ROWS + PLACE_ROWS * index;
        rows[first] = [prism.slope.x, prism.slope.y, prism.level, prism.height];
        let sides = prism.sides().take(SIDES);
        let count = prism.outline().points().len().min(SIDES) as f32;
        rows[first + 1] = [count, prism.front.x, prism.front.y, prism.front.z];
        for (i, (inward, offset)) in sides.enumerate() {
            // The height of the foot travels with every side.
            rows[first + 2 + i] = [inward.x, inward.y, offset, prism.foot];
        }
    }
    for _ in 0..SLOTS {
        rows.extend([[0.0, 0.0, 0.0, f32::MAX], [0.0; 4]]);
    }
    for Opened { slot, weights, reason } in apertures.opened() {
        let packed = |i: usize| {
            f32::from_bits(u32::from_le_bytes([
                weights[4 * i],
                weights[4 * i + 1],
                weights[4 * i + 2],
                weights[4 * i + 3],
            ]))
        };
        let row = FIRST_SLOT + 2 * usize::from(slot);
        rows[row][0] = 2.0 * reason.map_or(0.0, |r| f32::from(FIRST_REASON + r as u8));
        rows[row + 1] = std::array::from_fn(packed);
    }
    for mass in masses {
        // The reason travels in the integer part.
        let share = mass.removal + 2.0 * f32::from(mass.reason as u8);
        rows[FIRST_SLOT + 2 * usize::from(mass.slot)] =
            [share, mass.plane.x, mass.plane.y, mass.plane.z];
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::*;
    use strate_core::prism::TOUCH;

    use crate::region::CLEAR;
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
            format!("slots: array<Slot, {SLOTS}>"),
            format!("places: array<Place, {PLACES}>"),
            format!("sides: array<vec4<f32>, {SIDES}>"),
            format!("const PLACES: u32 = {PLACES}u;"),
            format!("const TOUCH: f32 = {TOUCH};"),
            format!("const VIEW_REASONS: u32 = {}u;", Paint::Reasons as u32),
            format!("const VIEW_MASSES: u32 = {}u;", Paint::Masses as u32),
            format!("const VIEW_MASK: u32 = {}u;", Paint::Mask as u32),
            format!("const VIEW_PROTECTED: u32 = {}u;", Paint::Protected as u32),
            format!("const VIEW_CANDIDATES: u32 = {}u;", Paint::Candidates as u32),
        ] {
            assert!(shader.contains(&line), "{line}");
        }
        let rows =
            encode(&[], &[], &Apertures::default(), &DissolveSettings::default(), Paint::Nothing);
        assert_eq!(rows.len(), ROWS);
        assert!(SLOTS as u32 <= 1 << (32 - SLOT_SHIFT));
    }
}
