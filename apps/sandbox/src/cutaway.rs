//! Opens buildings along a vertical plane, so that they show in section.

use bevy::prelude::*;
use strate_core::geometry::OrientedBox;
use strate_core::id::GroupId;

use crate::LogicalWorld;
use crate::projection::{Section, reconcile, unit_box};
use crate::scenes::Scene;
use crate::schedule::Phase;

#[derive(Resource, Default)]
pub struct Cutaway {
    pub on: bool,
}

pub fn plugin(app: &mut App) {
    app.init_resource::<Cutaway>()
        .add_systems(Update, toggle)
        .add_systems(Update, cut.after(toggle).after(reconcile).in_set(Phase::Project));
}

fn toggle(keys: Res<ButtonInput<KeyCode>>, mut cutaway: ResMut<Cutaway>) {
    if keys.just_pressed(KeyCode::F8) {
        cutaway.on = !cutaway.on;
    }
}

/// Clips new sections, or all of them when the cutaway is toggled.
fn cut(
    cutaway: Res<Cutaway>,
    world: Res<LogicalWorld>,
    mut sections: Query<(Ref<Section>, &mut Transform, &mut Visibility)>,
) {
    let cut = &Scene::of(world.0.layout()).cut;
    let owners: Vec<GroupId> = cut.owners.iter().map(|name| GroupId::from_name(name)).collect();
    for (section, mut transform, mut visibility) in &mut sections {
        let stale = cutaway.is_changed() || (cutaway.on && section.is_added());
        let part = stale.then(|| world.0.structure.part(section.part)).flatten();
        let Some(part) = part.filter(|p| p.surface.is_none() && owners.contains(&p.group)) else {
            continue;
        };
        // Where volumes interlock, the later one shows on the cut.
        let plane = cut.z + 0.02 * f32::from(part.era.0);
        let kept = if cutaway.on { behind(&section.drawn, plane) } else { Some(section.drawn) };
        visibility.set_if_neq(match kept {
            Some(_) => Visibility::Inherited,
            None => Visibility::Hidden,
        });
        if let Some(kept) = kept {
            transform.set_if_neq(unit_box(&kept));
        }
    }
}

/// The piece of a box beyond the plane. Rotated boxes are kept or dropped whole.
fn behind(shape: &OrientedBox, plane: f32) -> Option<OrientedBox> {
    if !shape.is_axis_aligned() {
        return (shape.center.z < plane).then_some(*shape);
    }
    let mut bounds = shape.bounds();
    bounds.max.z = bounds.max.z.min(plane);
    (bounds.max.z - bounds.min.z > 0.01).then(|| OrientedBox::from_bounds(bounds))
}
