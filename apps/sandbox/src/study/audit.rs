//! What the cone really does to every surface, read from the sections as they are drawn.
//!
//! Nothing here asks the policy what it meant to do. A surface is told by what it hides and by
//! its place along the way, then the share that the shader takes from it is measured, easing
//! included. The same reading judges any version of the cone.

use std::collections::{BTreeMap, BTreeSet};

use bevy::prelude::*;
use district_demo::BODY;
use strate_core::geometry::OrientedBox;
use strate_core::id::{PartId, SurfaceId};
use strate_core::structure::Role;
use strate_core::vicinity::Vicinity;

use crate::LogicalWorld;
use crate::headless::{camera_view, footing};
use crate::preview::look_ahead;
use crate::projection::Section;
use crate::reveal::Slot;
use crate::study::Study;
use crate::study::blocks::Blocks;
use crate::study::sightlines::{Mask, Targets};
use crate::veil::Veil;
use crate::verdict::Masses;

/// Distance between two points examined on a face, in meters.
const GRID: f32 = 0.5;
/// Nothing opens further than this from the figure, in meters, seen from its depth.
const AROUND: f32 = 7.5;
/// Walk within which a floor belongs to the route, in meters.
const WALK: f32 = 7.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Place {
    /// The floor in use, its rails and its low parapets.
    Footing,
    /// The next floors, their rails, and what stands between two flights.
    Route,
    /// What carries or edges them.
    Support,
    Elsewhere,
}

/// What happens to one part in one frame.
#[derive(Clone, Debug)]
pub struct Surface {
    pub name: String,
    pub place: Place,
    /// A ledge, a pilaster, a pane: what is fixed to a wall.
    pub is_ornament: bool,
    /// Shares of the figure and of the next steps that it hides.
    pub hides: [f32; 2],
    /// Area that is more than half gone, in square meters.
    pub open: f32,
    /// Largest share gone at any point.
    pub most: f32,
    /// Sections that lose something, by their number in the part.
    pub sections: Vec<usize>,
}

#[derive(Clone, Debug, Default)]
pub struct Audit {
    pub surfaces: BTreeMap<usize, Surface>,
    /// Shares of the figure and of the next steps that stay hidden on screen.
    pub hidden: [f32; 2],
    /// The same if nothing opened.
    pub before: [f32; 2],
    /// Shares that only a rail or a low parapet covers. Those stay whatever they cover.
    pub railed: [f32; 2],
}

