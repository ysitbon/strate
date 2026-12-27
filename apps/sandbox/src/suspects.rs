//! Names the parts under a pixel, in the order the eye meets them.
//!
//! It follows what is drawn: masses that left the view are skipped and cut ones end at their
//! plane. A name is a lead, not a verdict. Only a controlled comparison confirms a cause.

use bevy::ecs::system::SystemParam;
use bevy::math::Vec3Swizzles;
use bevy::prelude::*;
use strate_core::geometry::OrientedBox;

use crate::LogicalWorld;
use crate::apertures::Apertures;
use crate::projection::Section;
use crate::reveal::{Reveal, Shown, Slot};

/// Faces this close along a ray compete for the same pixel, in meters.
const TIE: f32 = 1e-3;

#[derive(SystemParam)]
pub struct Suspects<'w, 's> {
    world: Res<'w, LogicalWorld>,
    reveal: Res<'w, Reveal>,
    apertures: Res<'w, Apertures>,
    camera: Single<'w, 's, (&'static Camera, &'static GlobalTransform), With<Camera3d>>,
    sections: Query<'w, 's, (&'static Section, &'static Transform, &'static Slot)>,
}

impl Suspects<'_, '_> {
    /// The first two parts met through a pixel, then the first two that share a plane there.
    pub fn under(&self, pixel: UVec2) -> String {
        let (camera, eye) = *self.camera;
        let scale = camera.target_scaling_factor().unwrap_or(1.0);
        let Ok(ray) = camera.viewport_to_world(eye, (pixel.as_vec2() + 0.5) / scale) else {
            return "outside the view".into();
        };
        let rows: Vec<Shown> = self.reveal.shown().collect();
        let mut hits: Vec<(f32, &Section)> =
            self.sections
                .iter()
                .filter_map(|(section, at, slot)| {
                    let shape = OrientedBox {
                        center: at.translation,
                        half: at.scale * 0.5,
                        rotation: at.rotation,
                    };
                    // Floors carry their own mesh. Everything else is a scaled unit box.
                    let shape = if section.surface.is_some() { section.bounds } else { shape };
                    let row = rows.iter().find(|row| slot.0 != 0 && row.slot == slot.0);
                    let shape = row.map_or(Some(shape), |row| cut(&shape, row))?;
                    let met = entry(&shape, ray)?;
                    let at = ray.get_point(met);
                    let open = self.apertures.volumes(*slot).any(|(prism, share)| {
                        prism.raised(share).is_hidden_by(ray.origin, at, &shape)
                    });
                    (!open).then_some((met, section))
                })
                .collect();
        hits.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.part.cmp(&b.1.part)));
        let name = |(at, section): &(f32, &Section)| {
            let part = self.world.0.structure.part(section.part);
            format!("{} {at:.3} m", part.map_or("?", |p| p.name.as_str()))
        };
        if hits.is_empty() {
            return "nothing but haze".into();
        }
        let mut out = hits.iter().take(2).map(name).collect::<Vec<_>>().join(" | ");
        if let Some(tie) = hits.windows(2).find(|two| two[1].0 - two[0].0 < TIE) {
            out.push_str(&format!(" || one plane: {} = {}", name(&tie[0]), name(&tie[1])));
        }
        out
    }
}

/// What is left of a section once its mass has given way.
fn cut(shape: &OrientedBox, row: &Shown) -> Option<OrientedBox> {
    if row.removal >= 1.0 {
        return None;
    }
    let level = row.plane.xy().dot(shape.center.xz()) + row.plane.z;
    let bounds = shape.bounds();
    if !shape.is_upright() {
        return (shape.center.y < level).then_some(*shape);
    }
    if bounds.min.y >= level {
        return None;
    }
    let top = bounds.max.y.min(level);
    let half = (top - bounds.min.y) * 0.5;
    Some(OrientedBox {
        center: shape.center.with_y(bounds.min.y + half),
        half: shape.half.with_y(half),
        rotation: shape.rotation,
    })
}

/// Distance at which a ray enters a box.
fn entry(shape: &OrientedBox, ray: Ray3d) -> Option<f32> {
    let back = shape.rotation.inverse();
    let (from, along) = (back * (ray.origin - shape.center), back * *ray.direction);
    let (a, b) = ((-shape.half - from) / along, (shape.half - from) / along);
    let (enter, leave) = (a.min(b).max_element(), a.max(b).min_element());
    (enter <= leave && enter > 0.0).then_some(enter)
}

#[cfg(test)]
mod tests {
    use strate_core::geometry::Bounds;

    use super::*;
    use crate::verdict::Reason;

    fn wall() -> OrientedBox {
        OrientedBox::from_bounds(Bounds::new(Vec3::ZERO, Vec3::new(4.0, 3.0, 1.0)))
    }

    #[test]
    fn a_mass_is_met_where_it_is_drawn() {
        let row = |removal, level| Shown {
            slot: 1,
            reason: Reason::Boundary,
            removal,
            plane: Vec3::Z * level,
        };
        let down = Ray3d::new(Vec3::new(1.0, 10.0, 0.5), Dir3::NEG_Y);
        let met = |row| {
            let shape = cut(&wall(), &row)?;
            entry(&shape, down).map(|distance| (distance * 1e3).round() / 1e3)
        };
        assert_eq!(entry(&wall(), down), Some(7.0));
        assert_eq!(met(row(0.0, 0.8)), Some(9.2));
        assert_eq!(met(row(0.0, f32::MAX)), Some(7.0));
        assert_eq!(met(row(1.0, f32::MAX)), None);
        assert_eq!(met(row(0.0, -1.0)), None);
    }
}
