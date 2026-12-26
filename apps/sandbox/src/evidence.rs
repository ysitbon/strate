//! Tells which parts are in the way, before any opening is shaped.
//!
//! An opening is wide and soft, so that its rim blends in. Its rim reaches parts that hide
//! nothing at all. Being near an opening is therefore no reason to open. A part has to stand
//! between the eye and something worth seeing: the room taken by a body, now or on its way.

use std::collections::HashMap;

use bevy::prelude::*;
use strate_core::assembly::Assembly;
use strate_core::geometry::OrientedBox;
use strate_core::id::PartId;
use strate_core::structure::Structure;

use crate::LogicalWorld;
use crate::dissolve::Paint;
use crate::occlusion::{Bulk, bulk};
use crate::region::{CLEAR, Region, clearance};
use crate::schedule::Phase;

/// A part that comes this close to a line of sight covers some of the body there, in meters.
/// The figure is 0.8 m wide.
pub const COVERS: f32 = 0.45;
/// A part already in the way remains so up to this distance.
pub const RELEASES: f32 = 0.75;

/// From the eye to a point that has to stay in sight.
#[derive(Clone, Copy, Debug)]
pub struct SightLine {
    pub eye: Vec3,
    pub target: Vec3,
    /// Still asked for. A target on its way out keeps open what it opened, and nothing more.
    pub wanted: bool,
}

/// Every line of sight worth keeping clear.
pub struct Targets {
    /// To the body, where it stands and where it is about to be.
    body: Vec<SightLine>,
    /// The same, then to the way ahead and the choices beside it.
    all: Vec<SightLine>,
}

impl Targets {
    /// `lead` is the distance walked while a part gives way. A part that is about to hide the
    /// body has to start before. The camera will have moved along with the body by then.
    pub fn of(region: &Region, eye: Vec3, lead: f32) -> Self {
        let mut lobes = region.lobes();
        let points = |[a, b]: [Vec3; 2]| [a, a.midpoint(b), b];
        let mut body = Vec::new();
        if let Some(now) = lobes.next() {
            let feet = now.ends[0] - Vec3::Y * now.lift[0];
            let shifts = std::iter::once(Vec3::ZERO).chain(region.steps(lead).map(|p| p - feet));
            body.extend(shifts.flat_map(|shift| {
                points(now.ends).map(|p| SightLine {
                    eye: eye + shift,
                    target: p + shift,
                    wanted: true,
                })
            }));
        }
        let way = lobes.flat_map(|lobe| {
            points(lobe.ends).map(|target| SightLine { eye, target, wanted: lobe.wanted })
        });
        let all = body.iter().copied().chain(way).collect();
        Self { body, all }
    }
}

/// Parts in the way, looked up on demand and remembered from one frame to the next.
#[derive(Resource, Default)]
pub struct Evidence {
    before: HashMap<PartId, bool>,
    now: HashMap<PartId, bool>,
}

/// What the answers depend on during one frame.
pub struct View<'a> {
    pub targets: &'a Targets,
    pub structure: &'a Structure,
    pub assembly: &'a Assembly,
}

impl Evidence {
    pub fn clear(&mut self) {
        *self = Self::default();
    }

    /// Starts a frame. After a cut there is nothing to be consistent with.
    pub fn renew(&mut self, cut: bool) {
        std::mem::swap(&mut self.before, &mut self.now);
        self.now.clear();
        if cut {
            self.before.clear();
        }
    }

    /// Whether a part may open. Dressing gives way with the mass it is fixed to.
    pub fn justifies(&mut self, view: &View, part: PartId) -> bool {
        let assembly = view.assembly;
        let host = assembly.index(part).map_or(part, |i| assembly.parts()[assembly.host(i)]);
        self.covers(view, part) || (host != part && self.covers(view, host))
    }

