//! Decides which part shows where two of them share a visible plane.
//!
//! Construction is full of flush faces: a pilaster ends with its wall, a pillar stops at the top
//! of its capital. The structure is right to describe them that way, but two surfaces drawn at
//! the same depth have no winner. The picture then depends on rounding, and on the order in
//! which the GPU happens to draw, which changes from one image to the next.
//!
//! Each shared plane gets one owner. The other part stands a few millimeters proud of it, as a
//! real joint would. Only drawn boxes move. Collisions, supports, and cuts keep the exact shape.
//!
//! A part is drawn in several sections, and the cuts between them show through a wall that
//! dissolves. Cuts follow the same rule.
//!
//! The hybrid view also cuts masses at a height that depends on the floor being shown. Such a cut
//! gives way to any natural top it would meet.
//!
//! Parts that look the same may share a plane: the crossing panels of a drum are meant to merge.
//! When two of them are set end to end, like the lengths of a handrail, the end of one can still
//! show through along the edge. Each enters the other by one step, which buries both ends.

use std::collections::{HashMap, HashSet};

use bevy::math::Vec3Swizzles;
use bevy::prelude::*;
use strate_core::geometry::{Bounds, OrientedBox};
use strate_core::id::PartId;
use strate_core::structure::{Part, Structure};

use crate::projection::pieces;

/// Faces closer than this compete for the same pixels, in meters.
const FLUSH: f32 = 0.003;
/// Distance between two faces once they are told apart. A quarter of a pixel in the player view.
const STEP: f32 = 0.004;
/// Faces this close to one another are told apart together. Moving one could make it meet
/// the next.
const NEARBY: f32 = 0.04;

/// How far below a floor a mass is cut when it is cut at that floor, in meters. The floor keeps
/// the plane. Half steps are free: parts that end flush with a floor recede by whole ones.
pub const UNDER_FLOOR: f32 = 1.5 * STEP;

/// How far a part is drawn from its exact shape, in signed steps.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Steps {
    /// Outer faces: low then high, along each axis.
    faces: [[i8; 2]; 3],
    /// Every cut between two sections. They grow into each other, so no gap can open.
    cuts: i8,
}

/// Steps of the parts that need any.
#[derive(Default)]
pub struct Joints(HashMap<PartId, Steps>);

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
enum Side {
    /// Axis, then low or high.
    Outer(usize, usize),
    Cut,
}

/// One face of the part at this index.
type Face = (usize, Side);

/// Two faces in nearly one plane, and how far the first one stands in front of the second.
type Pair = ((usize, usize), (usize, usize), f32);

#[derive(Clone, Copy, PartialEq)]
enum Facing {
    Same,
    Opposite,
}

impl Joints {
    pub fn of(structure: &Structure) -> Self {
        let parts: Vec<&Part> = structure.parts().collect();
        let index: HashMap<PartId, usize> =
            parts.iter().enumerate().map(|(i, p)| (p.id, i)).collect();
        let mut shared: HashMap<Face, Vec<(Face, f32)>> = HashMap::new();
        let mut touching: HashSet<Face> = HashSet::new();
        let sections: Vec<Vec<OrientedBox>> = parts.iter().map(|part| pieces(part)).collect();
        for (i, part) in parts.iter().enumerate() {
            let near = structure.solids().parts_near(&part.shape.bounds(), NEARBY);
            for j in near.into_iter().filter_map(|id| index.get(&id).copied()) {
                if j <= i {
                    continue;
                }
                let other = &parts[j].shape;
                if looks_like(part, parts[j]) {
                    let ends = paired_faces(&part.shape, other, Facing::Opposite, FLUSH, -FLUSH);
                    for (a, b, _) in ends {
                        touching.insert((i, Side::Outer(a.0, a.1)));
                        touching.insert((j, Side::Outer(b.0, b.1)));
                    }
                    continue;
                }
                for a in &sections[i] {
                    let bounds = a.bounds();
                    let near = |b: &&OrientedBox| bounds.overlaps(&b.bounds(), -NEARBY);
                    for b in sections[j].iter().filter(near) {
                        for (from, to, gap) in paired_faces(a, b, Facing::Same, NEARBY, NEARBY) {
                            let from = (i, side_of(&part.shape, a, from));
                            let to = (j, side_of(other, b, to));
                            shared.entry(from).or_default().push((to, gap));
                            shared.entry(to).or_default().push((from, -gap));
                        }
                    }
                }
            }
        }
        // A floor never moves. Then the heavier part keeps the plane, and dressing stands proud.
        let rank = |i: usize| (parts[i].surface.is_none(), parts[i].role, parts[i].id);
        touching.retain(|(i, _)| parts[*i].surface.is_none());
        let mut faces: Vec<Face> = shared.keys().chain(&touching).copied().collect();
        faces.sort_by_key(|&(i, side)| (rank(i), side));
        faces.dedup();
        let mut chosen: HashMap<Face, i8> = HashMap::new();
        for face in faces {
            let others = shared.get(&face).map_or(&[][..], Vec::as_slice);
            let taken = |step: i8| {
                others.iter().any(|(other, gap)| {
                    let settled = chosen.get(other);
                    settled.is_some_and(|s| (gap + STEP * f32::from(step - s)).abs() < FLUSH)
                })
            };
            let below_a_floor = face.1 != Side::Cut
                && others.iter().any(|(other, _)| parts[other.0].surface.is_some());
            let direction = if below_a_floor { -1 } else { 1 };
            let first = i8::from(!below_a_floor && touching.contains(&face));
            let free = (first..i8::MAX).map(|n| n * direction).find(|&step| !taken(step));
            chosen.insert(face, free.unwrap_or(0));
        }
        let mut joints = Self::default();
        for ((i, side), step) in chosen.into_iter().filter(|(_, step)| *step != 0) {
            let steps = joints.0.entry(parts[i].id).or_default();
            match side {
                Side::Outer(axis, side) => steps.faces[axis][side] = step,
                Side::Cut => steps.cuts = step,
            }
        }
        joints
    }

