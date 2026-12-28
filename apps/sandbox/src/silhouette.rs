//! The figure seen through whatever still hides it.
//!
//! Masses that hide a place give way. What hides only a leg or a shoulder for a moment does not
//! have to: the shape of the figure shows through it.

use bevy::asset::embedded_asset;
use bevy::light::NotShadowCaster;
use bevy::mesh::MeshVertexBufferLayoutRef;
use bevy::pbr::{Material, MaterialPipeline, MaterialPipelineKey};
use bevy::prelude::*;
use bevy::render::render_resource::{
    AsBindGroup, CompareFunction, RenderPipelineDescriptor, SpecializedMeshPipelineError,
};
use bevy::shader::ShaderRef;

use crate::camera::ViewMode;
use crate::explorer::{Explorer, LIMBS};
use crate::occlusion::{Masking, OcclusionSettings};

const SHADER: &str = "embedded://strate_sandbox/silhouette.wesl";
/// Room taken by the figure, in meters: radius and height. Slightly more than its limbs.
const BODY: Vec2 = Vec2::new(0.42, 1.9);

#[derive(Asset, AsBindGroup, TypePath, Clone, Debug)]
struct Silhouette {
    #[uniform(0)]
    color: LinearRgba,
    #[uniform(0)]
    body: Vec4,
}

impl Material for Silhouette {
    fn vertex_shader() -> ShaderRef {
        SHADER.into()
    }

    fn fragment_shader() -> ShaderRef {
        SHADER.into()
    }

    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Blend
    }

    fn enable_prepass() -> bool {
        false
    }

    fn enable_shadows() -> bool {
        false
    }

    /// Only what lies behind something is drawn. The shader tells the figure from the rest.
    fn specialize(
        _: &MaterialPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        _: &MeshVertexBufferLayoutRef,
        _: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        if let Some(depth) = &mut descriptor.depth_stencil {
            depth.depth_compare = Some(CompareFunction::Less);
        }
        Ok(())
    }
}

#[derive(Component)]
struct Shape;

pub fn plugin(app: &mut App) {
    embedded_asset!(app, "silhouette.wesl");
    app.add_plugins(MaterialPlugin::<Silhouette>::default())
        .add_systems(PostStartup, spawn)
        .add_systems(Update, show);
}

fn spawn(
    mut commands: Commands,
    explorer: Single<Entity, With<Explorer>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<Silhouette>>,
) {
    let limbs = LIMBS
        .map(|(size, at)| Mesh::from(Cuboid::from_size(size.into())).translated_by(Vec3::from(at)));
    let whole = limbs.into_iter().reduce(|mut whole, limb| {
        whole.merge(&limb).expect("limbs share their attributes");
        whole
    });
    let material = Silhouette {
        color: LinearRgba::new(0.62, 0.13, 0.02, 1.0),
        body: BODY.extend(0.0).extend(0.0),
    };
    commands.entity(*explorer).with_child((
        Shape,
        Mesh3d(meshes.add(whole.expect("a figure has limbs"))),
        MeshMaterial3d(materials.add(material)),
        NotShadowCaster,
    ));
}

fn show(
    mode: Res<ViewMode>,
    masking: Res<OcclusionSettings>,
    mut shape: Single<&mut Visibility, With<Shape>>,
) {
    let on = *mode == ViewMode::Player && masking.masking() != Masking::Off;
    shape.set_if_neq(if on { Visibility::Inherited } else { Visibility::Hidden });
}
