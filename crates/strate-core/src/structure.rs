//! Solid parts, the contacts that hold them up, and clearance around walkable space.
//!
//! These checks establish geometric plausibility. They do not model loads or strength.

use std::collections::{BTreeMap, BTreeSet};

use glam::{Vec2, Vec3, Vec3Swizzles};

use crate::geometry::{Bounds, ConvexPolygon, OrientedBox};
use crate::id::{GroupId, PartId, SurfaceId};
use crate::solids::SolidIndex;
use crate::surface::{Surface, WalkMap};
use crate::tolerance::JOINT_TOLERANCE;

/// Construction period, in chronological order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Era(pub u8);

/// What a part does in the structure. Roles decide which contacts can carry it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Role {
    /// Rests on the ground and anchors everything else.
    Foundation,
    /// Inhabited or solid mass.
    Volume,
    Wall,
    Column,
    /// Floor or roof plate.
    Slab,
    /// Plate under a walkable surface.
    Deck,
    /// Truss member, stringer, or transfer beam.
    Beam,
    Bracket,
    /// Rail, belt, duct, or pilaster. Never carries anything but other trim.
    Trim,
}

impl Role {
    /// Whether the held halves are enough for this role.
    fn is_held_by(self, hold: Hold) -> bool {
        match self {
            Self::Foundation => true,
            Self::Volume | Self::Slab | Self::Deck | Self::Beam => hold.low && hold.high,
            Self::Wall | Self::Column | Self::Bracket | Self::Trim => hold.low || hold.high,
        }
    }