    pub fn steps(&self, part: PartId) -> Steps {
        self.0.get(&part).copied().unwrap_or_default()
    }

    /// Plane of the top of a part as it is drawn.
    fn drawn_top(&self, part: &Part) -> Option<Vec3> {
        let (axis, normal) = upper_face(&part.shape)?;
        let side = usize::from(part.shape.axes()[axis].y > 0.0);
        let shift = STEP * f32::from(self.steps(part.id).faces[axis][side]);
        Some(top_of(&part.shape)? + Vec3::Z * (shift / normal.y))
    }

    /// Where to cut `parts` when `plane` is asked for.
    ///
    /// Joints are settled once, from faces that never move. A cut makes a new face that follows
    /// the floor in view, and floors, sills and ledges share round heights. The cut then gives
    /// way: it stops under the natural top it would have shared a plane with.
    pub fn clear_cut(&self, structure: &Structure, parts: &[PartId], plane: Vec3) -> Vec3 {
        let shapes = parts.iter().filter_map(|id| structure.part(*id)).map(|p| p.shape.bounds());
        let Some(reach) =
            shapes.reduce(|a, b| Bounds { min: a.min.min(b.min), max: a.max.max(b.max) })
        else {
            return plane;
        };
        let near = structure.solids().parts_near(&reach, NEARBY);
        let tops = near.iter().filter_map(|id| self.drawn_top(structure.part(*id)?));
        yield_to(plane, reach.min.midpoint(reach.max).xz(), tops)
    }
}

/// Lowers a cut plane until it is clear of every top parallel to it.
fn yield_to(plane: Vec3, at: Vec2, tops: impl Iterator<Item = Vec3>) -> Vec3 {
    let height = |plane: Vec3| plane.xy().dot(at) + plane.z;
    let parallel = |top: &Vec3| top.xy().distance_squared(plane.xy()) < 1e-6;
    let mut tops: Vec<f32> = tops.filter(parallel).map(height).collect();
    // From the highest down, so that going under one never comes back to a previous one.
    tops.sort_by(|a, b| b.total_cmp(a));
    let asked = height(plane);
    let settled = tops.iter().fold(asked, |level, top| {
        if (level - top).abs() < FLUSH { top - UNDER_FLOOR } else { level }
    });
    plane + Vec3::Z * (settled - asked)
}

/// Plane of the upper face of a box: slope along X and Z, then elevation at the origin. None
/// when no face looks up.
pub fn top_of(shape: &OrientedBox) -> Option<Vec3> {
    let (axis, normal) = upper_face(shape)?;
    let at = shape.center + normal * shape.half[axis];
    let slope = Vec2::new(-normal.x, -normal.z) / normal.y;
    Some(slope.extend(at.y - slope.dot(at.xz())))
}

