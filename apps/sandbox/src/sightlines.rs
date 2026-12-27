//! Decides which masses open, for which places, and why the others stay.
//!
//! A mass never opens because it is near. It has to stand between the camera and a place that
//! the figure can walk to, and hide a real share of it. What opens is then exactly what stands
//! on the lines of sight, so everything beside, behind, and below keeps its shape. Pure
//! functions of the world, the camera position, and the places.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use bevy::math::Vec3Swizzles;
use bevy::prelude::*;
use strate_core::geometry::{Bounds, OrientedBox, perp};
use strate_core::id::{GroupId, PartId, SurfaceId};
use strate_core::prism::{SightCone, TOUCH};
use strate_core::structure::{Part, Role, Structure};

use crate::occlusion::{Bulk, bulk};
use crate::places::{FIGURE, Place, PlaceId, WAY};
use crate::verdict::Masses;

/// What opens and closes together.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Unit {
    /// A building or a bridge, with everything fixed to it.
    Owner(GroupId),
    /// A column that stands alone in the view.
    Post(PartId),
    /// A floor that the figure is about to use, with its rails.
    Floor(SurfaceId),
    /// The walls along the far sides of the floor in use.
    Back,
}

/// Why a unit that stands in the way opens or stays.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reason {
    HidesPlace,
    HidesWay,
    HidesBody,
    HidesLittle,
    StandsAlone,
    FloorInUse,
    ClosesFloor,
}

impl Reason {
    pub fn describe(self) -> &'static str {
        match self {
            Self::HidesPlace => "opens: hides a place within a few steps",
            Self::HidesWay => "opens: hides a way out of a place within a few steps",
            Self::HidesBody => "opens: hides the figure",
            Self::HidesLittle => "stays: hides too little",
            Self::StandsAlone => "stays: the place shows on both sides of it",
            Self::FloorInUse => "stays: leads to a place within a few steps",
            Self::ClosesFloor => "stays: stands behind the figure and closes its floor",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Finding {
    pub reason: Reason,
    /// Share hidden of the ground of each place that the unit stands before.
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
const BODY_SHARE: f32 = 0.2;
/// Share of the figure that will be hidden a moment later. What only passes by one side of it
/// would open and close for nothing.
const SOON_SHARE: f32 = 0.5;
/// Positions looked at on the way there. They are closer to each other than a column is wide.
const STEPS: usize = 4;
/// Share of a doorway that has to be hidden before what hides it opens. The rest of it still
/// tells where the way leads.
const WAY_SHARE: f32 = 0.5;
/// Share of the ground underfoot that a lone column has to hide.
const POST_SHARE: f32 = 0.2;
/// Distance to a place that the figure is about to step into, in meters.
const STEP: f32 = 1.0;
/// A wall may reach this far over the side of the floor that it runs along, in meters.
const FLUSH: f32 = 0.1;
/// Height from which a wall no longer stands on a floor, in meters.
const KNEE: f32 = 0.5;
/// Shortest wall that closes a side of a floor, in meters. What the figure passes in half a
/// second would close and open again at once.
const BROAD: f32 = 2.4;
/// Half width below which a part lets a place show around it.
const SLIM: f32 = 0.6;
/// Way made until the next decision, in meters: the stride, then one slow frame. What comes in
/// front of a place meanwhile already belongs to its unit.
const SLACK: f32 = 0.4;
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
    /// Way that the figure makes while an opening grows. What will hide it there opens now.
    pub ahead: Vec3,
    /// Share of a place that a unit has to hide before it opens.
    pub obstruction: f32,
}

/// Posts and beams. They are narrow in two directions.
fn is_slim(shape: &OrientedBox) -> bool {
    shape.half.to_array().into_iter().filter(|h| *h < SLIM).count() >= 2
}

/// What a part hides of one place, one bit for each sample.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Shade {
    ground: u64,
    ways: u64,
}

impl Shade {
    fn is_empty(self) -> bool {
        self == Self::default()
    }

    fn add(&mut self, other: Self) {
        self.ground |= other.ground;
        self.ways |= other.ways;
    }