    /// Whether a side contact with a sound `support` helps to hold this part.
    /// A plate resting on a beam does not hold the beam up in return.
    fn hangs_from(self, support: Self) -> bool {
        match self {
            Self::Slab | Self::Deck | Self::Trim => true,
            Self::Beam | Self::Bracket => !matches!(support, Self::Slab | Self::Deck),
            _ => false,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Part {
    pub id: PartId,
    pub name: String,
    /// Original owner. Kept through mergers and cuts.
    pub group: GroupId,
    pub era: Era,
    pub role: Role,
    pub shape: OrientedBox,
    /// Parts this one is meant to rest on or hang from.
    pub supports: Vec<PartId>,
    /// Set when the part is the plate under a walkable surface.
    pub surface: Option<SurfaceId>,
}

impl Part {
    #[must_use]
    pub fn new(
        name: impl Into<String>,
        group: &str,
        era: Era,
        role: Role,
        shape: OrientedBox,
    ) -> Self {
        let name = name.into();
        Self {
            id: PartId::from_name(&name),
            name,
            group: GroupId::from_name(group),
            era,
            role,
            shape,
            supports: Vec::new(),
            surface: None,
        }
    }
}

/// Which halves of a part, along its longest horizontal axis, are held by its contacts.
///
/// Counting contacts is not enough: two of them at the same end leave the other end hanging.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Hold {
    pub low: bool,
    pub high: bool,
}

/// The hold that `support` gives to `part`. Empty when the contact is not plausible.
///
/// Bearing on at least a fifth of the footprint holds both halves. A smaller bearing or a
/// side contact only holds the halves it reaches.
#[must_use]
pub fn contact_hold(part: &Part, support: &Part) -> Hold {
    if part.id == support.id
        || (support.role == Role::Trim && part.role != Role::Trim)
        || part.shape.separation(&support.shape) > JOINT_TOLERANCE
    {
        return Hold::default();
    }
    let (own, other) = (part.shape.bounds(), support.shape.bounds());
    let mut bears = false;
    if other.min.y < own.min.y - 0.01 {
        let overlap = part
            .shape
            .footprint()
            .zip(support.shape.footprint())
            .and_then(|(a, b)| Some((a.intersection(&b)?.area(), a.area())));
        if let Some((shared, whole)) = overlap {
            if shared >= 0.2 * whole {
                return Hold {
                    low: true,
                    high: true,
                };
            }
            bears = shared > 0.02;
        }
    }
    if bears || part.role.hangs_from(support.role) {
        reached_halves(&part.shape, &other)
    } else {
        Hold::default()
    }
}

/// Halves of a box that come into contact with `other`.
fn reached_halves(shape: &OrientedBox, other: &Bounds) -> Hold {
    let slack = Vec3::splat(CONTACT_MARGIN);
    let touched = shape
        .footprint_between(other.min.y - slack.y, other.max.y + slack.y)
        .and_then(|slice| {
            let (min, max) = (other.min - slack, other.max + slack);
            slice.intersection(&ConvexPolygon::rect(min.xz(), max.xz()))
        });
    let Some(touched) = touched else {
        return Hold::default();
    };
    let (axis, half) = shape
        .axes()
        .into_iter()
        .zip(shape.half.to_array())
        .filter(|(axis, _)| axis.y.abs() < 0.9)
        .max_by(|a, b| a.1.total_cmp(&b.1))
        .expect("a box has at least two axes away from the vertical");
    let along = axis.xz().normalize();
    let center = shape.center.xz();
    let offsets = touched.points().iter().map(|p| along.dot(*p - center));
    let (min, max) = offsets.fold((f32::MAX, f32::MIN), |(a, b), v| (a.min(v), b.max(v)));
    Hold {
        low: min < -0.05 * half,
        high: max > 0.05 * half,
    }
}

/// Broad-phase margin that always includes parts within the joint tolerance.
const CONTACT_MARGIN: f32 = JOINT_TOLERANCE + 1e-3;

/// A set of parts with a local spatial index.
#[derive(Clone, Debug, Default)]
pub struct Structure {
    parts: BTreeMap<PartId, Part>,
    solids: SolidIndex,
}

impl Structure {
    /// Builds a structure and records the plausible supports of each part.
    /// Returns the name of a duplicated part, if any.
    pub fn new(parts: impl IntoIterator<Item = Part>) -> Result<Self, String> {
        let mut out = Self::default();
        for part in parts {
            if let Some(previous) = out.insert(part) {
                return Err(previous.name);
            }
        }
        let ids: Vec<_> = out.parts.keys().copied().collect();
        out.resolve_supports(&ids);
        Ok(out)
    }

    pub(crate) fn insert(&mut self, part: Part) -> Option<Part> {
        let previous = self.remove(part.id);
        self.solids.insert(part.id, part.shape);
        self.parts.insert(part.id, part);
        previous
    }

    pub(crate) fn remove(&mut self, id: PartId) -> Option<Part> {
        let part = self.parts.remove(&id)?;
        self.solids.remove(id, &part.shape);
        Some(part)
    }

    #[must_use]
    pub fn part(&self, id: PartId) -> Option<&Part> {
        self.parts.get(&id)
    }

    #[must_use]
    pub fn part_named(&self, name: &str) -> Option<&Part> {
        self.part(PartId::from_name(name))
    }

    /// Parts in stable identity order.
    pub fn parts(&self) -> impl ExactSizeIterator<Item = &Part> + '_ {
        self.parts.values()
    }

    #[must_use]
    pub fn solids(&self) -> &SolidIndex {
        &self.solids
    }

    /// Records plausible supports for the given parts from their current contacts.
    pub fn resolve_supports(&mut self, ids: &[PartId]) {
        for &id in ids {
            let Some(part) = self.parts.get(&id) else {
                continue;
            };
            let near = self.solids.parts_near(&part.shape.bounds(), CONTACT_MARGIN);
            let supports = near
                .into_iter()
                .filter(|s| contact_hold(part, &self.parts[s]) != Hold::default())
                .collect();
            if let Some(part) = self.parts.get_mut(&id) {
                part.supports = supports;
            }
        }
    }

    /// Parts close enough to `bounds` for their contacts to depend on it.
    #[must_use]
    pub fn touching(&self, bounds: &Bounds) -> Vec<PartId> {
        self.solids.parts_near(bounds, CONTACT_MARGIN)
    }

    /// Parts with no chain of recorded, geometrically valid contacts to a foundation.
    /// Sound parts are found by walking up from the foundations, so a ring of parts
    /// that only hold each other is reported in full.
    #[must_use]
    pub fn unsupported(&self) -> Vec<PartId> {
        let mut carries: BTreeMap<PartId, Vec<(PartId, Hold)>> = BTreeMap::new();
        for part in self.parts.values() {
            for support in part.supports.iter().filter_map(|s| self.parts.get(s)) {
                let hold = contact_hold(part, support);
                if hold != Hold::default() {
                    carries.entry(support.id).or_default().push((part.id, hold));
                }
            }
        }
        let mut waiting: BTreeMap<PartId, (Role, Hold)> = self
            .parts
            .values()
            .map(|p| (p.id, (p.role, Hold::default())))
            .collect();
        let mut sound: Vec<PartId> = waiting
            .extract_if(.., |_, (role, hold)| role.is_held_by(*hold))
            .map(|(id, _)| id)
            .collect();
        while let Some(id) = sound.pop() {
            for (carried, hold) in carries.remove(&id).into_iter().flatten() {
                let Some((role, held)) = waiting.get_mut(&carried) else {
                    continue;
                };
                held.low |= hold.low;
                held.high |= hold.high;
                if role.is_held_by(*held) {
                    waiting.remove(&carried);
                    sound.push(carried);
                }
            }
        }
        waiting.into_keys().collect()
    }
}

/// Free space required above a walkable surface.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Clearance {
    /// Solids below this height above the floor do not obstruct it.
    pub step: f32,
    pub headroom: f32,
}