/// The axis whose face looks up the most, and its direction.
fn upper_face(shape: &OrientedBox) -> Option<(usize, Vec3)> {
    let axes = shape.axes();
    let axis = (0..3).max_by(|&a, &b| axes[a].y.abs().total_cmp(&axes[b].y.abs()))?;
    let normal = axes[axis] * axes[axis].y.signum();
    (normal.y > 0.5).then_some((axis, normal))
}

/// Whether two parts have the same color in every display mode.
fn looks_like(a: &Part, b: &Part) -> bool {
    (a.role, a.group, a.era) == (b.role, b.group, b.era)
}

/// Whether a face of a piece lies on the outside of the part it was cut from.
fn is_outer(whole: &OrientedBox, piece: &OrientedBox, axis: usize, side: usize) -> bool {
    let sign = if side == 0 { -1.0 } else { 1.0 };
    let at = (piece.center - whole.center).dot(whole.axes()[axis]);
    (whole.half[axis] - (sign * at + piece.half[axis])).abs() < 1e-3
}

fn side_of(whole: &OrientedBox, piece: &OrientedBox, (axis, side): (usize, usize)) -> Side {
    if is_outer(whole, piece, axis, side) { Side::Outer(axis, side) } else { Side::Cut }
}

/// A piece of `whole` as it is drawn.
pub fn dress(whole: &OrientedBox, piece: &OrientedBox, steps: Steps) -> OrientedBox {
    let mut drawn = *piece;
    for axis in 0..3 {
        for (side, sign) in [(0, -1.0), (1, 1.0)] {
            let outer = is_outer(whole, piece, axis, side);
            let step = if outer { steps.faces[axis][side] } else { steps.cuts };
            let shift = STEP * f32::from(step);
            drawn.half[axis] += shift * 0.5;
            drawn.center += piece.axes()[axis] * (sign * shift * 0.5);
        }
    }
    drawn
}

/// Pairs of faces at most `flush` apart in depth and `margin` apart across.
fn paired_faces(
    a: &OrientedBox,
    b: &OrientedBox,
    facing: Facing,
    flush: f32,
    margin: f32,
) -> Vec<Pair> {
    let (own, other) = (a.axes(), b.axes());
    let mut out = Vec::new();
    for (i, &axis) in own.iter().enumerate() {
        for (j, across) in other.iter().enumerate() {
            let along = axis.dot(*across);
            if along.abs() < 0.999_99 || !overlap_across(a, b, axis, margin) {
                continue;
            }
            for (side, sign) in [(0, -1.0), (1, 1.0)] {
                let normal = axis * sign;
                let reach = |s: &OrientedBox, half: f32| s.center.dot(normal) + half;
                let ahead = if facing == Facing::Same { 1.0 } else { -1.0 };
                let gap = reach(a, a.half[i]) - reach(b, ahead * b.half[j]);
                if gap.abs() < flush {
                    let same_side = (along > 0.0) == (facing == Facing::Same);
                    out.push(((i, side), (j, if same_side { side } else { 1 - side }), gap));
                }
            }
        }
    }
    out
}

/// Whether two boxes come within `margin` when seen along `normal`, an axis of both.
fn overlap_across(a: &OrientedBox, b: &OrientedBox, normal: Vec3, margin: f32) -> bool {
    let gap = b.center - a.center;
    let across = a.axes().into_iter().chain(b.axes()).filter(|d| d.dot(normal).abs() < 0.5);
    let reach = |s: &OrientedBox, d: Vec3| {
        s.axes().iter().zip(s.half.to_array()).map(|(axis, h)| axis.dot(d).abs() * h).sum::<f32>()
    };
    across.into_iter().all(|d| gap.dot(d).abs() < reach(a, d) + reach(b, d) + margin)
}

#[cfg(test)]
mod tests {
    use district_demo::{District, Layout, Stage};

    use crate::scenes::Scene;
    use strate_core::geometry::Bounds;
    use strate_core::structure::{Era, Role};

    use super::*;

    fn part(name: &str, group: &str, role: Role, min: [f32; 3], max: [f32; 3]) -> Part {
        let shape = OrientedBox::from_bounds(Bounds::new(Vec3::from(min), Vec3::from(max)));
        Part::new(name, group, Era(0), role, shape)
    }

