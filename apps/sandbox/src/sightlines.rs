//! Decides which masses open, for which places, and why the others stay.
//!
//! A mass never opens because it is near. It has to stand between the camera and a place that
//! the figure can walk to, and hide a real share of it. What opens is then exactly what stands
//! on the lines of sight, so everything beside, behind, and below keeps its shape. Pure
//! functions of the world, the camera position, and the places.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use bevy::math::Vec3Swizzles;
use bevy::prelude::*;
use strate_core::geometry::{Bounds, OrientedBox};
use strate_core::id::{GroupId, PartId, SurfaceId};
use strate_core::structure::{Part, Structure};

use crate::occlusion::{Bulk, bulk};
use crate::places::{Place, PlaceId};
use crate::verdict::Masses;

/// What opens and closes together.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Unit {
    /// A building or a bridge, with everything fixed to it.
    Owner(GroupId),
    /// Posts and beams of the same owner that stand alone in the view.
    Posts(GroupId),
    /// A floor that the figure is about to use, with its rails.
    Floor(SurfaceId),
}

/// Why a unit that stands in the way opens or stays.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reason {
    HidesPlace,
    HidesBody,
    HidesLittle,
    StandsAlone,
    FloorInUse,
}

impl Reason {
    pub fn describe(self) -> &'static str {
        match self {
            Self::HidesPlace => "opens: hides a place within a few steps",
            Self::HidesBody => "opens: hides the figure",
            Self::HidesLittle => "stays: hides too little",
            Self::StandsAlone => "stays: the place shows on both sides of it",
            Self::FloorInUse => "stays: leads to a place within a few steps",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Finding {
    pub reason: Reason,
    /// Share hidden of each place that the unit stands before.
    pub hides: BTreeMap<PlaceId, f32>,
    pub opens: BTreeSet<PlaceId>,
}

/// The answer for every mass that may stand in the way.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Decision {
    pub findings: BTreeMap<Unit, Finding>,
    /// Unit of each part that may stand before a place. The others hide nothing.
    pub homes: BTreeMap<PartId, Unit>,
}

impl Decision {
    /// Everything a replay has to find again.
    pub fn openings(&self) -> impl Iterator<Item = (&Unit, &BTreeSet<PlaceId>)> + '_ {
        self.findings.iter().filter(|(_, f)| !f.opens.is_empty()).map(|(unit, f)| (unit, &f.opens))
    }
}

/// Share of the body and of the ground around its feet that has to be hidden before anything
/// opens for them alone.
const BODY_SHARE: f32 = 0.3;
/// Share of a place that lone posts have to hide. Around less than that, the place still reads,
/// and an uncut post says how the city stands.
const POST_SHARE: f32 = 0.2;
/// The same for a place farther than one step. A few more steps show what is beyond a post.
const FAR_POST_SHARE: f32 = 0.4;
/// Half width below which a part lets a place show around it.
const SLIM: f32 = 0.6;
/// Way made until the next decision, in meters: the stride, then one slow frame. What comes in
/// front of a place meanwhile already belongs to its unit.
const SLACK: f32 = 0.4;
/// Distance to a place that the figure is about to step into, in meters.
const STEP: f32 = 1.0;
/// Highest edge that a person looks over, above the floor.
const WAIST: f32 = 1.3;
/// Distance to a wall or a floor from which a post stands on its own, in meters.
const BESIDE: f32 = 1.2;

/// Which posts stand alone, found once for each structure.
#[derive(Clone, Debug, Default)]
pub struct Lonely(HashMap<PartId, bool>);

pub struct Sightlines<'a> {
    pub structure: &'a Structure,
    pub masses: &'a Masses,
    /// Places of this moment, the figure first.
    pub places: &'a [Place],
    pub eye: Vec3,
    /// Share of a place that a unit has to hide before it opens.
    pub obstruction: f32,
}

/// Posts and beams. They are narrow in two directions.
fn is_slim(shape: &OrientedBox) -> bool {
    shape.half.to_array().into_iter().filter(|h| *h < SLIM).count() >= 2
}

/// Parapets and rails belong to the floor they run along. They hide a strip of it, as they do
/// for a person who walks there.
fn guards(shape: &OrientedBox, place: &Place) -> bool {
    let above = |p: Vec3| p.y - place.prism.base_at(p.xz()) + place.foot;
    is_slim(shape) && shape.corners().into_iter().all(|p| above(p) < WAIST)
}

struct Candidate<'a> {
    part: &'a Part,
    unit: Unit,
    /// Samples hidden of each place.
    hidden: Vec<u64>,
}

