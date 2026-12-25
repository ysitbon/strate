//! Visible geometry of walkable surfaces, built from the same outlines used for movement.

use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, Mesh, PrimitiveTopology};
use bevy::prelude::*;
use district_demo::step_count;
use strate_core::geometry::{ConvexPolygon, OrientedBox};
use strate_core::surface::Surface;

/// Slopes above this gradient are drawn as steps.
const STEPPED_GRADIENT: f32 = 0.16;

/// One independently hideable piece of a surface.
pub struct FloorSection {
    pub mesh: Mesh,
    /// Encloses the piece, for occlusion tests.
    pub bounds: OrientedBox,
}

#[derive(Default)]
struct Facets {
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    /// Multiplies the material color.
    colors: Vec<[f32; 4]>,
    shade: f32,
    indices: Vec<u32>,
}

impl Facets {
    /// Adds a flat convex face, oriented along `outward`.
    fn face(&mut self, points: &[Vec3], outward: Vec3) {
        let normal = (points[1] - points[0]).cross(points[2] - points[0]);
        if normal.length_squared() < 1e-12 {
            return;
        }
        let flip = normal.dot(outward) < 0.0;
        let normal = normal.normalize() * if flip { -1.0 } else { 1.0 };
        let base = self.positions.len() as u32;
        for p in points {
            self.positions.push(p.to_array());
            self.normals.push(normal.to_array());
            self.colors.push([self.shade, self.shade, self.shade, 1.0]);
        }
        for i in 1..points.len() as u32 - 1 {
            let (b, c) = if flip { (i + 1, i) } else { (i, i + 1) };
            self.indices.extend([base, base + b, base + c]);
        }
    }

    /// Adds a prism over `outline` with independent top and bottom heights.
    fn prism(
        &mut self,
        outline: &ConvexPolygon,
        top: impl Fn(Vec2) -> f32,
        bottom: impl Fn(Vec2) -> f32,
    ) {
        let lift = |p: Vec2, y: f32| Vec3::new(p.x, y, p.y);
        let upper: Vec<_> = outline.points().iter().map(|&p| lift(p, top(p))).collect();
        let lower: Vec<_> = outline
            .points()
            .iter()
            .map(|&p| lift(p, bottom(p)))
            .collect();
        self.face(&upper, Vec3::Y);
        self.face(&lower, Vec3::NEG_Y);
        let center = outline.center();
        let n = upper.len();
        for i in 0..n {
            let j = (i + 1) % n;
            let middle = (outline.points()[i] + outline.points()[j]) * 0.5 - center;
            self.face(
                &[lower[i], lower[j], upper[j], upper[i]],
                Vec3::new(middle.x, 0.0, middle.y),
            );
        }
    }

    fn build(self) -> Mesh {
        Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::RENDER_WORLD,
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.colors)
        .with_inserted_indices(Indices::U32(self.indices))
    }
}

/// Splits a surface into pieces no longer than `longest` and builds one mesh for each.
pub fn floor_sections(surface: &Surface, thickness: f32, longest: f32) -> Vec<FloorSection> {
    let gradient = surface.gradient();
    let (min, max) = surface.boundary.bounds();
    let axis = if !surface.is_flat() {
        gradient.normalize()
    } else if surface.boundary.points().len() == 4 {
        // Follow the longest side, which may be diagonal.
        let (a, b) = surface
            .boundary
            .edges()
            .max_by(|x, y| x.0.distance(x.1).total_cmp(&y.0.distance(y.1)))
            .expect("a polygon has edges");
        (b - a).normalize()
    } else if max.x - min.x > max.y - min.y {
        Vec2::X
    } else {
        Vec2::Y
    };
    let offsets = surface.boundary.points().iter().map(|p| axis.dot(*p));
    let (start, end) = offsets.fold((f32::MAX, f32::MIN), |(a, b), v| (a.min(v), b.max(v)));
    let stepped = gradient.length() > STEPPED_GRADIENT;
    let (low, high) = surface.elevation_range();
    let steps = if stepped { step_count(high - low) } else { 1 };
    let pieces = ((end - start) / longest).ceil().max(1.0) as u32;
    let slice = |from: f32, to: f32| {
        surface
            .boundary
            .clip(axis, start + (end - start) * from)?
            .clip(-axis, -(start + (end - start) * to))
    };
    let soffit = |p: Vec2| surface.height_at(p) - thickness;
    (0..pieces)
        .filter_map(|piece| {
            // Cut stepped flights between two treads.
            let cut = |i: u32| {
                if stepped {
                    (i * steps / pieces) as f32 / steps as f32
                } else {
                    i as f32 / pieces as f32
                }
            };
            let (from, to) = (cut(piece), cut(piece + 1));
            let outline = slice(from, to)?;
            let mut facets = Facets {
                shade: 1.0,
                ..default()
            };
            if stepped {
                for step in (from * steps as f32).round() as u32..(to * steps as f32).round() as u32
                {
                    let bounds = (step as f32 / steps as f32, (step + 1) as f32 / steps as f32);
                    // Seen from above, treads need a contrast that light alone does not give.
                    facets.shade = if step % 2 == 0 { 0.8 } else { 1.0 };
                    let tread = low + (high - low) * (step as f32 + 0.5) / steps as f32;
                    facets.prism(&slice(bounds.0, bounds.1)?, |_| tread, soffit);
                }
            } else {
                facets.prism(&outline, |p| surface.height_at(p), soffit);
            }
            Some(FloorSection {
                mesh: facets.build(),
                bounds: enclose(surface, &outline, axis, thickness),
            })
        })
        .collect()
}