/// Slices the free volume above a surface into upright boxes following its slope.
/// Each slice is a plan polygon with its lowest and highest obstructed elevations.
#[must_use]
pub fn walking_envelope(surface: &Surface, clearance: Clearance) -> Vec<(ConvexPolygon, f32, f32)> {
    let gradient = surface.gradient();
    if surface.is_flat() {
        let y = surface.center().y;
        return vec![(
            surface.boundary.clone(),
            y + clearance.step,
            y + clearance.headroom,
        )];
    }
    let uphill = gradient.normalize();
    let along = |p: &Vec2| uphill.dot(*p);
    let points = surface.boundary.points();
    let start = points.iter().map(along).fold(f32::MAX, f32::min);
    let end = points.iter().map(along).fold(f32::MIN, f32::max);
    let count = ((end - start) / 0.5).ceil().max(1.0);
    let length = (end - start) / count;
    let base = surface.elevation_range().0;
    (0..count as u32)
        .filter_map(|i| {
            let (from, to) = (length * i as f32, length * (i + 1) as f32);
            let strip = surface
                .boundary
                .clip(uphill, start + from)?
                .clip(-uphill, -(start + to))?;
            let rise = gradient.length();
            Some((
                strip,
                base + rise * to + clearance.step,
                base + rise * from + clearance.headroom,
            ))
        })
        .collect()
}

/// Parts that intrude into the free space above a walkable surface.
#[must_use]
pub fn obstructions(
    structure: &Structure,
    surface: &Surface,
    clearance: Clearance,
) -> BTreeSet<PartId> {
    let mut out = BTreeSet::new();
    for (strip, low, high) in walking_envelope(surface, clearance) {
        let (min, max) = strip.bounds();
        let request = Bounds {
            min: Vec3::new(min.x, low, min.y),
            max: Vec3::new(max.x, high, max.y),
        };
        structure.solids.for_each_near(&request, 0.0, |solid| {
            let intrudes = solid
                .shape
                .footprint_between(low, high)
                .and_then(|f| f.intersection(&strip))
                .is_some_and(|shared| shared.area() > 0.01);
            if intrudes {
                out.insert(solid.part);
            }
        });
    }
    out
}

/// Every obstruction in a map, as pairs of surface and part.
#[must_use]
pub fn all_obstructions(
    structure: &Structure,
    map: &WalkMap,
    clearance: Clearance,
) -> Vec<(SurfaceId, PartId)> {
    map.surfaces()
        .iter()
        .flat_map(|s| {
            obstructions(structure, s, clearance)
                .into_iter()
                .map(|p| (s.id, p))
        })
        .collect()
}
