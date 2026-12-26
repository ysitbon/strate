//! S2: entrances join real floors through a free opening, windows light the room they belong to.

use glam::{Vec2, Vec3, Vec3Swizzles};

use crate::contract::clearance::{Above, above};
use crate::contract::envelope::Reserve;
use crate::geometry::{Bounds, OrientedBox};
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
/// behind a door is found.
#[must_use]
pub fn clear_opening(structure: &Structure, portal: &Portal, height: f32, step: f32) -> Doorway {
    const SPACING: f32 = 0.05;
    const DEPTH: f32 = 0.35;
    let [a, b] = portal.ends.map(|e| e.xz());
    let along = (b - a).normalize();
    let across = Vec2::new(-along.y, along.x) * DEPTH / 4.0;
    let floor = portal.middle().y;
    let count = (portal.width() / SPACING).round().max(1.0);
    let free = |i: u32| {
        let p = a.lerp(b, (i as f32 + 0.5) / count);
        (-4..=4).map(|k| p + across * k as f32).try_fold(f32::INFINITY, |lowest, p| {
            match above(structure.solids(), p, floor, step) {
                Above::Free(found) if found >= height => Some(lowest.min(found)),
                _ => None,
            }
        })
    };
    let (mut best, mut run, mut lowest) = (Doorway { width: 0.0, height: 0.0 }, 0_u32, f32::MAX);
    for i in 0..count as u32 {
        let Some(found) = free(i) else {
            (run, lowest) = (0, f32::MAX);
            continue;
        };
        (run, lowest) = (run + 1, lowest.min(found));
        let width = run as f32 * portal.width() / count;
        if width > best.width {
            best = Doorway { width, height: lowest };
        }
    }
    best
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
