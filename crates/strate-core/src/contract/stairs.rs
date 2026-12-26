//! S3: flights rise gently enough, end on real landings, and nobody hits their head.

use std::collections::BTreeSet;

use glam::{Vec2, Vec3Swizzles};

use crate::contract::clearance::headroom;
use crate::contract::envelope::Reserve;
use crate::geometry::{OrientedBox, perp};
use crate::id::PartId;
use crate::structure::{Role, Structure};
use crate::surface::{Portal, Surface, WalkMap};

/// What a world accepts as a stair.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StairRule {
    /// Slopes from this gradient on are stairs. Gentler ones are ramps.
    pub gradient: f32,
    pub riser: f32,
    /// Shortest tread, between landings.
    pub tread: f32,
    pub headroom: f32,
    /// Shortest landing, along the flight.
    pub landing: f32,
    /// Solids below this height above the walking line do not count as obstacles.
    pub step: f32,
    /// Width along the closed edges left to rails and jambs. Nothing is checked there, so it
    /// has to stay smaller than what a flight can spare.
    pub edging: f32,
}

/// Measurements of one flight.
#[derive(Clone, Debug, PartialEq)]
pub struct Flight {
    pub name: String,
    pub rise: f32,
    pub run: f32,
    pub width: f32,
    pub risers: u32,
    /// Depth of a tread. The last riser ends on the landing, so there is one tread less.
    pub tread: f32,
    pub headroom: f32,
    /// Free depth beyond the lower and the upper end. `None` where nothing is connected.
    pub landings: [Option<f32>; 2],
}

#[derive(Clone, Debug, PartialEq)]
pub enum StairFault {
    /// Too little run for its rise.
    Steep { flight: String, tread: f32 },
    /// An end leads nowhere, or to a landing too short to turn on.
    Landing { flight: String, depth: f32 },
    /// Something hangs over it, such as the slab of the next storey.
    Low { flight: String, headroom: f32 },
}

/// Every stair of a map, in stable identity order.
#[must_use]
pub fn flights(structure: &Structure, map: &WalkMap, rule: &StairRule) -> Vec<Flight> {
    let steep = map.surfaces().iter().filter(|s| s.gradient().length() >= rule.gradient);
    steep.map(|s| flight(structure, map, rule, s)).collect()
}

fn flight(structure: &Structure, map: &WalkMap, rule: &StairRule, surface: &Surface) -> Flight {
    let uphill = surface.gradient().normalize();
    let (low, high) = surface.elevation_range();
    let extent = |axis: Vec2| {
        let along = surface.boundary.points().iter().map(|p| axis.dot(*p));
        let (min, max) = along.fold((f32::MAX, f32::MIN), |(a, b), v| (a.min(v), b.max(v)));
        max - min
    };
    let (rise, run) = (high - low, extent(uphill));
    let risers = (rise / rule.riser - 1e-3).ceil().max(1.0) as u32;
    let landing = |level: f32, away: Vec2| {
        let ends = map.exits(surface.id).filter(|p| (p.middle().y - level).abs() < 0.05);
        ends.filter_map(|portal| depth(map, surface, portal, away)).max_by(f32::total_cmp)
    };
    Flight {
        name: surface.name.clone(),
        rise,
        run,
        width: extent(Vec2::new(-uphill.y, uphill.x)),
        risers,
        tread: run / (risers - 1).max(1) as f32,
        headroom: headroom(structure, map, surface, rule.step, rule.edging),
        landings: [landing(low, -uphill), landing(high, uphill)],
    }
}

/// How far a person can go straight on beyond a portal before leaving the floor there.
fn depth(map: &WalkMap, from: &Surface, portal: &Portal, away: Vec2) -> Option<f32> {
    let floor = map.surface(portal.other(from.id)).filter(|s| s.is_flat())?;
    let start = portal.middle().xz();
    // Distance along `away` to the first edge that faces it.
    let exits = floor.boundary.edges().filter_map(|(a, b)| {
        let inward = perp((b - a).normalize());
        let closing = -inward.dot(away);
        (closing > 1e-4).then(|| inward.dot(start - a) / closing)
    });
    Some(exits.fold(f32::INFINITY, f32::min).max(0.0))
}

#[must_use]
pub fn stair_faults(flights: &[Flight], rule: &StairRule) -> Vec<StairFault> {
    let mut out = Vec::new();
    for found in flights {
        let flight = || found.name.clone();
        if found.tread < rule.tread - 1e-3 {
            out.push(StairFault::Steep { flight: flight(), tread: found.tread });
        }
        let depth = found.landings.map(|d| d.unwrap_or(0.0)).into_iter().fold(f32::MAX, f32::min);
        if depth < rule.landing - 1e-3 {
            out.push(StairFault::Landing { flight: flight(), depth });
        }
        if found.headroom < rule.headroom {
            out.push(StairFault::Low { flight: flight(), headroom: found.headroom });
        }
    }
    out
}

/// Slabs, beams, and masses that cross a shaft or a protected void. What may stand in a stair
/// shaft, its own flights and landings, is walkable and therefore left out.
#[must_use]
pub fn shaft_blockers(structure: &Structure, reserve: &Reserve) -> BTreeSet<PartId> {
    let (min, max) = reserve.outline.bounds();
    let (low, high) = (reserve.base + 0.02, reserve.top() - 0.02);
    let volume = OrientedBox::upright((min + max) * 0.5, max - min, low, high, 0.0);
    let near = structure.solids().parts_near(&volume.bounds(), 0.0);
    let crosses = |id: &PartId| {
        structure.part(*id).is_some_and(|part| {
            let shared = part
                .shape
                .footprint_between(low, high)
                .and_then(|own| own.intersection(&reserve.outline))
                .map_or(0.0, |s| s.area());
            part.surface.is_none() && part.role != Role::Trim && shared > 0.02
        })
    };
    near.into_iter().filter(crosses).collect()
}
