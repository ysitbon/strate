//! S2: entrances join real floors through a free opening, windows light the room they belong to.

use glam::{Vec2, Vec3, Vec3Swizzles};

use crate::contract::clearance::SKY;
use crate::contract::cover::{lowest_over, parts_over};
use crate::contract::envelope::Reserve;
use crate::convex::Plane;
use crate::geometry::{Bounds, ConvexPolygon, OrientedBox, perp};
use crate::id::{PartId, SurfaceId};
use crate::routes::reachable;
use crate::space::Spaces;
use crate::structure::{Part, Role, Structure};
use crate::surface::{Portal, WalkMap};
use crate::tolerance::JOINT_TOLERANCE;

/// Clear size that a door or a passage has to offer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Doorway {
    pub width: f32,
    pub height: f32,
}

/// A way into a building, between two floors given by name.
#[derive(Clone, Debug, PartialEq)]
pub struct Entrance {
    pub name: String,
    pub owner: String,
    pub between: [String; 2],
    pub required: Doorway,
}

#[derive(Clone, Debug, PartialEq)]
pub enum EntranceFault {
    UnknownFloor(String),
    /// Both floors exist but nothing joins them.
    NotConnected,
    /// No open route from the start leads to it.
    Unreachable,
    /// Too tight once columns, jambs, and lintels are counted.
    Obstructed(Doorway),
}

/// How far from the line of a portal solids are looked for, on each side. A column that stands
/// just behind a door is found, one in the middle of the room is not.
const DEPTH: f32 = 0.34;

/// Widest stretch of a portal that stays free up to `height`, and the free height above it.
///
/// A solid counts when it rises above `step`, starts below `height`, and comes within 0.34 m of
/// the line. It then takes its whole extent along the portal, however thin it is. The width is
/// what remains between the solids, without any tolerance.
///
/// This measures one doorway. It does not tell whether a body can get there, nor whether one can
/// wind its way between solids that stand one behind the other.
#[must_use]
pub fn clear_opening(structure: &Structure, portal: &Portal, height: f32, step: f32) -> Doorway {
    let nothing = Doorway { width: 0.0, height: 0.0 };
    let (start, width, level) = (portal.ends[0].xz(), portal.width(), portal.middle().y);
    let along = (portal.ends[1].xz() - start) / width;
    let across = perp(along);
    let band = |from: f32, to: f32| {
        let (p, q, side) = (start + along * from, start + along * to, across * DEPTH);
        ConvexPolygon::new(vec![p - side, q - side, q + side, p + side])
    };
    let Some(whole) = band(0.0, width) else { return nothing };
    let near: Vec<_> = parts_over(structure, &whole, (level + step, SKY)).collect();
    let takes = |part: &&Part| {
        let outline = part.shape.outline_between(level + step, level + height)?;
        let (before, after) = (start - across * DEPTH, start + across * DEPTH);
        let inside = outline.clip(across, before)?.clip(-across, after)?;
        let (from, to) = inside.span(along, start);
        (to > 0.0 && from < width).then_some((from, to))
    };
    let mut blocked: Vec<(f32, f32)> = near.iter().filter_map(takes).collect();
    blocked.sort_by(|x, y| x.0.total_cmp(&y.0));
    blocked.push((width, width));
    let (mut cursor, mut best) = (0.0_f32, (0.0, 0.0));
    for (from, to) in blocked {
        if from - cursor > best.1 - best.0 {
            best = (cursor, from);
        }
        cursor = cursor.max(to);
    }
    let free = best.1 - best.0;
    // What bounds the stretch rises beside it, and is not over it.
    let beside = (JOINT_TOLERANCE * 0.5).min(free * 0.25);
    let Some(over) = band(best.0 + beside, best.1 - beside) else { return nothing };
    let floor = Plane { normal: Vec3::Y, offset: level };
    let above = near.iter().filter_map(|part| lowest_over(&part.shape, &over, floor, step));
    Doorway { width: free, height: above.fold(f32::INFINITY, f32::min) }
}

