//! One renderer feature removed at a time, so that a study can tell which one matters.

use bevy::anti_alias::smaa::{Smaa, SmaaPreset};
use bevy::core_pipeline::prepass::{DepthPrepass, NormalPrepass};
use bevy::ecs::system::SystemParam;
use bevy::pbr::ScreenSpaceAmbientOcclusion;
use bevy::prelude::*;

use crate::camera::ambient_occlusion;
use crate::dissolve::SectionMaterial;
use crate::lighting::Sun;
use crate::occlusion::{Masking, OcclusionSettings};

/// How time advances from one image to the next.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Clock {
    /// The same step for every frame.
    Even,
    /// Steps that vary a little, like those of a real display.
    Uneven,
    /// Time stops once the place has settled: camera, figure, and transitions are frozen.
    Frozen,
}

/// One way to draw the same place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Variant {
    pub name: &'static str,
    pub masking: Masking,
    pub clock: Clock,
    pub shadows: bool,
    pub ambient_occlusion: bool,
    /// Depth and normals drawn first. Ambient occlusion needs both.
    pub prepass: bool,
    pub smoothing: bool,
    /// Plain colors when false: no light and no shadow.
    pub lit: bool,
}

impl Variant {
    pub const fn new(name: &'static str, masking: Masking) -> Self {
        Self {
            name,
            masking,
            clock: Clock::Even,
            shadows: true,
            ambient_occlusion: true,
            prepass: true,
            smoothing: true,
            lit: true,
        }
    }

    pub const fn clock(self, clock: Clock) -> Self {
        Self { clock, ..self }
    }

    pub const fn without_shadows(self) -> Self {
        Self { shadows: false, ..self }
    }

    pub const fn without_ambient_occlusion(self) -> Self {
        Self { ambient_occlusion: false, ..self }
    }

    pub const fn without_prepass(self) -> Self {
        Self { ambient_occlusion: false, prepass: false, ..self }
    }

    pub const fn without_smoothing(self) -> Self {
        Self { smoothing: false, ..self }
    }

    pub const fn unlit(self) -> Self {
        Self { shadows: false, ambient_occlusion: false, lit: false, ..self }
    }
}

/// Everything a variant changes.
#[derive(SystemParam)]
pub struct Renderer<'w, 's> {
    commands: Commands<'w, 's>,
    masking: ResMut<'w, OcclusionSettings>,
    materials: ResMut<'w, Assets<SectionMaterial>>,
    sun: Single<'w, 's, &'static mut DirectionalLight, With<Sun>>,
    camera: Single<'w, 's, Entity, With<Camera3d>>,
}

impl Renderer<'_, '_> {
    pub fn show(&mut self, variant: &Variant) {
        // Assigned even when equal, so that every variant starts from settled masses.
        *self.masking = OcclusionSettings::starting_with(variant.masking);
        self.sun.shadow_maps_enabled = variant.shadows;
        let mut camera = self.commands.entity(*self.camera);
        camera.insert((DepthPrepass, NormalPrepass, Smaa { preset: SmaaPreset::High }));
        camera.insert(ambient_occlusion());
        if !variant.ambient_occlusion {
            camera.remove::<ScreenSpaceAmbientOcclusion>();
        }
        if !variant.prepass {
            camera.remove::<(DepthPrepass, NormalPrepass)>();
        }
        if !variant.smoothing {
            camera.remove::<Smaa>();
        }
        for (_, material) in self.materials.iter_mut() {
            material.base.unlit = !variant.lit;
        }
    }
}
