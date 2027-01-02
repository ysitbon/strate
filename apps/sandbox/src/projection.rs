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
use crate::joints::{Joints, Steps, dress};
use crate::measure::Costs;
use crate::meshes::{floor_sections, solid_sections};
use crate::reveal::Slot;
use crate::schedule::Phase;
use crate::veil::Veil;
use crate::verdict::Masses;

/// Longest side of a hideable section, in meters.
const SECTION: f32 = 5.0;
/// Above this height a solid is drawn in sections, which an opening hides one at a time. Below it stays
/// in one piece down to the rock, and only a level cut shortens it.
const NEVER_HIDDEN_BELOW: f32 = -4.0;

/// A visible piece of a logical part.
#[derive(Component)]
pub struct Section {
    pub part: PartId,
    /// What is judged as one: the part, or a piece of a long wall.
    pub mass: PartId,
    pub surface: Option<SurfaceId>,
    /// Exact shape, for every question about space.
    pub bounds: OrientedBox,
    /// Shape on screen. It differs by a few millimeters where parts are flush.
    pub drawn: OrientedBox,
}

/// What is drawn for a part, or for a piece of it.
struct Shown {
    part: Part,
    steps: Steps,
    entities: Vec<Entity>,
}

/// Bindings from logical identities to disposable entities.
#[derive(Resource, Default)]
pub struct Projection {
    shown: HashMap<PartId, Shown>,
    joints: Joints,
    cube: Handle<Mesh>,
}

impl Projection {
    /// Entities that show what is judged as one. Empty when it is not drawn.
    pub fn entities(&self, mass: PartId) -> &[Entity] {
        self.shown.get(&mass).map_or(&[], |shown| &shown.entities)
    }

    pub fn joints(&self) -> &Joints {
        &self.joints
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
    masses: Res<Masses>,
    mut projection: ResMut<Projection>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut costs: ResMut<Costs>,
) {
    let start = Instant::now();
    // A piece of a wall has its own entities. Flush faces are settled for the wall as a whole.
    let judged = &masses.structure;
    if projection.cube == Handle::default() {
        projection.cube = meshes.add(Cuboid::default());
    }
    let Projection { shown, joints, cube } = &mut *projection;
    // Closing a gate changes the world, not what stands in it.
    let same = |part: &Part| shown.get(&part.id).is_some_and(|s| looks_like(part, &s.part));
    if shown.len() != judged.parts().count() || !judged.parts().all(same) {
        *joints = Joints::of(&world.0.structure);
    }
    shown.retain(|id, shown| {
        let steps = joints.steps(masses.whole(*id));
        let current =
            judged.part(*id).is_some_and(|p| looks_like(p, &shown.part) && shown.steps == steps);
        if !current {
            for entity in shown.entities.drain(..) {
                commands.entity(entity).despawn();
            }
        }
        current
    });
    for part in judged.parts() {
        if shown.contains_key(&part.id) {
            continue;
        }
        let whole = masses.whole(part.id);
        let steps = joints.steps(whole);
        let shape = world.0.structure.part(whole).map_or(part.shape, |p| p.shape);
        let mut spawn = |mesh: Handle<Mesh>, transform: Transform, bounds, drawn| {
            commands
                .spawn((
                    Section { part: whole, mass: part.id, surface: part.surface, bounds, drawn },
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
            floor_sections(surface, world.0.layout(), part.shape.half.y * 2.0, SECTION)
                .into_iter()
                .map(|s| spawn(meshes.add(s.mesh), Transform::IDENTITY, s.bounds, s.bounds))
                .collect()
        } else {
            pieces(part)
                .into_iter()
                .map(|piece| {
                    let drawn = dress(&shape, &piece, steps);
                    spawn(cube.clone(), unit_box(&drawn), piece, drawn)
                })
                .collect()
        };
        shown.insert(part.id, Shown { part: part.clone(), steps, entities });
        costs.rebuilt += 1;
    }
    costs.projection = start.elapsed();
}

/// Places a unit cube where a box stands.
pub fn unit_box(shape: &OrientedBox) -> Transform {
    Transform { translation: shape.center, rotation: shape.rotation, scale: shape.half * 2.0 }
}

/// The boxes a part is drawn with. A walkable part has its own mesh and counts as one.
pub fn pieces(part: &Part) -> Vec<OrientedBox> {
    if part.surface.is_some() {
        return vec![part.shape];
    }
    solid_sections(&part.shape, SECTION, NEVER_HIDDEN_BELOW)
}

/// A camera this close to a face of a solid is taken for inside it, in meters.
const INSIDE: f32 = 0.1;

/// The first point that the camera sees of a part, between the two points where a line goes
/// through it, far side first.
///
/// That is the near side. A camera inside a tower does not see the piece that it is in, and sees
/// the face of the next one.
pub fn facing(part: &Part, eye: Vec3, [far, near]: [Vec3; 2]) -> Option<Vec3> {
    if near.distance(eye) >= INSIDE {
        return Some(near);
    }
    let length = far.distance(eye).max(1e-6);
    let around = pieces(part).into_iter().filter_map(|piece| piece.crossing(eye, far, 0.0));
    let leaves = around.filter(|[a, _]| a * length < INSIDE).map(|[_, b]| b).fold(0.0, f32::max);
    (length * (1.0 - leaves) > INSIDE).then(|| eye.lerp(far, leaves))
}

/// Whether two states of a part share the same entities. Supports are not drawn.
fn looks_like(a: &Part, b: &Part) -> bool {
    (a.shape, a.role, a.group, a.era, a.surface) == (b.shape, b.role, b.group, b.era, b.surface)
}
