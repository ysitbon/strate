//! Opens the foundry along a vertical plane, so that its history shows in section.

use bevy::prelude::*;
use district_demo::FOUNDRY_GROUPS;
use strate_core::geometry::OrientedBox;
use strate_core::id::GroupId;

use crate::LogicalWorld;
use crate::projection::Section;
use crate::schedule::Phase;

/// Everything on the camera side of this plane is removed from view.
const PLANE_Z: f32 = -9.6;

#[derive(Resource, Default)]
pub struct Cutaway {
    pub on: bool,
}

pub fn plugin(app: &mut App) {
    app.init_resource::<Cutaway>()
        .add_systems(Update, toggle)
        .add_systems(Update, cut.after(toggle).after(Phase::Project));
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
    let groups = FOUNDRY_GROUPS.map(GroupId::from_name);
    for (section, mut transform, mut visibility) in &mut sections {
        let stale = cutaway.is_changed() || (cutaway.on && section.is_added());
        let part = stale.then(|| world.0.structure.part(section.part)).flatten();
        let Some(part) = part.filter(|p| p.surface.is_none() && groups.contains(&p.group)) else {
            continue;
        };
        // Where volumes interlock, the later one shows on the cut.
        let plane = PLANE_Z + 0.02 * f32::from(part.era.0);
        let kept = if cutaway.on { behind(&section.bounds, plane) } else { Some(section.bounds) };
        visibility.set_if_neq(match kept {
            Some(_) => Visibility::Inherited,
            None => Visibility::Hidden,
        });
        if let Some(kept) = kept {
            transform.set_if_neq(Transform {
                translation: kept.center,
                rotation: kept.rotation,
                scale: kept.half * 2.0,
            });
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