impl Audit {
    pub fn of(app: &mut App) -> Self {
        let (eye, footing) = (camera_view(app).translation, footing(app));
        let heading = app
            .world_mut()
            .query::<&crate::explorer::Explorer>()
            .single(app.world())
            .unwrap()
            .heading;
        let mut query = app.world_mut().query::<(&Section, &Slot, &Veil)>();
        let world = app.world();
        let district = &world.resource::<LogicalWorld>().0;
        let (masses, blocks) = (world.resource::<Masses>(), world.resource::<Blocks>());
        let study = world.resource::<Study>();
        let map = &district.map;
        let space = blocks.room(footing.surface);
        let here = |id: SurfaceId| id == footing.surface || blocks.room(id) == space;
        let vicinity = Vicinity::around(map, footing, WALK, |p| here(p.a) && here(p.b));
        let solids = district.structure.solids();
        let path = look_ahead(map, solids, &BODY, footing, heading, WALK).path;
        let on = |at: &Vec3| {
            vicinity.floors().filter_map(|(id, _)| map.surface(id)).any(|s| {
                let plan = Vec2::new(at.x, at.z);
                s.boundary.contains(plan, 0.01) && (s.height_at(plan) - at.y).abs() < 0.1
            })
        };
        let ahead: Vec<Vec3> = path.nodes.into_iter().skip(1).filter(on).collect();
        let targets = Targets::immediate(map, &vicinity, footing.position, eye, &ahead);

        let own: BTreeSet<usize> = blocks.railed(footing.surface).iter().copied().collect();
        let near: BTreeSet<usize> =
            vicinity.floors().flat_map(|(id, _)| blocks.furnished(id)).copied().collect();
        let mut route: BTreeSet<usize> =
            vicinity.floors().flat_map(|(id, _)| blocks.railed(id)).copied().collect();
        let mut supports = blocks.carriers(masses, &near);
        supports.extend(near);
        route.extend(blocks.dividers(vicinity.floors().map(|(id, _)| id)));
        let place = |i: usize| match i {
            i if own.contains(&i) => Place::Footing,
            i if route.contains(&i) => Place::Route,
            i if supports.contains(&i) => Place::Support,
            _ => Place::Elsewhere,
        };

        let mut drawn: BTreeMap<PartId, Vec<(OrientedBox, bool, Veil)>> = BTreeMap::new();
        for (section, slot, veil) in query.iter(world) {
            let whole = *slot == Slot::default();
            drawn.entry(section.mass).or_default().push((section.bounds, whole, *veil));
        }
        let ids = masses.assembly.parts();
        let cone = study.cone();
        let gone = |veil: &Veil, at: Vec3| {
            cone.map_or(0.0, |c| veil.strength() * c.opening(eye, at, veil.tightness()))
        };
        let (mut before, mut left, mut railed): (Mask, Mask, Mask) = (0, 0, 0);
        let mut masks: BTreeMap<usize, Mask> = BTreeMap::new();
        targets.cross(
            masses,
            eye,
            |_| true,
            |i, line, ends| {
                let Some(face) = masses.face(i, eye, ends) else { return };
                // The side of the face that belongs to the piece behind it.
                let face = face + (ends[0] - face).normalize_or_zero() * 0.01;
                let rail = !blocks.shields(i);
                before |= Mask::from(!rail) << line;
                *masks.entry(i).or_default() |= 1 << line;
                let sections = drawn.get(&ids[i]).map_or(&[][..], Vec::as_slice);
                let hit = sections.iter().min_by(|a, b| {
                    let away = |s: &OrientedBox| crate::study::sightlines::gap(s, face);
                    away(&a.0).total_cmp(&away(&b.0))
                });
                if hit.is_some_and(|(_, whole, veil)| *whole && gone(veil, face) < 0.5) {
                    *(if rail { &mut railed } else { &mut left }) |= 1 << line;
                }
            },
        );
        let mut surfaces = BTreeMap::new();
        for (i, part) in masses.structure.parts().enumerate() {
            let mask = masks.get(&i).copied().unwrap_or(0);
            let (mut open, mut most, mut list) = (0.0, 0.0_f32, Vec::new());
            let sections = drawn.get(&part.id).map_or(&[][..], Vec::as_slice);
            for (n, (bounds, whole, veil)) in sections.iter().enumerate() {
                let idle = veil.strength() == 0.0 || !whole;
                let Some(cone) = cone.filter(|_| !idle) else { continue };
                let axis = (cone.torso - eye).normalize();
                let off = bounds.center - cone.torso;
                if (off - axis * off.dot(axis)).length() > AROUND + bounds.half.length() {
                    continue;
                }
                let mut touched = 0.0_f32;
                faces(bounds, eye, |at, outward, area| {
                    // Between two sections of one part there is no face to see.
                    if crate::study::sightlines::gap(&part.shape, at + outward * 0.02) == 0.0 {
                        return;
                    }
                    let share = gone(veil, at);
                    touched = touched.max(share);
                    open += if share > 0.5 { area } else { 0.0 };
                });
                if touched > 0.0 {
                    list.push(n);
                }
                most = most.max(touched);
            }
            if mask != 0 || most > 0.0 {
                let hides = targets.shares(mask);
                let (name, place) = (part.name.clone(), place(i));
                let is_ornament = part.role == Role::Trim;
                surfaces.insert(
                    i,
                    Surface { name, place, is_ornament, hides, open, most, sections: list },
                );
            }
        }
        Self {
            surfaces,
            hidden: targets.shares(left),
            before: targets.shares(before),
            railed: targets.shares(railed & !left),
        }
    }

    /// Area taken from the surfaces that a test selects.
    pub fn area(&self, of: impl Fn(&Surface) -> bool) -> f32 {
        self.surfaces.values().filter(|s| of(s)).map(|s| s.open).sum()
    }

    /// Largest share gone anywhere on a part.
    pub fn most(&self, name: &str) -> f32 {
        let named = self.surfaces.values().filter(|s| s.name == name);
        named.map(|s| s.most).fold(0.0, f32::max)
    }
}

/// Points spread over the faces that look at the camera, with the area of each.
fn faces(shape: &OrientedBox, eye: Vec3, mut visit: impl FnMut(Vec3, Vec3, f32)) {
    let axes = [Vec3::X, Vec3::Y, Vec3::Z].map(|a| shape.rotation * a);
    let half = shape.half.to_array();
    for n in 0..3 {
        let (u, v) = ((n + 1) % 3, (n + 2) % 3);
        let side = (eye - shape.center).dot(axes[n]);
        if side.abs() <= half[n] {
            continue;
        }
        let outward = axes[n] * side.signum();
        let counts = [u, v].map(|a| (half[a] * 2.0 / GRID).ceil().max(1.0) as usize);
        let area = 4.0 * half[u] * half[v] / (counts[0] * counts[1]) as f32;
        for a in 0..counts[0] {
            for b in 0..counts[1] {
                let at = |k: usize, count: usize| (k as f32 + 0.5) / count as f32 * 2.0 - 1.0;
                let offset =
                    axes[u] * half[u] * at(a, counts[0]) + axes[v] * half[v] * at(b, counts[1]);
                visit(shape.center + outward * half[n] + offset, outward, area);
            }
        }
    }
}