    /// A wall whose pilaster ends flush with it, and two panels of one drum.
    fn corner() -> Vec<Part> {
        vec![
            part("wall", "house", Role::Wall, [0.0, 0.0, 0.0], [8.0, 4.0, 1.0]),
            part("pilaster", "house", Role::Trim, [7.6, 0.0, 0.5], [8.0, 4.0, 1.3]),
            part("belt", "yard", Role::Trim, [7.0, 1.0, 0.2], [8.0, 1.4, 1.1]),
            part("drum/0", "drum", Role::Slab, [20.0, 0.0, 0.0], [24.0, 1.0, 1.0]),
            part("drum/1", "drum", Role::Slab, [21.5, 0.0, -1.5], [22.5, 1.0, 2.5]),
        ]
    }

    /// Pairs of parts that look different and are still drawn in one plane.
    fn ties(structure: &Structure) -> Vec<String> {
        let joints = Joints::of(structure);
        let drawn = |p: &Part| -> Vec<OrientedBox> {
            pieces(p).iter().map(|piece| dress(&p.shape, piece, joints.steps(p.id))).collect()
        };
        let meet = |a: &Part, b: &Part| {
            let others = drawn(b);
            drawn(a).iter().any(|a| {
                let near = |b: &&OrientedBox| a.bounds().overlaps(&b.bounds(), -0.01);
                others
                    .iter()
                    .filter(near)
                    .any(|b| !paired_faces(a, b, Facing::Same, 0.002, -0.001).is_empty())
            })
        };
        let mut out = Vec::new();
        for a in structure.parts() {
            let near = structure.solids().parts_near(&a.shape.bounds(), 0.01);
            for b in near.into_iter().filter(|id| *id > a.id) {
                let b = structure.part(b).unwrap();
                let floors = a.surface.is_some() && b.surface.is_some();
                if !floors && !looks_like(a, b) && meet(a, b) {
                    out.push(format!("{} ~ {}", a.name, b.name));
                }
            }
        }
        out
    }

    fn largest(steps: &Steps) -> i8 {
        steps.faces.as_flattened().iter().fold(steps.cuts, |most, step| most.max(step.abs()))
    }

    #[test]
    fn flush_parts_are_told_apart_and_matching_ones_are_left_alone() {
        let structure = Structure::new(corner()).unwrap();
        let joints = Joints::of(&structure);
        let steps = |name: &str| joints.steps(PartId::from_name(name));
        assert_eq!(steps("wall"), Steps::default(), "the heavier part keeps the plane");
        let ends = [steps("pilaster").faces[0][1], steps("belt").faces[0][1]];
        assert!(ends == [1, 2] || ends == [2, 1], "{ends:?}");
        assert_eq!(steps("drum/0"), Steps::default());
        assert_eq!(steps("drum/1"), Steps::default());
        assert_eq!(ties(&structure), Vec::<String>::new());
    }

    #[test]
    fn parts_set_end_to_end_enter_each_other() {
        let parts = [
            part("rail/0", "yard", Role::Beam, [0.0, 0.0, 0.0], [2.0, 0.1, 0.1]),
            part("rail/1", "yard", Role::Beam, [2.0, 0.0, 0.0], [4.0, 0.1, 0.1]),
            part("apart", "yard", Role::Beam, [4.1, 0.0, 0.0], [6.0, 0.1, 0.1]),
        ];
        let joints = Joints::of(&Structure::new(parts).unwrap());
        let faces = |name: &str| joints.steps(PartId::from_name(name)).faces;
        assert_eq!(faces("rail/0"), [[0, 1], [0, 0], [0, 0]]);
        assert_eq!(faces("rail/1"), [[1, 0], [0, 0], [0, 0]]);
        assert_eq!(faces("apart"), [[0, 0]; 3]);
    }

    #[test]
    fn a_floor_never_moves_and_what_meets_it_recedes() {
        let mut parts = corner();
        let mut floor = part("floor", "ways", Role::Deck, [0.0, 3.5, 0.0], [8.0, 4.0, 6.0]);
        floor.surface = Some(strate_core::id::SurfaceId::from_name("floor"));
        parts.push(floor);
        let joints = Joints::of(&Structure::new(parts).unwrap());
        assert_eq!(joints.steps(PartId::from_name("floor")), Steps::default());
        assert_eq!(joints.steps(PartId::from_name("wall")).faces[1][1], -1);
    }