    /// Share hidden of the doorway that is hidden the most.
    fn worst_way(self) -> f32 {
        let of_one = |way: usize| (self.ways >> (way * WAY) & ((1 << WAY) - 1)).count_ones();
        (0..64 / WAY).map(of_one).max().unwrap_or(0) as f32 / WAY as f32
    }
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
    /// What it hides of each place.
    hidden: Vec<Shade>,
    /// Samples of the figure that it will hide, at each step of the way.
    soon: [u32; STEPS],
}

impl Sightlines<'_> {
    /// Judges what stands before the places. `closing` are places left a moment ago, for which
    /// some masses are still open.
    pub fn decide(&self, closing: &[&Place], previous: &Decision, lonely: &mut Lonely) -> Decision {
        let mut candidates = self.candidates(closing);
        let underfoot = self.underfoot();
        for c in &mut candidates {
            if !matches!(c.unit, Unit::Owner(_)) {
                continue;
            }
            // A detail goes with the mass it is fixed to.
            let host = self.structure.part(self.host(c.part.id)).unwrap_or(c.part);
            if underfoot.iter().any(|floor| self.closes(floor, &host.shape)) {
                c.unit = Unit::Back;
                continue;
            }
            if *lonely.0.entry(host.id).or_insert_with(|| self.stands_alone(host)) {
                c.unit = Unit::Post(host.id);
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
        // The figure comes first, and the camera moves along with it.
        let coming = |shape: &OrientedBox, step: usize| {
            let way = self.ahead * (step + 1) as f32 / STEPS as f32;
            OrientedBox { center: shape.center - way, ..*shape }
        };
        let mut out = Vec::new();
        let around = Bounds { min: low, max: high };
        let slack = SLACK + self.ahead.length();
        // One solid lies in many cells. Each part is judged once, in the order of its identity.
        for id in self.structure.solids().parts_near(&around, slack) {
            let Some(part) = self.structure.part(id) else { continue };
            let meets = |cone: &SightCone| cone.may_meet(&part.shape, SLACK);
            let later = cones.first().is_some_and(|c| c.may_meet(&part.shape, slack));
            if !later && !cones.iter().any(meets) {
                continue;
            }
            let host = self.structure.part(self.host(part.id));
            let floor = part.surface.or_else(|| host?.surface);
            let used = floor.filter(|f| self.places.iter().any(|p| p.floors.contains(f)));
            let unit = used.map_or(Unit::Owner(part.group), Unit::Floor);
            let solid = bulk(&part.shape) != Bulk::Thin;
            let hidden = self.places.iter().zip(&cones).map(|(place, cone)| {
                // A doorway stands on the edge of its room.
                if !solid || !cone.may_meet(&part.shape, FLUSH) || guards(&part.shape, place) {
                    return Shade::default();
                }
                let hides = |mask: u64, (k, p): (usize, &Vec3)| {
                    mask | u64::from(part.shape.meets_segment(*p, self.eye, 0.0)) << k
                };
                // Seen from its back, a doorway tells nothing.
                let faces = |k: usize| {
                    let way = &place.ways[k / WAY];
                    way.inward.dot(self.eye.xz() - way.samples[0].xz()) > 0.0
                };
                let ways = place.ways.iter().flat_map(|way| &way.samples).enumerate();
                Shade {
                    ground: place.samples.iter().enumerate().fold(0, hides),
                    ways: ways.filter(|(k, _)| faces(*k)).fold(0, hides),
                }
            });
            let hidden = hidden.collect();
            let mut soon = [0; STEPS];
            let figure = self.places.first().filter(|_| solid && self.ahead != Vec3::ZERO);
            if let Some(figure) = figure {
                for (step, soon) in soon.iter_mut().enumerate() {
                    let shape = coming(&part.shape, step);
                    let samples = figure.samples.iter().take(FIGURE).enumerate();
                    let hits = samples.filter(|(_, p)| shape.meets_segment(**p, self.eye, 0.0));
                    *soon = hits.fold(0, |mask, (k, _)| mask | 1 << k);
                }
            }
            out.push(Candidate { part, unit, hidden, soon });
        }
        out
    }

    /// Adds up what the members of each unit hide together, and decides for the unit.
    fn weigh(&self, candidates: &[Candidate], previous: &Decision) -> BTreeMap<Unit, Finding> {
        let mut findings = BTreeMap::new();
        let mut hidden: BTreeMap<Unit, Vec<Shade>> = BTreeMap::new();
        let mut soon: BTreeMap<Unit, [u32; STEPS]> = BTreeMap::new();
        for c in candidates
            .iter()
            .filter(|c| c.soon != [0; STEPS] || c.hidden.iter().any(|m| !m.is_empty()))
        {
            let sum =
                hidden.entry(c.unit).or_insert_with(|| vec![Shade::default(); self.places.len()]);
            sum.iter_mut().zip(&c.hidden).for_each(|(sum, shade)| sum.add(*shade));
            let sum = soon.entry(c.unit).or_default();
            sum.iter_mut().zip(c.soon).for_each(|(sum, mask)| *sum |= mask);
        }
        // A part that changes unit brings along what it was open for.
        let mut was: BTreeMap<Unit, BTreeSet<PlaceId>> = BTreeMap::new();
        for c in candidates {
            let home = previous.homes.get(&c.part.id).and_then(|u| previous.findings.get(u));
            let opens = home.into_iter().flat_map(|f| &f.opens);
            was.entry(c.unit).or_default().extend(opens);
        }
        for (unit, masks) in hidden {
            let was_open = |id: &PlaceId| was.get(&unit).is_some_and(|opens| opens.contains(id));
            let mut hides = BTreeMap::new();
            let mut opens = BTreeSet::new();
            let mut is_for_way = true;
            for (place, shade) in self.places.iter().zip(masks) {
                let most = soon[&unit].map(u32::count_ones).into_iter().max().unwrap_or(0);
                let soon = Some(most as f32 / FIGURE as f32)
                    .filter(|share| place.id == PlaceId::Body && *share >= SOON_SHARE);
                if shade.is_empty() && soon.is_none() {
                    continue;
                }
                let share = (shade.ground.count_ones() as f32 / place.samples.len() as f32)
                    .max(soon.unwrap_or(0.0));
                hides.insert(place.id, share);
                let least = match (unit, place.id) {
                    (_, PlaceId::Body) => BODY_SHARE,
                    // The floor in use is part of what has to stay readable.
                    (Unit::Floor(_), _) => continue,
                    // So is the wall behind it. What it hides lies on the other side, where no
                    // way leads from here.
                    (Unit::Back, _) => continue,
                    (Unit::Owner(_), _) => self.obstruction,
                    // Cut at the edge of a place, a column falls into pieces that stand on
                    // nothing. Left whole, it says how the city stands, and the place shows on
                    // both sides of it. Only the ground underfoot matters more.
                    (Unit::Post(_), _) if place.away < STEP => self.obstruction.max(POST_SHARE),
                    (Unit::Post(_), _) => continue,
                };
                // Flights and columns pass by one after another, and floors change unit when they
                // come into use. What has opened for a place stays open while it hides any of it.
                // A lone column stands beside a doorway, not over it.
                let hides_way = matches!(unit, Unit::Owner(_)) && shade.worst_way() >= WAY_SHARE;
                if share >= least || hides_way || was_open(&place.id) {
                    opens.insert(place.id);
                    is_for_way &= share < least && hides_way;
                }
            }
            let reason = match unit {
                _ if !opens.is_empty() && is_for_way => Reason::HidesWay,
                _ if opens.iter().any(|id| *id != PlaceId::Body) => Reason::HidesPlace,
                _ if !opens.is_empty() => Reason::HidesBody,
                Unit::Owner(_) => Reason::HidesLittle,
                Unit::Post(_) => Reason::StandsAlone,
                Unit::Floor(_) => Reason::FloorInUse,
                Unit::Back => Reason::ClosesFloor,
            };
            findings.insert(unit, Finding { reason, hides, opens });
        }
        findings
    }

    /// The floor in use, then the one that the figure is about to step on. It crosses a flight
    /// in less than a second, so what closes the next one has to be back in time.
    fn underfoot(&self) -> Vec<&Place> {
        let (figure, places) = self.places.split_first().expect("the figure is always a place");
        let feet = figure.prism.outline().center();
        let steps = (1..=STEPS).map(|k| feet + self.ahead.xz() * k as f32 / STEPS as f32);
        let reach = self.ahead.length();
        let is_next = |p: &Place| {
            p.away <= reach && steps.clone().any(|at| p.prism.outline().contains(at, 0.0))
        };
        places.iter().filter(|p| p.away == 0.0 || is_next(p)).collect()
    }

    /// Whether a part runs along one side of a floor, away from the camera, and no way leads
    /// through that side. Between two flights of a stair, the same wall stands before the first
    /// one and closes the second.
    fn closes(&self, place: &Place, shape: &OrientedBox) -> bool {
        let corners = shape.corners();
        let heights = corners.iter().map(|p| p.y);
        let (low, high) =
            heights.fold((f32::MAX, f32::MIN), |(low, high), y| (low.min(y), high.max(y)));
        let runs_along = |[a, b]: &[Vec2; 2]| {
            let along = (*b - *a).normalize_or_zero();
            let inward = perp(along);
            if inward.dot(self.eye.xz() - *a) <= 0.0 {
                return false;
            }
            let span = |axis: Vec2| {
                let reach = corners.iter().map(|p| axis.dot(p.xz() - *a));
                reach.fold((f32::MAX, f32::MIN), |(low, high), at| (low.min(at), high.max(at)))
            };
            let ((back, front), (start, end)) = (span(inward), span(along));
            let shared = end.min(a.distance(*b)) - start.max(0.0);
            // A flight may run along the walls of two storeys, one above the other.
            let floor = [*a, *b].map(|p| place.prism.base_at(p) - place.foot);
            let is_level =
                high > floor[0].min(floor[1]) + WAIST && low < floor[0].max(floor[1]) + KNEE;
            // The end of a wall that meets the side at an angle does not close it.
            is_level && (-TOUCH..FLUSH).contains(&front) && shared >= (front - back).max(BROAD)
        };
        place.closed.iter().any(runs_along)
    }

    /// Whether a column has nothing broad of the same owner beside most of its length. Between
    /// two panels that open, it would be a bar across the view. In the open, the place shows on
    /// both sides of it. The answer comes from the structure alone, so that it never changes on
    /// the way past. Beams always go with their owner: what they hang from may open.
    fn stands_alone(&self, part: &Part) -> bool {
        if part.role != Role::Column || !is_slim(&part.shape) {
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
