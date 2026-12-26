//! Counts the draw calls recorded by the renderer.
//!
//! Bevy groups meshes that share a pipeline and bindings into one indirect call.

use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

use bevy::core_pipeline::core_3d::{Opaque3d, Transparent3d};
use bevy::core_pipeline::prepass::Opaque3dPrepass;
use bevy::pbr::Shadow;
use bevy::prelude::*;
use bevy::render::render_phase::{BinnedPhaseItem, ViewBinnedRenderPhases, ViewSortedRenderPhases};
use bevy::render::{Render, RenderApp, RenderSystems};

/// Draw calls of the last frame, shared with the render world.
#[derive(Resource, Clone, Default)]
pub struct Draws(Arc<AtomicU32>);

impl Draws {
    pub fn count(&self) -> u32 {
        self.0.load(Ordering::Relaxed)
    }
}

pub fn plugin(app: &mut App) {
    let draws = Draws::default();
    app.insert_resource(draws.clone());
    if let Some(render) = app.get_sub_app_mut(RenderApp) {
        render
            .insert_resource(draws)
            .add_systems(Render, count.in_set(RenderSystems::PrepareBindGroups));
    }
}

fn binned<P: BinnedPhaseItem>(phases: &ViewBinnedRenderPhases<P>) -> usize {
    let calls = phases.values().map(|phase| {
        phase.multidrawable_meshes.len()
            + phase.batchable_meshes.len()
            + phase.unbatchable_meshes.values().map(|bin| bin.entities.len()).sum::<usize>()
    });
    calls.sum()
}

fn count(
    draws: Res<Draws>,
    opaque: Res<ViewBinnedRenderPhases<Opaque3d>>,
    prepass: Res<ViewBinnedRenderPhases<Opaque3dPrepass>>,
    shadows: Res<ViewBinnedRenderPhases<Shadow>>,
    transparent: Res<ViewSortedRenderPhases<Transparent3d>>,
) {
    let blended: usize = transparent.values().map(|phase| phase.items.len()).sum();
    let calls = binned(&opaque) + binned(&prepass) + binned(&shadows) + blended;
    draws.0.store(calls as u32, Ordering::Relaxed);
}
