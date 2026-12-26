//! S1: volumes fit inside their building, do not overlap, and are as high as they promise.

use std::collections::BTreeMap;

use crate::contract::clearance::{Above, above, cells};
use crate::contract::envelope::{Envelope, Purpose, Reserve};
use crate::structure::Structure;
use crate::surface::WalkMap;
use crate::tolerance::JOINT_TOLERANCE;

/// Plan area below which an overlap is a matter of rounding, in square meters.
const TRACE: f32 = 0.05;

/// What a reserved volume offers once everything standing in it is counted.
#[derive(Clone, Debug, PartialEq)]
pub struct Capacity {
    pub gross: f32,
    /// Area left between walls and columns.
    pub usable: f32,
    /// Lowest free height over the usable area, down to beams and ducts.
    pub clear_height: f32,
    /// Area with nothing solid to stand on.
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
        area: f32,
    },
    /// Two volumes claim the same place.
    Overlap {
        a: String,
        b: String,
        area: f32,
    },
    /// Takes the space above a floor that is already walked on.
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

/// Measures a volume at the centers of a square grid.
#[must_use]
pub fn measure(structure: &Structure, reserve: &Reserve, spacing: f32) -> Capacity {
    // Finishes and thresholds are not worth counting as obstacles.
    const STEP: f32 = 0.1;
    let points = cells(&reserve.outline, spacing);
    let gross = reserve.outline.area();
    let share = gross / points.len().max(1) as f32;
    let (mut usable, mut unfloored, mut clear_height) = (0.0, 0.0, f32::INFINITY);
    for p in points {
        if let Above::Free(height) = above(structure.solids(), p, reserve.base, STEP) {
            usable += share;
            clear_height = clear_height.min(height);
            let below = above(structure.solids(), p, reserve.base - 0.3, 0.2);
            let floored = match below {
                Above::Occupied => true,
                Above::Free(height) => (height - 0.3).abs() <= JOINT_TOLERANCE,
            };
            unfloored += if floored { 0.0 } else { share };
        }
    }
    Capacity { gross, usable, clear_height, unfloored }
}

/// Every volume that breaks its promise. `step` and `headroom` describe the space that walkways
/// need above them.
#[must_use]
pub fn misfits(
    envelopes: &[Envelope],
    reserves: &[Reserve],
    structure: &Structure,
    map: &WalkMap,
    headroom: f32,
    spacing: f32,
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
                    let area = outside(envelope, reserve, spacing);
                    if area > TRACE {
                        out.push(Misfit::OutsideEnvelope { reserve: name(), area });
                    }
                }
            }
        }
        for other in &reserves[i + 1..] {
            let stacked =
                reserve.base.max(other.base) + JOINT_TOLERANCE >= reserve.top().min(other.top());
            let shared = reserve.outline.intersection(&other.outline).map_or(0.0, |s| s.area());
            if !stacked && shared > TRACE {
                out.push(Misfit::Overlap { a: name(), b: other.name.clone(), area: shared });
            }
        }
        // A void keeps the space over a walkway free, so it may well cover one.
        let crossed = if reserve.purpose == Purpose::Void { &[] } else { map.surfaces() };
        for surface in crossed {
            let (low, high) = surface.elevation_range();
            if high + headroom <= reserve.base || low >= reserve.top() {
                continue;
            }
            let area = surface.boundary.intersection(&reserve.outline).map_or(0.0, |s| s.area());
            if area > TRACE {
                let surface = surface.name.clone();
                out.push(Misfit::OnWalkway { reserve: name(), surface, area });
            }
        }
        if reserve.purpose == Purpose::Interior {
            let found = measure(structure, reserve, spacing);
            if found.usable <= TRACE || found.clear_height < reserve.height - JOINT_TOLERANCE {
                let height = if found.usable <= TRACE { 0.0 } else { found.clear_height };
                out.push(Misfit::TooLow { reserve: name(), height });
            }
            if found.unfloored > TRACE {
                out.push(Misfit::NoFloor { reserve: name(), area: found.unfloored });
            }
        }
    }
    out
}

/// Area of a volume that leaves its building at some elevation.
fn outside(envelope: &Envelope, reserve: &Reserve, spacing: f32) -> f32 {
    let points = cells(&reserve.outline, spacing);
    let share = reserve.outline.area() / points.len().max(1) as f32;
    let count = (reserve.height / 0.5).ceil().max(1.0);
    let levels: Vec<f32> = (0..=count as u32)
        .map(|i| {
            let inset =
                JOINT_TOLERANCE + (reserve.height - 2.0 * JOINT_TOLERANCE) * i as f32 / count;
            reserve.base + inset
        })
        .collect();
    let leaves = |p: &glam::Vec2| levels.iter().any(|y| !envelope.holds(*p, *y, JOINT_TOLERANCE));
    points.iter().filter(|p| leaves(p)).count() as f32 * share
}