fn enclose(surface: &Surface, outline: &ConvexPolygon, axis: Vec2, thickness: f32) -> OrientedBox {
    let side = Vec2::new(-axis.y, axis.x);
    let extent = |d: Vec2| {
        let offsets = outline.points().iter().map(|p| d.dot(*p));
        offsets.fold((f32::MAX, f32::MIN), |(a, b), v| (a.min(v), b.max(v)))
    };
    let ((start, end), (left, right)) = (extent(axis), extent(side));
    let middle = side * (left + right) * 0.5;
    let (a, b) = (
        surface.at(axis * start + middle),
        surface.at(axis * end + middle),
    );
    let mut shape = OrientedBox::beam(a, b, right - left, thickness);
    shape.center -= shape.axes()[1] * thickness * 0.5;
    shape
}

/// Splits a solid into pieces no longer than `longest`, except below `depth` where the
/// player camera can never look through it.
pub fn solid_sections(shape: &OrientedBox, longest: f32, depth: f32) -> Vec<OrientedBox> {
    let mut pieces = vec![*shape];
    if shape.is_upright() && shape.bounds().min.y < depth {
        let bounds = shape.bounds();
        if bounds.max.y <= depth {
            return pieces;
        }
        let part = |low: f32, high: f32| OrientedBox {
            center: Vec3::new(shape.center.x, (low + high) * 0.5, shape.center.z),
            half: Vec3::new(shape.half.x, (high - low) * 0.5, shape.half.z),
            rotation: shape.rotation,
        };
        pieces = vec![part(depth, bounds.max.y)];
        let mut out = split(pieces, longest);
        out.push(part(bounds.min.y, depth));
        return out;
    }
    pieces = split(pieces, longest);
    pieces
}

fn split(pieces: Vec<OrientedBox>, longest: f32) -> Vec<OrientedBox> {
    let mut pieces = pieces;
    for axis in 0..3 {
        pieces = pieces
            .into_iter()
            .flat_map(|piece| {
                let count = (piece.half[axis] * 2.0 / longest).ceil().max(1.0) as u32;
                (0..count).map(move |i| {
                    let mut half = piece.half;
                    half[axis] /= count as f32;
                    let mut offset = Vec3::ZERO;
                    offset[axis] = half[axis] * (2.0 * i as f32 + 1.0) - piece.half[axis];
                    OrientedBox {
                        center: piece.center + piece.rotation * offset,
                        half,
                        rotation: piece.rotation,
                    }
                })
            })
            .collect();
    }
    pieces
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sections_partition_a_solid() {
        let shape = OrientedBox::upright(Vec2::ZERO, Vec2::new(12.0, 3.0), -48.0, 10.0, 0.3);
        let pieces = solid_sections(&shape, 5.0, -4.0);
        let volume = |b: &OrientedBox| 8.0 * b.half.element_product();
        let total: f32 = pieces.iter().map(volume).sum();
        assert!((total - volume(&shape)).abs() < 0.1);
        assert!(
            pieces
                .iter()
                .filter(|p| p.center.y > -4.0)
                .all(|p| p.half.max_element() <= 2.5)
        );
    }

    #[test]
    fn a_flight_covers_its_whole_run_once() {
        let flight = Surface::ramp("flight", Vec3::ZERO, Vec3::new(8.0, 3.0, 0.0), 3.0);
        let sections = floor_sections(&flight, 0.5, 5.0);
        assert_eq!(sections.len(), 2);
        let length: f32 = sections.iter().map(|s| s.bounds.half.x * 2.0).sum();
        assert!((length - Vec2::new(8.0, 3.0).length()).abs() < 0.01);
    }
}
