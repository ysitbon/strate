//! What stands between the camera and the figure, and between the camera and the ground around it.
//!
//! Lines of sight start at the target and end at the camera, so nothing behind the figure or
//! beside the line counts. They cross the built geometry, never what is drawn of it: a building
//! that already gave way is still found in the way.

use std::collections::BTreeMap;

use bevy::math::Vec3Swizzles;
use bevy::prelude::*;
use strate_core::geometry::{Bounds, OrientedBox, perp};
use strate_core::surface::WalkMap;
use strate_core::vicinity::Vicinity;

use crate::study::blocks::{BlockId, Blocks};
use crate::verdict::Masses;

/// Heights of the points looked for on the figure, and how far they are to each side.
const BODY: [f32; 3] = [0.3, 0.95, 1.6];
const SIDE: f32 = 0.2;
/// A line starts this far from the figure. What touches it does not hide it.
const SKIN: f32 = 0.3;
/// Height of the points looked for on the ground.
const GROUND: f32 = 0.1;
/// Distance between two of them, in meters.
const SPACING: f32 = 1.5;
/// The next steps are read on a finer grid, this far around the feet, in meters.
const STEPS: [f32; 2] = [1.0, 3.0];
/// Height of someone who stands further along the way.
const WAIST: f32 = 1.0;
/// Lines of sight of one measure, one for each bit of a mask.
const LINES: usize = 64;

/// Targets by number, one bit each.
pub type Mask = u64;

/// What has to stay readable: the figure, and the ground it can reach in a few steps.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Targets {
    points: Vec<Vec3>,
    body: usize,
}

impl Targets {
    /// The ground is read on a grid that does not move with the feet, across every floor within a
    /// walk of `reach`, then along the way ahead. A landing or a junction that close is a part of
    /// it.
    pub fn around(
        map: &WalkMap,
        vicinity: &Vicinity,
        feet: Vec3,
        eye: Vec3,
        ahead: &[Vec3],
        reach: f32,
    ) -> Self {
        let across = perp((eye - feet).xz().normalize_or_zero()) * SIDE;
        let across = Vec3::new(across.x, 0.0, across.y);
        let body = BODY.iter().flat_map(|y| [-1.0, 1.0].map(|s| feet + Vec3::Y * *y + across * s));
        let mut points: Vec<Vec3> = body.collect();
        let count = points.len();
        let mut spots: Vec<(f32, Vec3)> =
            vicinity.spots(map, SPACING, reach).map(|s| (s.distance, s.at)).collect();
        // The nearest ones first. Two floors may share a corner.
        spots.sort_by(|a, b| {
            let plan = |p: Vec3| [p.x, p.y, p.z].map(|v| (v * 1000.0) as i64);
            a.0.total_cmp(&b.0).then(plan(a.1).cmp(&plan(b.1)))
        });
        let spots = spots.into_iter().map(|(_, at)| at);
        let room = LINES - count - ahead.len();
        points.extend(ahead.iter().copied().chain(spots.take(room)).map(|p| p + Vec3::Y * GROUND));
        Self { points, body: count }
    }

    /// The figure, the ground under its next steps on every side, and the way that it heads for:
    /// the next tread, the turn, the landing. A floor that is merely close is no part of it.
    pub fn immediate(
        map: &WalkMap,
        vicinity: &Vicinity,
        feet: Vec3,
        eye: Vec3,
        ahead: &[Vec3],
    ) -> Self {
        let Self { mut points, body } =
            Self::around(map, &Vicinity::default(), feet, eye, &[], 0.0);
        let way = |p: &Vec3| [GROUND, WAIST].map(|y| *p + Vec3::Y * y);
        points.extend(ahead.iter().flat_map(way));
        let [spacing, reach] = STEPS;
        let mut spots: Vec<(f32, Vec3)> =
            vicinity.spots(map, spacing, reach).map(|s| (s.distance, s.at)).collect();
        spots.sort_by(|a, b| a.0.total_cmp(&b.0));
        let room = LINES - points.len();
        points.extend(spots.into_iter().take(room).map(|(_, at)| at + Vec3::Y * GROUND));
        Self { points, body }
    }

    /// Lowest ground or foot to keep in view.
    pub fn lowest(&self) -> f32 {
        self.points[self.body..].iter().map(|p| p.y - GROUND).fold(f32::MAX, f32::min)
    }