    fn covers(&mut self, view: &View, part: PartId) -> bool {
        if let Some(known) = self.now.get(&part) {
            return *known;
        }
        let held = self.before.get(&part) == Some(&true);
        let margin = if held { RELEASES } else { COVERS };
        let covers = view.structure.part(part).is_some_and(|p| {
            // A slender part never hides a route, only a piece of the body.
            let slender = bulk(&p.shape) == Bulk::Slender;
            let targets = if slender { &view.targets.body } else { &view.targets.all };
            targets.iter().any(|t| (held || t.wanted) && hides(&p.shape, *t, margin))
        });
        self.now.insert(part, covers);
        covers
    }
}

/// Outlines the parts that an opening reaches: orange when they are in the way and open, pale
/// when they hide nothing and stay whole.
pub fn overlay_plugin(app: &mut App) {
    app.add_systems(Update, draw.after(Phase::Occlude));
}

fn draw(paint: Res<Paint>, evidence: Res<Evidence>, world: Res<LogicalWorld>, mut gizmos: Gizmos) {
    if *paint != Paint::Region {
        return;
    }
    for (part, in_the_way) in &evidence.now {
        let Some(part) = world.0.structure.part(*part) else { continue };
        let color = if *in_the_way {
            Color::linear_rgb(1.0, 0.3, 0.05)
        } else {
            Color::linear_rgba(0.6, 0.8, 0.9, 0.35)
        };
        gizmos.cube(crate::projection::unit_box(&part.shape), color);
    }
}

/// Whether a box passes between the eye and a target, or within `margin` meters of it as seen
/// from the eye.
pub fn hides(shape: &OrientedBox, line: SightLine, margin: f32) -> bool {
    let SightLine { eye, target, .. } = line;
    // The first test is cheap, and wider than the last one.
    shape.meets_segment(target, eye, margin)
        && clearance(shape, eye, target) < CLEAR[1]
        && gap(shape, eye, target) < margin
}

/// Distance between a box and a line of sight, in meters at the depth of the target.
pub fn gap(shape: &OrientedBox, eye: Vec3, target: Vec3) -> f32 {
    if shape.meets_segment(target, eye, 0.0) {
        return 0.0;
    }
    let inverse = shape.rotation.inverse();
    let (start, sight) = (inverse * (target - shape.center), inverse * (eye - target));
    // What stands closer to the eye covers more.
    let at = |t: f32| {
        let outside = (start + sight * t).abs() - shape.half;
        outside.max(Vec3::ZERO).length() / (1.0 - t)
    };
    // The distance has a single valley along the line.
    let (mut low, mut high) = (0.0, 0.98);
    for _ in 0..20 {
        let third = (high - low) / 3.0;
        if at(low + third) <= at(high - third) {
            high -= third;
        } else {
            low += third;
        }
    }
    at(low).min(at(high))
}

#[cfg(test)]
mod tests {
    use super::*;

    const EYE: Vec3 = Vec3::new(16.0, 20.0, 16.0);

    #[test]
    fn a_gap_is_measured_where_the_target_stands() {
        let target = Vec3::Y;
        let along = (EYE - target).normalize();
        let side = along.cross(Vec3::Y).normalize();
        for depth in [0.0, 5.0, 14.0] {
            let cube = |offset: f32| OrientedBox {
                center: target + along * depth + side * offset,
                half: Vec3::splat(0.01),
                rotation: Quat::IDENTITY,
            };
            let closer = EYE.distance(target) / (EYE.distance(target) - depth);
            assert_eq!(gap(&cube(0.0), EYE, target), 0.0);
            let seen = gap(&cube(1.0), EYE, target);
            assert!((seen - closer).abs() < 0.05, "{depth} m in front: {seen}, not {closer}");
        }
    }

    #[test]
    fn a_wall_behind_or_beside_a_target_hides_nothing() {
        let to = |target| SightLine { eye: EYE, target, wanted: true };
        let wall = OrientedBox::upright(Vec2::ZERO, Vec2::new(0.4, 12.0), 0.0, 4.0, 0.0);
        let hidden = |x: f32| hides(&wall, to(Vec3::new(x, 0.5, 0.0)), RELEASES);
        assert!(!hidden(0.55), "a body leaning on its near side");
        assert!(hidden(-0.55), "a body behind it");
        let past = to(Vec3::new(-0.55, 0.5, 8.5));
        assert!(!hides(&wall, past, COVERS), "past its end");
    }
}
