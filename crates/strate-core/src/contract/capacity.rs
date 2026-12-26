//! S1: volumes fit inside their building, do not overlap, and are as high as they promise.
//!
//! Every answer comes from cutting shapes, not from sample points. A thin beam, a narrow gap,
//! or a corner out of place cannot fall between two rows.

use std::collections::BTreeMap;

use glam::{Vec2, Vec3};

use crate::contract::cover::{core, cover, lowest_over, parts_over, remove, shared, stretches};
use crate::contract::envelope::{Envelope, Purpose, Reserve};
use crate::convex::Plane;
use crate::geometry::ConvexPolygon;
use crate::structure::{Part, Structure};
use crate::surface::{Surface, WalkMap};
use crate::tolerance::JOINT_TOLERANCE;

/// Finishes and thresholds lower than this are not worth counting as obstacles.
const STEP: f32 = 0.1;

/// What a reserved volume offers once everything standing in it is counted.
#[derive(Clone, Debug, PartialEq)]
pub struct Capacity {
    /// Footprint of the volume, whatever stands in it.
    pub gross: f32,
    /// Area left between walls, columns, and anything else that rises from the floor.
    pub usable: f32,
    /// Lowest free height over the usable area, down to beams and ducts.
    pub clear_height: f32,
    /// Area with nothing solid to stand on. Joints narrower than the tolerance are closed.
    pub unfloored: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Misfit {
    UnknownOwner {
        reserve: String,
    },
    /// Part of the volume lies outside its building, for example over a missing corner.
    OutsideEnvelope {
        reserve: String,
        /// Largest area outside at one elevation.
        area: f32,
    },
    /// Two volumes claim the same place.
    Overlap {
        a: String,
        b: String,
        area: f32,
    },
    /// Something was admitted that does not exist, so the permission is out of date.
    UnknownOccupant {
        reserve: String,
        occupant: String,
    },
    /// Takes the space above a floor that is already walked on, or a void that a floor crosses.
    OnWalkway {
        reserve: String,
        surface: String,
        area: f32,
    },
    TooLow {
        reserve: String,
        height: f32,
    },
    /// An interior without a floor under it.
    NoFloor {
        reserve: String,
        area: f32,
    },
}

pub(super) fn total(pieces: &[ConvexPolygon]) -> f32 {
    pieces.iter().map(ConvexPolygon::area).sum()
}

/// Section of a solid at one elevation.
pub(super) fn section(part: &Part, level: f32) -> Option<ConvexPolygon> {
    part.shape.footprint_between(level - 1e-3, level + 1e-3)
}

/// Measures a volume from the solids in it.
///
/// Whatever rises from the floor is deducted from the usable area. Whatever hangs over the
/// rest limits the clear height, however small it is.
#[must_use]
pub fn measure(structure: &Structure, reserve: &Reserve) -> Capacity {
    let (base, outline) = (reserve.base, &reserve.outline);
    let near: Vec<&Part> =
        parts_over(structure, outline, (base - JOINT_TOLERANCE, super::clearance::SKY)).collect();
    let standing: Vec<ConvexPolygon> =
        near.iter().filter_map(|p| section(p, base + STEP)).collect();
    let mut usable = vec![outline.clone()];
    for foot in &standing {
        remove(&mut usable, foot);
    }

    // Contact with a wall or a column within the tolerance is no intrusion.
    let mut open: Vec<ConvexPolygon> = outline.offset(-JOINT_TOLERANCE).into_iter().collect();
    for foot in standing.iter().filter_map(|s| s.offset(JOINT_TOLERANCE)) {
        remove(&mut open, &foot);
    }
    let floor = Plane { normal: Vec3::Y, offset: base };
    let hanging = near.iter().flat_map(|part| {
        open.iter().filter_map(|piece| lowest_over(&part.shape, piece, floor, STEP))
    });
    let clear_height = hanging.fold(f32::INFINITY, f32::min);

    let mut free: Vec<ConvexPolygon> = core(outline).into_iter().collect();
    cover(&mut free, standing);
    let ground = near
        .iter()
        .filter_map(|p| p.shape.footprint_between(base - JOINT_TOLERANCE, base + JOINT_TOLERANCE));
    let ground: Vec<_> = ground.collect();
    let unfloored = missing(&usable, free, &ground);
    Capacity { gross: outline.area(), usable: total(&usable), clear_height, unfloored }
}

/// Exact area of `whole` that no cover reaches, or zero when only joints remain open.
/// `trimmed` is the same region as a [`core`]. It decides, so the tolerance never changes the
/// figure that is reported.
fn missing(
    whole: &[ConvexPolygon],
    mut trimmed: Vec<ConvexPolygon>,
    covers: &[ConvexPolygon],
) -> f32 {
    cover(&mut trimmed, covers.iter().cloned());
    if trimmed.is_empty() {
        return 0.0;
    }
    let mut left = whole.to_vec();
    covers.iter().for_each(|c| remove(&mut left, c));
    total(&left)
}

/// Every volume that breaks its promise. `headroom` is the free height that walkways need.
#[must_use]
pub fn misfits(
    envelopes: &[Envelope],
    reserves: &[Reserve],
    structure: &Structure,
    map: &WalkMap,
    headroom: f32,
) -> Vec<Misfit> {
    let owners: BTreeMap<&str, &Envelope> =
        envelopes.iter().map(|e| (e.name.as_str(), e)).collect();
    let mut out = Vec::new();
    for (i, reserve) in reserves.iter().enumerate() {
        let name = || reserve.name.clone();
        if let Some(owner) = &reserve.owner {
            match owners.get(owner.as_str()) {
                None => out.push(Misfit::UnknownOwner { reserve: name() }),
                Some(envelope) => {
                    let area = outside(envelope, reserve);
                    if area > 0.0 {
                        out.push(Misfit::OutsideEnvelope { reserve: name(), area });
                    }
                }
            }
        }
        for other in &reserves[i + 1..] {
            let stacked =
                reserve.base.max(other.base) + JOINT_TOLERANCE >= reserve.top().min(other.top());
            if stacked {
                continue;
            }
            if let Some(both) = shared(&reserve.outline, &other.outline) {
                let (a, b) = (name(), other.name.clone());
                out.push(Misfit::Overlap { a, b, area: both.area() });
            }
        }
        for occupant in reserve.strangers(structure, map) {
            let (reserve, occupant) = (name(), occupant.into());
            out.push(Misfit::UnknownOccupant { reserve, occupant });
        }
        for surface in map.surfaces() {
            if let Some(taken) = taken(reserve, surface, headroom) {
                let (surface, area) = (surface.name.clone(), taken.area());
                out.push(Misfit::OnWalkway { reserve: name(), surface, area });
            }
        }
        if reserve.purpose == Purpose::Interior {
            let found = measure(structure, reserve);
            if found.usable <= 0.0 || found.clear_height < reserve.height - JOINT_TOLERANCE {
                let height = if found.usable <= 0.0 { 0.0 } else { found.clear_height };
                out.push(Misfit::TooLow { reserve: name(), height });
            }
            if found.unfloored > 0.0 {
                out.push(Misfit::NoFloor { reserve: name(), area: found.unfloored });
            }
        }
    }
    out
}

/// Where a volume and the space that a walkway needs meet.
fn taken(reserve: &Reserve, surface: &Surface, headroom: f32) -> Option<ConvexPolygon> {
    let (low, high) = match reserve.purpose {
        Purpose::Interior => (reserve.base - headroom, reserve.top()),
        Purpose::Shaft | Purpose::Void if reserve.admits_walkway(surface.id) => return None,
        Purpose::Shaft => (reserve.base - headroom, reserve.top()),
        // It keeps the space over a walkway free, so one may well run along its foot.
        Purpose::Void => (reserve.base + JOINT_TOLERANCE, reserve.top() - JOINT_TOLERANCE),
    };
    let (least, most) = surface.elevation_range();
    if most <= low || least >= high {
        return None;
    }
    let over = shared(&surface.boundary, &reserve.outline)?;
    between(surface, over, (low, high))
}

/// The part of a region over which a surface lies between two elevations.
pub(super) fn between(
    surface: &Surface,
    region: ConvexPolygon,
    (low, high): (f32, f32),
) -> Option<ConvexPolygon> {
    let slope = surface.gradient();
    let level = surface.height_at(Vec2::ZERO);
    if surface.is_flat() {
        return (low < level && level < high).then_some(region);
    }
    region.clip(slope, low - level)?.clip(-slope, level - high)
}

/// Largest area of a volume that leaves its building at one elevation.
fn outside(envelope: &Envelope, reserve: &Reserve) -> f32 {
    let levels = envelope.tiers.iter().flat_map(|t| [t.base, t.top]).collect();
    let left = stretches(levels, (reserve.base, reserve.top())).into_iter().map(|(low, high)| {
        let tiers: Vec<_> = envelope.plan_at((low + high) * 0.5).cloned().collect();
        let trimmed = core(&reserve.outline).into_iter().collect();
        missing(std::slice::from_ref(&reserve.outline), trimmed, &tiers)
    });
    left.fold(0.0, f32::max)
}