    /// Share of the figure, then of the ground, among the targets of a mask.
    pub fn shares(&self, mask: Mask) -> [f32; 2] {
        let body = (1_u64 << self.body) - 1;
        let ground = self.points.len() - self.body;
        [
            (mask & body).count_ones() as f32 / self.body.max(1) as f32,
            (mask & !body).count_ones() as f32 / ground.max(1) as f32,
        ]
    }

    /// Calls `visit` with every part that crosses a line of sight, the number of that line and the
    /// two points where it goes in and out.
    pub fn cross(
        &self,
        masses: &Masses,
        eye: Vec3,
        counts: impl Fn(usize) -> bool,
        mut visit: impl FnMut(usize, usize, [Vec3; 2]),
    ) {
        let Some(&first) = self.points.first() else { return };
        let start = |p: Vec3| p + (eye - p).normalize_or_zero() * SKIN;
        let starts: Vec<Vec3> = self.points.iter().map(|p| start(*p)).collect();
        let min = starts.iter().fold(eye, |a, b| a.min(*b));
        let max = starts.iter().fold(eye, |a, b| a.max(*b));
        // All lines lie in a cone that closes at the camera.
        let axis = eye - first;
        let length = axis.length_squared().max(1e-6);
        let widest = starts.iter().map(|p| p.distance(first)).fold(0.0, f32::max);
        masses.structure.solids().for_each_near(&Bounds::new(min, max), 0.0, |solid| {
            let share = ((solid.shape.center - first).dot(axis) / length).clamp(0.0, 1.0);
            let off = (solid.shape.center - first - axis * share).length();
            if off > widest + solid.shape.half.length() {
                return;
            }
            let Some(part) = masses.assembly.index(solid.part).filter(|i| counts(*i)) else {
                return;
            };
            for (n, from) in starts.iter().enumerate() {
                if let Some(ends) = solid.shape.crossing(*from, eye, 0.0) {
                    visit(part, n, ends.map(|t| from.lerp(eye, t)));
                }
            }
        });
    }
}

/// What a block hides, and how far it is from the figure.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Hidden {
    pub mask: Mask,
    /// Distance to its nearest solid, whatever the zoom. Infinite beyond the reach of the search.
    pub distance: f32,
}

/// One look from the camera.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Reading {
    pub targets: Targets,
    /// Every block in the way, decks included.
    pub blocks: BTreeMap<BlockId, Hidden>,
    /// Hidden by the ground itself, which never leaves.
    pub ground: Mask,
    /// Hidden by the wing that the figure is in.
    pub own: Mask,
}

impl Reading {
    /// `wing` is the one that the figure is in, and `building` the whole of it.
    pub fn take(
        masses: &Masses,
        blocks: &Blocks,
        targets: Targets,
        eye: Vec3,
        feet: Vec3,
        [building, wing]: [Option<BlockId>; 2],
        reach: f32,
    ) -> Self {
        let mut out = Self { targets, ..default() };
        let Self { targets, blocks: found, ground, own } = &mut out;
        targets.cross(
            masses,
            eye,
            |part| blocks.hides(part),
            |part, line, _| {
                let bit = 1 << line;
                match blocks.of_part(part, building) {
                    None => *ground |= bit,
                    block if block == wing => *own |= bit,
                    Some(block) => {
                        let fresh = Hidden { mask: 0, distance: f32::INFINITY };
                        found.entry(block).or_insert(fresh).mask |= bit;
                    }
                }
            },
        );
        let around = Bounds::new(feet, feet + Vec3::Y * BODY[2]);
        masses.structure.solids().for_each_near(&around, reach, |solid| {
            let part = masses.assembly.index(solid.part).filter(|i| blocks.hides(*i));
            let block = part.and_then(|part| blocks.of_part(part, building));
            if let Some(hidden) = block.and_then(|block| found.get_mut(&block)) {
                let gap = BODY.map(|y| gap(&solid.shape, feet + Vec3::Y * y));
                hidden.distance = gap.into_iter().fold(hidden.distance, f32::min);
            }
        });
        out
    }

    pub fn shares(&self, mask: Mask) -> [f32; 2] {
        self.targets.shares(mask)
    }
}

/// Distance from a point to a box.
pub fn gap(shape: &OrientedBox, at: Vec3) -> f32 {
    let local = shape.rotation.inverse() * (at - shape.center);
    (local.abs() - shape.half).max(Vec3::ZERO).length()
}
