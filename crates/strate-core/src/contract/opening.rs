//! S2: entrances join real floors through a free opening, windows light the room they belong to.

use glam::{Vec2, Vec3, Vec3Swizzles};

use crate::contract::clearance::SKY;
use crate::contract::cover::{core, lowest_over, parts_over};
use crate::contract::envelope::Reserve;
use crate::convex::Plane;
use crate::geometry::{Bounds, ConvexPolygon, OrientedBox, perp};
use crate::id::{PartId, SurfaceId};
use crate::routes::reachable;
use crate::space::Spaces;
use crate::structure::{Role, Structure};
use crate::surface::{Portal, WalkMap};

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

/// Widest stretch of a portal that stays free up to `height`, and the free height above it.
///
/// Solids are looked for a little on each side of the line, so a column that stands just
/// behind a door is found. Exact for any solid: the width is what remains between them.
#[must_use]
pub fn clear_opening(structure: &Structure, portal: &Portal, height: f32, step: f32) -> Doorway {
    const DEPTH: f32 = 0.35;
    let [a, b] = portal.ends.map(|e| e.xz());
    let along = (b - a).normalize();
    let band = |from: f32, to: f32| {
        let (p, q) = (a + along * from, a + along * to);
        let across = perp(along) * DEPTH;
        ConvexPolygon::new(vec![p - across, q - across, q + across, p + across])
    };
    let floor = Plane { normal: Vec3::Y, offset: portal.middle().y };
    let nothing = Doorway { width: 0.0, height: 0.0 };
    // What only touches the band stands beside the way.
    let Some(whole) = band(0.0, portal.width()).and_then(|b| core(&b)) else { return nothing };
    let level = floor.offset;
    let near: Vec<_> = parts_over(structure, &whole, (level + step, SKY)).collect();
    let mut blocked: Vec<(f32, f32)> = near
        .iter()
        .filter_map(|part| part.shape.footprint_between(level + step, level + height))
        .filter_map(|foot| foot.intersection(&whole))
        .map(|foot| {
            let offsets = foot.points().iter().map(|p| along.dot(*p - a));
            offsets.fold((f32::MAX, f32::MIN), |(l, h), v| (l.min(v), h.max(v)))
        })
        .collect();
    blocked.sort_by(|x, y| x.0.total_cmp(&y.0));
    blocked.push((portal.width(), portal.width()));
    let (mut cursor, mut best) = (0.0_f32, (0.0, 0.0));
    for (from, to) in blocked {
        if from - cursor > best.1 - best.0 {
            best = (cursor, from);
        }
        cursor = cursor.max(to);
    }
    let Some(free) = band(best.0, best.1).and_then(|b| core(&b)) else { return nothing };
    let above = near.iter().filter_map(|part| lowest_over(&part.shape, &free, floor, step));
    Doorway { width: best.1 - best.0, height: above.fold(f32::INFINITY, f32::min) }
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
    (found.width < width - 0.02).then_some(EntranceFault::Obstructed(found))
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
