//! Moves a vertical body across surfaces.
//!
//! The body always knows which surface it stands on. It changes surface only by crossing an
//! open portal, so a floor above or below the same plan position is never a candidate.

use glam::{Vec2, Vec3, Vec3Swizzles};

use crate::geometry::{Bounds, closest_on_segment, perp};
use crate::solids::SolidIndex;
use crate::surface::{Footing, WalkMap};
use crate::tolerance::JOINT_TOLERANCE;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Body {
    pub radius: f32,
    pub height: f32,
    /// Solids whose top stays below this height above the feet are walked over, not hit.
    pub step: f32,
}

/// Longest distance resolved at once. Must stay well under the body radius.
const INCREMENT: f32 = 0.10;
/// Barriers further than this above or below the feet belong to another floor.
const FLOOR_BAND: f32 = 1.2;
const RELAXATION_PASSES: usize = 8;
const RESIDUAL: f32 = 2e-3;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Walked {
    pub footing: Footing,
    /// Barriers and solids examined, for diagnostics.
    pub candidates: u32,
}

/// Moves a body by a plan displacement, sliding along whatever blocks it.
///
/// Cost depends on the surroundings of the body, not on the size of the world.
#[must_use]
pub fn walk(
    map: &WalkMap,
    solids: &SolidIndex,
    body: &Body,
    from: Footing,
    displacement: Vec2,
) -> Walked {
    let mut walked = Walked {
        footing: from,
        candidates: 0,
    };
    let Some(mut surface) = map.index_of(from.surface) else {
        return walked;
    };
    let mut p = from.position.xz();
    let steps = (displacement.length() / INCREMENT).ceil();
    if !steps.is_finite() {
        return walked;
    }
    for _ in 0..steps as u32 {
        let feet = map.surfaces()[surface].height_at(p);
        let target = settle(
            map,
            solids,
            body,
            surface,
            feet,
            p + displacement / steps,
            &mut walked.candidates,
        );
        let Some((next, landed)) = target.and_then(|t| Some((t, follow(map, surface, p, t)?)))
        else {
            break;
        };
        if next.distance_squared(p) < 1e-10 {
            break;
        }
        (p, surface) = (next, landed);
    }
    let floor = &map.surfaces()[surface];
    walked.footing = Footing {
        surface: floor.id,
        position: floor.at(p),
    };
    walked
}

/// Pushes the body out of nearby barriers and solids. Returns `None` if no free spot is found.
fn settle(
    map: &WalkMap,
    solids: &SolidIndex,
    body: &Body,
    surface: usize,
    feet: f32,
    mut p: Vec2,
    candidates: &mut u32,
) -> Option<Vec2> {
    for _ in 0..RELAXATION_PASSES {
        let mut worst = 0.0_f32;
        let mut push_from = |index: usize, p: &mut Vec2| {
            for barrier in map.barriers_at(index) {
                *candidates += 1;
                let [a, b] = barrier.ends;
                let (q, t) = closest_on_segment(*p, a.xz(), b.xz());
                let away = *p - q;
                let distance = away.length();
                if distance >= body.radius || (a.y + (b.y - a.y) * t - feet).abs() > FLOOR_BAND {
                    continue;
                }
                worst = worst.max(body.radius - distance);
                if distance > 1e-6 {
                    *p += away / distance * (body.radius - distance);
                }
            }
        };
        // Two links away covers any corner a body can touch while straddling a small landing.
        push_from(surface, &mut p);
        for (_, near) in map.exits_at(surface) {
            push_from(near, &mut p);
            for (_, far) in map.exits_at(near) {
                if far != surface {
                    push_from(far, &mut p);
                }
            }
        }
        let (low, high) = (feet + body.step, feet + body.height);
        let reach = Vec3::new(body.radius, 0.0, body.radius);
        let request = Bounds {
            min: Vec3::new(p.x, low, p.y) - reach,
            max: Vec3::new(p.x, high, p.y) + reach,
        };
        solids.for_each_near(&request, 0.0, |solid| {
            *candidates += 1;
            let push = solid
                .shape
                .footprint_between(low, high)
                .and_then(|f| f.push_out(p, body.radius));
            if let Some(push) = push {
                worst = worst.max(push.length());
                p += push;
            }
        });
        if worst < RESIDUAL {
            return Some(p);
        }
    }
    None
}

/// Follows open portals crossed between two plan positions. Returns the surface reached,
/// or `None` when the motion would leave the walkable area.
fn follow(map: &WalkMap, start: usize, from: Vec2, to: Vec2) -> Option<usize> {
    let mut current = start;
    let mut previous = None;
    // A body can clip the corner of a small landing within one increment.
    for _ in 0..4 {
        if map.surfaces()[current].boundary.contains(to, 0.0) {
            return Some(current);
        }
        let crossed = map
            .exits_at(current)
            .filter(|(_, far)| Some(*far) != previous)
            .filter_map(|(portal, far)| {
                let [a, b] = portal.ends.map(|e| e.xz());
                let along = (b - a).normalize();
                // Orient the normal away from the current surface.
                let inside = map.surfaces()[current].boundary.center();
                let mut normal = perp(along);
                if normal.dot(inside - a) > 0.0 {
                    normal = -normal;
                }
                let (before, after) = (normal.dot(from - a), normal.dot(to - a));
                if after <= 0.0 {
                    return None;
                }
                let t = if after - before > 1e-6 {
                    (-before / (after - before)).clamp(0.0, 1.0)
                } else {
                    1.0
                };
                let lateral = along.dot(from + (to - from) * t - a);
                let slack = JOINT_TOLERANCE;
                (lateral >= -slack && lateral <= a.distance(b) + slack)
                    .then_some((t, portal.id, far))
            })
            .min_by(|x, y| x.0.total_cmp(&y.0).then(x.1.cmp(&y.1)));
        match crossed {
            Some((_, _, far)) => {
                previous = Some(current);
                current = far;
            }
            None => {
                let near = map.surfaces()[current]
                    .boundary
                    .contains(to, JOINT_TOLERANCE);
                return near.then_some(current);
            }
        }
    }
    map.surfaces()[current]
        .boundary
        .contains(to, JOINT_TOLERANCE)
        .then_some(current)
}