    #[test]
    fn a_cut_goes_under_the_tops_it_would_meet() {
        let level = |plane: Vec3, tops: &[f32]| {
            yield_to(plane, Vec2::ZERO, tops.iter().map(|top| Vec3::Z * *top)).z
        };
        let close = |a: f32, b: f32| (a - b).abs() < 1e-5;
        let cut = Vec3::Z * 0.8;
        assert_eq!(level(cut, &[]), 0.8);
        assert_eq!(level(cut, &[0.7, 0.81]), 0.8, "nothing in the way");
        assert!(close(level(cut, &[0.8]), 0.8 - UNDER_FLOOR));
        // One step lower stands another joint, then a third one.
        let stack = [0.8 - 2.0 * STEP, 0.8, 0.8 - STEP];
        let settled = level(cut, &stack);
        assert!(stack.iter().all(|top| (settled - top).abs() >= FLUSH), "{settled}");
        assert!(settled > 0.8 - 5.0 * STEP, "{settled}");
        let leaning = Vec3::new(0.2, 0.0, 0.8);
        assert_eq!(level(leaning, &[0.8]), 0.8, "planes that cross are not a tie");
    }

    #[test]
    fn a_cut_wall_gives_way_to_the_sill_beside_it() {
        let parts = [
            part("pier", "house", Role::Wall, [0.0, 0.0, 0.0], [0.4, 3.0, 0.4]),
            part("sill", "house", Role::Trim, [0.4, 0.0, 0.0], [2.0, 0.8, 0.4]),
            part("far", "house", Role::Trim, [9.0, 0.0, 0.0], [9.4, 1.6, 0.4]),
        ];
        let [pier, ..] = parts.each_ref().map(|p| p.id);
        let structure = Structure::new(parts).unwrap();
        let joints = Joints::of(&structure);
        let cut = |level: f32| joints.clear_cut(&structure, &[pier], Vec3::Z * level).z;
        assert!((cut(0.8) - 0.8 + UNDER_FLOOR).abs() < 1e-5);
        assert_eq!(cut(1.6), 1.6, "a top out of reach changes nothing");
    }

    #[test]
    fn only_the_outside_of_a_part_moves() {
        let whole = OrientedBox::from_bounds(Bounds::new(Vec3::ZERO, Vec3::new(10.0, 2.0, 1.0)));
        let half = OrientedBox::from_bounds(Bounds::new(Vec3::ZERO, Vec3::new(5.0, 2.0, 1.0)));
        let mut steps = Steps { faces: [[1, 1], [0, 2], [0, 0]], cuts: 0 };
        let drawn = dress(&whole, &half, steps).bounds();
        assert!((drawn.min.x + STEP).abs() < 1e-5 && (drawn.max.x - 5.0).abs() < 1e-5);
        steps.cuts = 3;
        let cut = dress(&whole, &half, steps).bounds();
        assert!((cut.max.x - 5.0 - 3.0 * STEP).abs() < 1e-5 && cut.max.y == drawn.max.y);
        assert!((drawn.max.y - 2.0 - 2.0 * STEP).abs() < 1e-5 && drawn.min.y.abs() < 1e-5);
    }

    #[test]
    fn no_visible_plane_of_the_district_has_two_owners() {
        let stages = Stage::ALL.map(|stage| {
            let mut district = District::reference();
            district.set_stage(stage);
            district
        });
        for district in stages.into_iter().chain([District::of(Layout::Scale)]) {
            let left = ties(&district.structure);
            let case = (district.layout(), district.stage());
            assert!(left.is_empty(), "{case:?}: {} {left:#?}", left.len());
            let steps = Joints::of(&district.structure).0;
            let reach = STEP * f32::from(steps.values().map(largest).max().unwrap_or(0));
            assert!(reach < NEARBY, "a face moves past what it was compared with: {reach} m");
            let outer = steps.values().flat_map(|s| s.faces.as_flattened()).map(|s| s.abs());
            let widest = STEP * f32::from(outer.max().unwrap_or(0));
            let lens = Scene::of(district.layout()).framings[0].lens();
            let shown = 2.0 * lens.distance * (lens.field_of_view.to_radians() * 0.5).tan();
            let pixels = widest / shown * 1080.0;
            assert!(pixels < 1.6, "{case:?}: a visible joint stays close to a pixel: {pixels}");
        }
    }

    #[test]
    fn owners_never_depend_on_the_order_of_the_parts() {
        let forward = Joints::of(&Structure::new(corner()).unwrap());
        let backward = Joints::of(&Structure::new(corner().into_iter().rev()).unwrap());
        assert_eq!(forward.0, backward.0);
    }
}
