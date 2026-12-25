//! Projects logical parts into entities, and nothing back.
//!
//! One logical part may be drawn as several sections so that a bay can be hidden without
//! removing a street. Entities are disposable: they can be rebuilt at any time.

use std::collections::HashMap;
use std::time::Instant;

use bevy::mesh::MeshTag;
use bevy::prelude::*;
use strate_core::geometry::OrientedBox;
use strate_core::id::{PartId, SurfaceId};
use strate_core::structure::Part;

use crate::LogicalWorld;
use crate::display::Opacity;
use crate::dissolve::SectionMaterial;
use crate::measure::Costs;
use crate::meshes::{floor_sections, solid_sections};
use crate::reveal::Slot;
use crate::schedule::Phase;
use crate::veil::Veil;

/// Longest side of a hideable section, in meters.
const SECTION: f32 = 5.0;
/// Below the lowest walkway, solids never need to be hidden.
const NEVER_HIDDEN_BELOW: f32 = -4.0;

/// A visible piece of a logical part.
#[derive(Component)]
pub struct Section {
    pub part: PartId,
    pub surface: Option<SurfaceId>,
    pub bounds: OrientedBox,
}

/// Bindings from logical identities to disposable entities.
#[derive(Resource, Default)]
pub struct Projection {
    shown: HashMap<PartId, (Part, Vec<Entity>)>,
    cube: Handle<Mesh>,
}

impl Projection {
    /// Entities that show a part. Empty when it is not drawn.
    pub fn entities(&self, part: PartId) -> &[Entity] {
        self.shown.get(&part).map_or(&[], |(_, entities)| entities)
    }
}

pub fn plugin(app: &mut App) {
    app.init_resource::<Projection>().add_systems(
        Update,
        reconcile.run_if(resource_changed::<LogicalWorld>).in_set(Phase::Project),
    );
}

/// Brings entities in line with the logical structure. Unchanged parts are left alone.
pub fn reconcile(
    mut commands: Commands,
    world: Res<LogicalWorld>,
    mut projection: ResMut<Projection>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut costs: ResMut<Costs>,
) {
    let start = Instant::now();
    let structure = &world.0.structure;
    if projection.cube == Handle::default() {
        projection.cube = meshes.add(Cuboid::default());
    }
    projection.shown.retain(|id, (shown, entities)| {
        let current = structure.part(*id).is_some_and(|p| looks_like(p, shown));
        if !current {
            for entity in entities.drain(..) {
                commands.entity(entity).despawn();
            }
        }
        current
    });
    for part in structure.parts() {
        if projection.shown.contains_key(&part.id) {
            continue;
        }
        let mut spawn = |mesh: Handle<Mesh>, transform: Transform, bounds: OrientedBox| {
            commands
                .spawn((
                    Section { part: part.id, surface: part.surface, bounds },
                    Mesh3d(mesh),
                    Opacity::FULL,
                    Visibility::Inherited,
                    (Veil::default(), Slot::default()),
                    MeshTag::default(),
                    MeshMaterial3d::<SectionMaterial>::default(),
                    transform,
                ))
                .id()
        };
        let surface = part.surface.and_then(|id| world.0.map.surface(id));
        let entities: Vec<Entity> = if let Some(surface) = surface {
            floor_sections(surface, 0.5, SECTION)
                .into_iter()
                .map(|s| spawn(meshes.add(s.mesh), Transform::IDENTITY, s.bounds))
                .collect()
        } else {
            solid_sections(&part.shape, SECTION, NEVER_HIDDEN_BELOW)
                .into_iter()
                .map(|piece| {
                    let transform = Transform {
                        translation: piece.center,
                        rotation: piece.rotation,
                        scale: piece.half * 2.0,
                    };
                    spawn(projection.cube.clone(), transform, piece)
                })
                .collect()
        };
        projection.shown.insert(part.id, (part.clone(), entities));
        costs.rebuilt += 1;
    }
    costs.projection = start.elapsed();
}

/// Whether two states of a part share the same entities. Supports are not drawn.
fn looks_like(a: &Part, b: &Part) -> bool {
    (a.shape, a.role, a.group, a.era, a.surface) == (b.shape, b.role, b.group, b.era, b.surface)
}