impl Sightlines<'_> {
    /// Judges what stands before the places. `closing` are places left a moment ago, for which
    /// some masses are still open.
    pub fn decide(&self, closing: &[&Place], previous: &Decision, lonely: &mut Lonely) -> Decision {
        let mut candidates = self.candidates(closing);
        for c in &mut candidates {
            let Unit::Owner(owner) = c.unit else { continue };
            // A detail goes with the mass it is fixed to.
            let host = self.structure.part(self.host(c.part.id)).unwrap_or(c.part);
            if *lonely.0.entry(host.id).or_insert_with(|| self.stands_alone(host)) {
                c.unit = Unit::Posts(owner);
            }
        }
        let findings = self.weigh(&candidates, previous);
        let homes = candidates.into_iter().map(|c| (c.part.id, c.unit)).collect();
        Decision { findings, homes }
    }

    fn host(&self, part: PartId) -> PartId {
        let assembly = &self.masses.assembly;
        assembly.index(part).map_or(part, |i| assembly.parts()[assembly.host(i)])
    }

    /// Parts that may stand before a place, and what they hide of it.
    fn candidates(&self, closing: &[&Place]) -> Vec<Candidate<'_>> {
        let all = || self.places.iter().chain(closing.iter().copied());
        let corners = all().flat_map(|p| p.prism.corners());
        let (low, high) = corners.fold((self.eye, self.eye), |(a, b), p| (a.min(p), b.max(p)));
        let cones: Vec<_> = all().map(|p| p.prism.sight_cone(self.eye)).collect();
        let mut out = Vec::new();
        self.structure.solids().for_each_near(&Bounds { min: low, max: high }, SLACK, |solid| {
            if !cones.iter().any(|cone| cone.may_meet(&solid.shape, SLACK)) {
                return;
            }
            let Some(part) = self.structure.part(solid.part) else { return };
            let host = self.structure.part(self.host(part.id));
            let floor = part.surface.or_else(|| host?.surface);
            let used = floor.filter(|f| self.places.iter().any(|p| p.floors.contains(f)));
            let unit = used.map_or(Unit::Owner(part.group), Unit::Floor);
            let solid = bulk(&part.shape) != Bulk::Thin;
            let hidden = self.places.iter().zip(&cones).map(|(place, cone)| {
                if !solid || !cone.may_meet(&part.shape, 0.0) || guards(&part.shape, place) {
                    return 0;
                }
                let samples = place.samples.iter().enumerate();
                let hits = samples.filter(|(_, p)| part.shape.meets_segment(**p, self.eye, 0.0));
                hits.fold(0_u64, |mask, (k, _)| mask | 1 << k)
            });
            out.push(Candidate { part, unit, hidden: hidden.collect() });
        });
        out.sort_by_key(|c| c.part.id);
        out.dedup_by_key(|c| c.part.id);
        out
    }

    /// Adds up what the members of each unit hide together, and decides for the unit.
    fn weigh(&self, candidates: &[Candidate], previous: &Decision) -> BTreeMap<Unit, Finding> {
        let mut findings = BTreeMap::new();
        let mut hidden: BTreeMap<Unit, Vec<u64>> = BTreeMap::new();
        for c in candidates.iter().filter(|c| c.hidden.iter().any(|m| *m != 0)) {
            let sum = hidden.entry(c.unit).or_insert_with(|| vec![0; self.places.len()]);
            sum.iter_mut().zip(&c.hidden).for_each(|(sum, mask)| *sum |= mask);
        }
        // A part that changes unit brings along what it was open for.
        let mut was: BTreeMap<Unit, BTreeSet<PlaceId>> = BTreeMap::new();
        for c in candidates {
            let home = previous.homes.get(&c.part.id).and_then(|u| previous.findings.get(u));
            let opens = home.into_iter().flat_map(|f| &f.opens);
            was.entry(c.unit).or_default().extend(opens);
        }
        for (unit, masks) in hidden {
            let share = |(mask, place): (&u64, &Place)| {
                (place.id, mask.count_ones() as f32 / place.samples.len() as f32)
            };
            let hides: BTreeMap<PlaceId, f32> =
                masks.iter().zip(self.places).map(share).filter(|(_, s)| *s > 0.0).collect();
            let was_open = |id: PlaceId| was.get(&unit).is_some_and(|opens| opens.contains(&id));
            let is_far = |id| self.places.iter().any(|p| p.id == id && p.away >= STEP);
            let enough = |id: PlaceId, share: f32| {
                let least = match (unit, id) {
                    (_, PlaceId::Body) => BODY_SHARE,
                    // The floor in use is part of what has to stay readable.
                    (Unit::Floor(_), _) => return false,
                    (Unit::Posts(_), _) if is_far(id) => self.obstruction.max(FAR_POST_SHARE),
                    (Unit::Posts(_), _) => self.obstruction.max(POST_SHARE),
                    (Unit::Owner(_), _) => self.obstruction,
                };
                // Flights and columns pass by one after another, and floors change unit when they
                // come into use. What has opened for a place stays open while it hides any of it.
                share >= least || was_open(id)
            };
            let real = hides.iter().filter(|(id, share)| enough(**id, **share)).map(|(id, _)| *id);
            let opens: BTreeSet<PlaceId> = real.collect();
            let reason = match unit {
                _ if opens.iter().any(|id| *id != PlaceId::Body) => Reason::HidesPlace,
                _ if !opens.is_empty() => Reason::HidesBody,
                Unit::Owner(_) => Reason::HidesLittle,
                Unit::Posts(_) => Reason::StandsAlone,
                Unit::Floor(_) => Reason::FloorInUse,
            };
            findings.insert(unit, Finding { reason, hides, opens });
        }
        findings
    }

    /// Whether a post or a beam has nothing broad of the same owner beside most of its length.
    /// Between two panels that open, a post would be a bar across the view. In the open, the
    /// place shows on both sides of it. The answer comes from the structure alone, so that it
    /// never changes on the way past.
    fn stands_alone(&self, part: &Part) -> bool {
        if !is_slim(&part.shape) {
            return false;
        }
        let mut broad: Vec<OrientedBox> = Vec::new();
        self.structure.solids().for_each_near(&part.shape.bounds(), BESIDE, |solid| {
            let other = self.structure.part(solid.part);
            if other.is_some_and(|other| other.group == part.group)
                && !is_slim(&solid.shape)
                && bulk(&solid.shape) != Bulk::Thin
            {
                broad.push(solid.shape);
            }
        });
        let half = part.shape.half;
        let longest = (0..3).max_by(|a, b| half[*a].total_cmp(&half[*b])).unwrap_or(0);
        let axis = part.shape.axes()[longest] * half[longest];
        let is_free = |step: &i32| {
            let at = part.shape.center + axis * (*step as f32 / 4.0);
            !broad.iter().any(|b| b.distance(at) < BESIDE)
        };
        (-4..=4).filter(is_free).count() >= 5
    }
}
