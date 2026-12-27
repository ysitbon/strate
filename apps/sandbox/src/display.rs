//! Shared matte materials and the diagnostic color modes.
//!
//! Presentation only: no logical decision reads these colors.

use std::collections::HashMap;

use bevy::prelude::*;
use strate_core::structure::{Era, Part, Role, Structure};

use crate::LogicalWorld;
use crate::dissolve::{SectionMaterial, Shared};
use crate::projection::Section;
use crate::schedule::Phase;

pub type Rgb = [u8; 3];

pub const EXPLORER: Rgb = [255, 104, 32];

#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DisplayMode {
    #[default]
    Gray,
    /// Supports, spans, floors, and masses in distinct colors.
    Structure,
    /// One color for each walkable surface.
    Surfaces,
    /// Neutral masses under the drawn portals.
    Portals,
    /// One color for each construction period. Reached with its own key.
    Eras,
}

impl DisplayMode {
    pub const ALL: [Self; 5] =
        [Self::Gray, Self::Structure, Self::Surfaces, Self::Portals, Self::Eras];

    fn next(self) -> Self {
        match self {
            Self::Gray => Self::Structure,
            Self::Structure => Self::Surfaces,
            Self::Surfaces => Self::Portals,
            Self::Portals | Self::Eras => Self::Gray,
        }
    }
}

/// How much of a section is drawn, in quarters. A few fixed steps let fading sections
/// share materials.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Opacity(u8);

impl Opacity {
    pub const FULL: Self = Self(4);

    /// A section at level 0 is out of view. It stays opaque for the sake of its shadow.
    pub fn from_level(level: f32) -> Self {
        if level <= 0.0 { Self::FULL } else { Self((level * 4.0).ceil().min(4.0) as u8) }
    }
}

/// One material for each color and opacity, so that sections keep sharing draw batches.
#[derive(Resource, Default)]
pub struct Palette {
    materials: HashMap<(Rgb, Opacity), Handle<SectionMaterial>>,
}

impl Palette {
    pub fn matte(
        &mut self,
        color: Rgb,
        opacity: Opacity,
        shared: &Shared,
        assets: &mut Assets<SectionMaterial>,
    ) -> Handle<SectionMaterial> {
        let create = || {
            let mut material = matte(color);
            if opacity != Opacity::FULL {
                material.base_color.set_alpha(f32::from(opacity.0) / 5.0);
                material.alpha_mode = AlphaMode::Blend;
            }
            assets.add(SectionMaterial { base: material, extension: shared.0.clone() })
        };
        self.materials.entry((color, opacity)).or_insert_with(create).clone()
    }
}

pub fn matte([r, g, b]: Rgb) -> StandardMaterial {
    StandardMaterial {
        base_color: Color::srgb_u8(r, g, b),
        perceptual_roughness: 1.0,
        reflectance: 0.0,
        ..default()
    }
}

pub fn plugin(app: &mut App) {
    app.init_resource::<Palette>()
        .init_resource::<DisplayMode>()
        .add_systems(Update, (cycle, paint).chain().after(Phase::Occlude));
}

fn cycle(keys: Res<ButtonInput<KeyCode>>, mut mode: ResMut<DisplayMode>) {
    if keys.just_pressed(KeyCode::F3) {
        *mode = mode.next();
    }
    if keys.just_pressed(KeyCode::F7) {
        *mode = if *mode == DisplayMode::Eras { DisplayMode::Gray } else { DisplayMode::Eras };
    }
}

type Painted<'a> = (Ref<'a, Section>, Ref<'a, Opacity>, &'a mut MeshMaterial3d<SectionMaterial>);

/// Colors new and fading sections, or all of them when the mode changes.
fn paint(
    mode: Res<DisplayMode>,
    world: Res<LogicalWorld>,
    shared: Res<Shared>,
    mut palette: ResMut<Palette>,
    mut assets: ResMut<Assets<SectionMaterial>>,
    mut sections: Query<Painted>,
) {
    for (section, opacity, mut material) in &mut sections {
        if (mode.is_changed() || opacity.is_changed())
            && let Some(color) = color_of(&world.0.structure, &section, *mode)
        {
            material.0 = palette.matte(color, *opacity, &shared, &mut assets);
        }
    }
}

fn color_of(structure: &Structure, section: &Section, mode: DisplayMode) -> Option<Rgb> {
    let part = structure.part(section.part)?;
    Some(match (mode, section.surface) {
        (DisplayMode::Gray, _) => gray(part),
        (DisplayMode::Structure, _) => by_role(part.role),
        (DisplayMode::Eras, _) => by_era(part.era),
        (DisplayMode::Surfaces, Some(surface)) => {
            let hue = (surface.value() % 24) as f32 * 15.0;
            let color = Color::hsl(hue, 0.55, 0.62).to_srgba().to_u8_array();
            [color[0], color[1], color[2]]
        }
        (DisplayMode::Surfaces | DisplayMode::Portals, None) => [92, 98, 104],
        (DisplayMode::Portals, Some(_)) => [150, 152, 150],
    })
}

/// Graybox tone of a part. Floors are light, facades vary slightly by building.
fn gray(part: &Part) -> Rgb {
    let owner = (part.group.value() >> 7) % 4;
    let vary = |tones: [Rgb; 4]| tones[owner as usize];
    match part.role {
        Role::Deck => [186, 184, 177],
        Role::Foundation => [84, 88, 92],
        Role::Volume => vary([[138, 142, 145], [149, 149, 146], [128, 133, 137], [157, 154, 148]]),
        Role::Wall => vary([[156, 157, 155], [165, 163, 157], [148, 151, 152], [171, 167, 160]]),
        Role::Column => [112, 117, 121],
        Role::Slab => [168, 167, 162],
        Role::Beam => [98, 104, 109],
        Role::Bracket => [90, 96, 101],
        Role::Trim => [128, 132, 134],
    }
}

fn by_era(era: Era) -> Rgb {
    match era.0 {
        0 => [136, 146, 160],
        1 => [92, 176, 166],
        2 => [204, 98, 80],
        _ => [232, 188, 92],
    }
}

fn by_role(role: Role) -> Rgb {
    match role {
        Role::Foundation => [88, 104, 124],
        Role::Volume | Role::Wall => [150, 164, 184],
        Role::Slab => [204, 208, 214],
        Role::Deck => [96, 214, 188],
        Role::Column | Role::Beam | Role::Bracket => [232, 154, 82],
        Role::Trim => [112, 122, 134],
    }
}