/// The first reason why an entrance cannot be used, if any.
#[must_use]
pub fn entrance_fault(
    structure: &Structure,
    map: &WalkMap,
    entrance: &Entrance,
    start: SurfaceId,
    step: f32,
) -> Option<EntranceFault> {
    let [a, b] = [&entrance.between[0], &entrance.between[1]].map(|name| map.surface_named(name));
    let (Some(a), Some(b)) = (a, b) else {
        let missing = usize::from(a.is_some());
        return Some(EntranceFault::UnknownFloor(entrance.between[missing].clone()));
    };
    let Some(portal) = map.exits(a.id).find(|p| p.other(a.id) == b.id) else {
        return Some(EntranceFault::NotConnected);
    };
    if !reachable(map, start, |_| true).contains(&a.id) {
        return Some(EntranceFault::Unreachable);
    }
    let Doorway { width, height } = entrance.required;
    let found = clear_opening(structure, portal, height, step);
    // Less than a millimeter is rounding. A joint may be wider, and a way through may not.
    (found.width < width - 1e-3).then_some(EntranceFault::Obstructed(found))
}

/// An opening in a facade and the room meant to stand behind it.
#[derive(Clone, Debug, PartialEq)]
pub struct Window {
    pub name: String,
    /// Middle of the opening, halfway through the wall.
    pub center: Vec3,
    pub width: f32,
    pub height: f32,
    /// Horizontal direction away from the room.
    pub outward: Vec2,
    /// Thickness of the wall.
    pub depth: f32,
    /// Name of a space or of a reserved interior.
    pub room: String,
}

#[derive(Clone, Debug, PartialEq)]
pub enum WindowFault {
    UnknownRoom,
    /// Opens onto something else than the intended room.
    BesideRoom,
    /// Runs across the floor or the ceiling of the room.
    AcrossStorey,
    /// A column, a slab, or a wall fills the opening.
    Blocked(PartId),
}

#[must_use]
pub fn window_fault(
    structure: &Structure,
    map: &WalkMap,
    spaces: &Spaces,
    reserves: &[Reserve],
    window: &Window,
) -> Option<WindowFault> {
    let inside = window.center.xz() - window.outward * (window.depth * 0.5 + 0.5);
    let space = spaces.iter().find(|s| s.name == window.room).map(|s| {
        let floor = s.floor_at(map, inside).map_or(0.0, |(_, y)| y);
        (&s.outline, floor, floor + s.height)
    });
    let reserve = || {
        let found = reserves.iter().find(|r| r.name == window.room)?;
        Some((&found.outline, found.base, found.top()))
    };
    let Some((outline, floor, ceiling)) = space.or_else(reserve) else {
        return Some(WindowFault::UnknownRoom);
    };
    if !outline.contains(inside, 0.02) {
        return Some(WindowFault::BesideRoom);
    }
    let half = window.height * 0.5;
    if window.center.y - half < floor - 0.02 || window.center.y + half > ceiling + 0.02 {
        return Some(WindowFault::AcrossStorey);
    }
    // Glazing is trim. Anything heavier in the opening is a mistake.
    let across = Vec2::new(-window.outward.y, window.outward.x).abs() * window.width;
    let size = across + window.outward.abs() * window.depth - Vec2::splat(0.06);
    let (low, high) = (window.center.y - half + 0.03, window.center.y + half - 0.03);
    let hole = OrientedBox::upright(window.center.xz(), size, low, high, 0.0);
    let Bounds { min, max } = hole.bounds();
    let near = structure.solids().parts_near(&Bounds { min, max }, 0.0);
    let solid = near.into_iter().filter_map(|id| structure.part(id));
    solid
        .filter(|p| p.role != Role::Trim && p.shape.separation(&hole) < -1e-3)
        .map(|p| WindowFault::Blocked(p.id))
        .next()
}
