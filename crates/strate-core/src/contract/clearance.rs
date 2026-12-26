//! Free height above a point, counted down to the lowest solid of any kind.

use glam::{Vec2, Vec3};

use crate::geometry::{Bounds, ConvexPolygon};
use crate::solids::SolidIndex;
use crate::structure::Structure;
use crate::surface::Surface;

/// What stands or hangs over a point of a floor.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Above {
    /// A solid rises from the floor or passes through the height of a step.
    Occupied,
    /// Height of the lowest solid above the floor. Infinite under the sky.
    Free(f32),
}

/// Looks up from a floor. Solids that end below `step` are walked over.
#[must_use]
pub fn above(solids: &SolidIndex, p: Vec2, floor: f32, step: f32) -> Above {
    const REACH: f32 = 1000.0;
    let request =
        Bounds { min: Vec3::new(p.x, floor + step, p.y), max: Vec3::new(p.x, floor + REACH, p.y) };
    let mut lowest = f32::INFINITY;
    let mut occupied = false;
    solids.for_each_near(&request, 1e-3, |solid| {
        let Some((low, high)) = solid.shape.span_over(p) else { return };
        if high > floor + step {
            occupied |= low < floor + step;
            lowest = lowest.min(low - floor);
        }
    });
    if occupied { Above::Occupied } else { Above::Free(lowest) }
}

/// Centers of the cells of a grid that covers an outline from edge to edge.
pub(super) fn cells(outline: &ConvexPolygon, spacing: f32) -> Vec<Vec2> {
    let (min, max) = outline.bounds();
    let count = ((max - min) / spacing).ceil().max(Vec2::ONE);
    let size = (max - min) / count;
    let at = |x: u32, z: u32| min + size * (Vec2::new(x as f32, z as f32) + 0.5);
    (0..count.y as u32)
        .flat_map(|z| (0..count.x as u32).map(move |x| at(x, z)))
        .filter(|p| outline.contains(*p, 0.0))
        .collect()
}

/// Lowest free height over a surface, measured from the walking line. Zero when occupied.
#[must_use]
pub fn headroom(structure: &Structure, surface: &Surface, step: f32, spacing: f32) -> f32 {
    let free = |p: Vec2| match above(structure.solids(), p, surface.height_at(p), step) {
        Above::Occupied => 0.0,
        Above::Free(height) => height,
    };
    cells(&surface.boundary, spacing).into_iter().map(free).fold(f32::INFINITY, f32::min)
}
