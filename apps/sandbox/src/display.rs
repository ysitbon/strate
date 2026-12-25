//! Shared matte materials and the diagnostic color modes.
//!
//! Presentation only: no logical decision reads these colors.

use std::collections::HashMap;

use bevy::prelude::*;
use strate_core::structure::{Part, Role, Structure};

use crate::LogicalWorld;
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
}

impl DisplayMode {
    fn next(self) -> Self {
        match self {
            Self::Gray => Self::Structure,
            Self::Structure => Self::Surfaces,
            Self::Surfaces => Self::Portals,
            Self::Portals => Self::Gray,
        }
    }
}

/// One material for each color, so that sections keep sharing draw batches.
#[derive(Resource, Default)]
pub struct Palette {
    materials: HashMap<Rgb, Handle<StandardMaterial>>,
}

impl Palette {
    pub fn matte(
        &mut self,
        color: Rgb,
        assets: &mut Assets<StandardMaterial>,
    ) -> Handle<StandardMaterial> {
        self.materials
            .entry(color)
            .or_insert_with(|| assets.add(matte(color)))
            .clone()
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
        .add_systems(Update, (cycle, paint).chain().after(Phase::Project));
}

fn cycle(keys: Res<ButtonInput<KeyCode>>, mut mode: ResMut<DisplayMode>) {
    if keys.just_pressed(KeyCode::F3) {
        *mode = mode.next();
    }
}

/// Colors new sections, or all of them when the mode changes.
fn paint(
    mode: Res<DisplayMode>,
    world: Res<LogicalWorld>,
    mut palette: ResMut<Palette>,
    mut assets: ResMut<Assets<StandardMaterial>>,
    mut sections: Query<(Ref<Section>, &mut MeshMaterial3d<StandardMaterial>)>,
) {
    for (section, mut material) in &mut sections {
        if (mode.is_changed() || section.is_added())
            && let Some(color) = color_of(&world.0.structure, &section, *mode)
        {
            material.0 = palette.matte(color, &mut assets);
        }
    }
}

fn color_of(structure: &Structure, section: &Section, mode: DisplayMode) -> Option<Rgb> {
    let part = structure.part(section.part)?;
    Some(match (mode, section.surface) {
        (DisplayMode::Gray, _) => gray(part),
        (DisplayMode::Structure, _) => by_role(part.role),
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
        Role::Volume => vary([
            [138, 142, 145],
            [149, 149, 146],
            [128, 133, 137],
            [157, 154, 148],
        ]),
        Role::Wall => vary([
            [156, 157, 155],
            [165, 163, 157],
            [148, 151, 152],
            [171, 167, 160],
        ]),
        Role::Column => [112, 117, 121],
        Role::Slab => [168, 167, 162],
        Role::Beam => [98, 104, 109],
        Role::Bracket => [90, 96, 101],
        Role::Trim => [118, 122, 125],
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
