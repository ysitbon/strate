//! Decides which masses give way to the camera, and how.
//!
//! Pure functions of the logical world, the camera position, and the ground to show. Every
//! mass gets at most one verdict. When several rules apply, the first in [`Reason`] wins.
//! Protected floors and the local opening are composed later, for each section.

use std::collections::{BTreeMap, BTreeSet};

use bevy::math::Vec3Swizzles;
use bevy::prelude::*;
use strate_core::assembly::Assembly;
use strate_core::contract::Envelope;
use strate_core::geometry::{Bounds, ConvexPolygon, OrientedBox};
use strate_core::id::{GroupId, PartId, SurfaceId};
use strate_core::space::Spaces;
use strate_core::structure::{Part, Role, Structure};
use strate_core::surface::{Footing, Surface, WalkMap};
use strate_core::vicinity::Spot;

use crate::focus::{Claim, Focus, Patch, Sample, WAIST, climbs};
use crate::interior::{Divider, Interior, Partition, Stretch, level_axes};
use crate::partitions::InteriorWalls;
use crate::projection::facing;

mod closeup;

pub use closeup::Closeup;

/// Why a mass gives way, by decreasing priority.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Reason {
    /// Roof or upper floor of a space being shown.
    Overhead,
    /// Stands along the ground being shown, on the side of the camera.
    Boundary,
    /// Stands further in front and hides that ground.
    Foreground,
    /// Would float without the masses above.
    Unsupported,
    /// Reaches above the cut of the storey in use, and stays below it.
    Storey,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Treatment {
    /// Leaves the view entirely.
    Hidden,
    /// Keeps what lies below this height, measured from the nearest floor being shown.
    CutAlongFloors(f32),
    /// Keeps what lies below one elevation.
    CutAt(f32),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Verdict {
    pub treatment: Treatment,
    pub reason: Reason,
}

impl Verdict {
    pub fn is_gone(&self) -> bool {
        self.treatment == Treatment::Hidden
    }

    /// Whether it applies rather than another one for the same mass: by reason, then the lower
    /// cut.
    fn outranks(&self, other: &Self) -> bool {
        let lower = match (self.treatment, other.treatment) {
            (Treatment::Hidden, kept) => kept != Treatment::Hidden,
            (Treatment::CutAt(own), Treatment::CutAt(kept)) => own < kept,
            (Treatment::CutAlongFloors(own), Treatment::CutAlongFloors(kept)) => own < kept,
            _ => false,
        };
        self.reason < other.reason || (self.reason == other.reason && lower)
    }
}

/// Verdicts by part. Details follow the masses they are fixed to.
pub type Verdicts = BTreeMap<PartId, Verdict>;

#[derive(Resource, Clone, Copy, Debug, PartialEq)]
pub struct VerdictSettings {
    /// Height left of whatever is cut, without a common height, in meters.
    pub cut_height: f32,
    /// Share of an area that one building must hide before it gives way.
    pub obstruction: f32,
    pub walls: InteriorWalls,
    /// Whether a camera closer than the framing changes what stands, see `closeup.rs`.
    pub up_close: bool,
}

impl Default for VerdictSettings {
    fn default() -> Self {
        Self { cut_height: 0.8, obstruction: 0.06, walls: InteriorWalls::default(), up_close: true }
    }
}

impl VerdictSettings {
    /// Height above its own ground at which whatever is cut ends.
    pub fn common_height(&self) -> f32 {
        self.walls.common_height().unwrap_or(self.cut_height)
    }
}

const OVERHEAD: Verdict = Verdict { treatment: Treatment::Hidden, reason: Reason::Overhead };
/// A single part next to a room gives way from this share on: a pillar hides little.
const BOUNDARY_SHARE: f32 = 0.015;
/// A mass that already gave way comes back below this fraction of the threshold.
const RELEASE: f32 = 0.5;
/// Margin that keeps such a mass counted while it barely obstructs, in meters.
const RELEASE_MARGIN: f32 = 0.2;
/// The same from a stair, where every flight turns the view around.
const RELEASE_CLIMBING: f32 = 0.5;
/// Start of a line of sight above the ground it comes from, in meters.
const AT_FOOT: f32 = 0.1;
/// Masses closer than this to the ground being shown form its boundary.
const BESIDE: f32 = 1.0;
/// Two parts closer than this in elevation rest on one another.
const BEARING: f32 = 0.3;
/// Smallest half width of a part that gives way in the open, and beside a room. Anything
/// thinner is left to the local opening.
const BROAD: f32 = 0.3;
const BROAD_INDOORS: f32 = 0.15;

/// Height of wall needed behind a person for it to read as a wall, in meters.
const STATURE: f32 = 1.8;
/// Height left out below the ceiling of the storey in use, in meters.
const HEADS: f32 = 0.55;
/// Distance from an outer wall to a place that is surely outside, in meters.
const OUTSIDE: f32 = 1.2;
/// Sides of a building, along the direction of the camera.
const NEAR_EYE: f32 = 1.0;
const FAR: f32 = -1.0;
/// Heights at which a floor must not cover the figure without a common height, in meters.
const BODY: [f32; 2] = [0.9, 1.6];
/// Half width up to which a post or a beam of an open frame stays: it never hides a route, and the
/// local opening shows the figure behind it.
const SLENDER: f32 = 0.35;
/// Two parts whose axes are closer than this belong to the same facade, in meters.
const ALIGNED: f32 = 0.4;
/// Distance from the middle of a wall to the floor behind it, in meters.
const BEHIND: f32 = 0.6;
/// Distance between the points at which a wall beside a stair is judged, in meters.
const FINE: f32 = 0.35;
/// Walk within which the ground has to stay in view, before and after a wall gave way.
const NEAR: [f32; 2] = [1.0, 1.5];
/// Share of a flight that a wall may hide, before and after it gave way.
const SHARE: [f32; 2] = [0.17, 0.14];
/// The same for a wall of the room in use.
const CORNER: [f32; 2] = [0.17, 0.16];
/// Height above its floor from which a wall hides too much to count as a partition, in meters.
const OVERLOOKED: f32 = 3.2;
/// Walk within which a wall that gave way for a landing stays low, in meters. One goes around the
/// end of a stair in less time than a wall needs to leave and come back unnoticed.
const TURN: f32 = 5.0;
/// Depth below the feet from which ground no longer counts, before and after.
const BELOW: [f32; 2] = [0.1, 0.15];
/// Climb from which a floor is left behind, on the way down and on the way up. Until then, walls
/// in front of it are cut low enough to show it.
const LEFT: [f32; 2] = [0.9, 1.4];
/// Shortest wall that closes a side of a floor, in meters.
const CLOSING: f32 = 1.2;
/// Share of the widest plate of a building from which another one makes a storey.
const PLATE: f32 = 0.2;
/// Height of a storey from which it is a hall, in meters.
const TALL: f32 = 3.9;
/// How far the frame above an area may stand out from it, in meters.
const PROUD: f32 = 0.4;
/// How far a detail may stand above what is left to hold it, in meters.
const LOOSE: f32 = 0.25;
/// Share of the smaller of two outlines from which one stands on the other.
const OVERLAP: f32 = 0.1;
/// Height left to climb when the storey above opens, in meters.
const ARRIVAL: f32 = 0.5;
/// Sine of the angle under which a wall is seen along its length.
const EDGE_ON: f32 = 0.01;
/// Cosine of the turn, about ten degrees, after which what hid some ground before says nothing
/// about what hides it now.
const TURNED: f32 = 0.985;
/// The same for a view that looks lower or higher, in degrees.
const TILTED: f32 = 10.0;
/// Distance between the places where a line of sight is looked at inside a building, in meters.
const STRIDE: f32 = 0.25;
/// Reach of a guardrail above its floor, and beside it, in meters.
const RAIL: f32 = 1.2;
const EDGE: f32 = 0.2;
/// Overlap of a wall with what it stands on, in meters.
const TOUCH: f32 = 0.05;
/// Distance between the axis of a post and the end of a rail that it holds, in meters.
const JOINT: f32 = 0.09;
/// Vertical part of the direction of a guardrail from which it is a post. A flight is less steep.
const UPRIGHT: f32 = 0.9;
/// Added on the way down, so that hesitating on the last steps changes nothing.
const DEPARTURE: f32 = 0.3;

struct Mass {
    solid: OrientedBox,
    bounds: Bounds,
    owner: GroupId,
    role: Role,
    surface: Option<SurfaceId>,
    /// Declared building that it is a part of, or a floor of.
    building: Option<usize>,
    /// Second smallest half extent. A wall is as thin as a beam in one direction only.
    girth: f32,
    /// Members of the same truss share this number.
    truss: Option<usize>,
    /// Wing of the building that it is a part of.
    wing: Option<usize>,
    /// Floors whose edge it follows, for a guardrail. Two of them may share the post at a corner.
    edges: Vec<usize>,
    /// What it tells apart inside its building, for a wall.
    partition: Option<Partition>,
    /// Whether it is a wall with a flight of stairs on both sides.
    parts_flights: bool,
    /// Wall that it is a part of, see `closeup.rs`. Anything else has a number of its own.
    panel: usize,
}

/// A stretch of a declared building with everything on top of it. A long or an angled building
/// has several, and only those in the way leave.
struct Wing {
    outlines: Vec<ConvexPolygon>,
    members: Vec<usize>,
}

/// A plate that most of a building stands on or lies under. A storey starts at its top and ends
/// below the next one.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Plate {
    top: f32,
    underside: f32,
    /// One of its slabs, which tells whether the storey was in view.
    slab: usize,
}

/// What is drawn of a building around the figure, between two of its plates.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Storey {
    pub floor: f32,
    /// Nothing that starts above is drawn. Infinite below an open sky.
    pub ceiling: f32,
}

impl Storey {
    /// Every wall of the storey ends here. Lintels and the heads of windows are left out: they
    /// would hang across the rooms like bars.
    pub fn cut(&self) -> f32 {
        self.ceiling - HEADS
    }
}

/// Storeys in use, by building.
pub type Storeys = BTreeMap<usize, Storey>;

/// What the decision needs to know about each part, in the order of the assembly.
/// Derived from the structure and rebuilt with it.
#[derive(Resource)]
pub struct Masses {
    /// What the decision takes one by one: the parts of the world, with some long walls in
    /// several pieces. Nothing but the view knows of these pieces.
    pub structure: Structure,
    /// The parts of the world it was made from.
    source: Vec<(PartId, OrientedBox)>,
    /// The part of the world that a piece comes from.
    pieces: BTreeMap<PartId, PartId>,
    pub assembly: Assembly,
    masses: Vec<Mass>,
    trusses: Vec<Vec<usize>>,
    buildings: Vec<Envelope>,
    /// Plates of each building, from the ground up.
    plates: Vec<Vec<Plate>>,
    wings: Vec<Wing>,
    /// Guardrails by the floor they edge.
    rails: BTreeMap<usize, Vec<usize>>,
}

impl Masses {
    /// See [`facing`]. Takes the position of a part and where a line goes through it.
    pub fn face(&self, part: usize, eye: Vec3, ends: [Vec3; 2]) -> Option<Vec3> {
        facing(self.structure.part(self.assembly.parts()[part])?, eye, ends)
    }

    pub fn of(structure: &Structure, buildings: &[Envelope]) -> Self {
        // A walkway has no owner. It belongs to the building it runs through or tops.
        let building = |part: &Part| {
            let center = part.shape.center;
            let holds = |b: &Envelope| match part.surface {
                Some(_) => b.holds(center.xz(), center.y, 0.0),
                None => b.owner() == part.group,
            };
            buildings.iter().position(holds)
        };
        let mass = |part: &Part| {
            let mut half = part.shape.half.to_array();
            half.sort_by(f32::total_cmp);
            Mass {
                solid: part.shape,
                bounds: part.shape.bounds(),
                owner: part.group,
                role: part.role,
                surface: part.surface,
                building: building(part),
                girth: half[1],
                truss: None,
                wing: None,
                edges: Vec::new(),
                partition: None,
                parts_flights: false,
                panel: 0,
            }
        };
        let assembly = Assembly::of(structure);
        let mut masses: Vec<Mass> = structure.parts().map(mass).collect();
        let trusses = trusses(&assembly, &masses);
        for (number, members) in trusses.iter().enumerate() {
            for &i in members {
                masses[i].truss = Some(number);
            }
        }
        let edges = edged_floors(&assembly, &masses);
        let mut rails: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
        for (i, floors) in edges {
            for &floor in &floors {
                rails.entry(floor).or_default().push(i);
            }
            masses[i].edges = floors;
        }
        let plates = (0..buildings.len()).map(|b| plates(&assembly, &masses, b)).collect();
        let wings = wings(buildings, &mut masses);
        closeup::panels(&assembly, &mut masses);
        Self {
            structure: structure.clone(),
            source: structure.parts().map(|p| (p.id, p.shape)).collect(),
            pieces: BTreeMap::new(),
            assembly,
            masses,
            trusses,
            buildings: buildings.to_vec(),
            plates,
            wings,
            rails,
        }
    }

    /// Adds what every wall stands between. The rooms are those of the walkable world. A wall that
    /// borders a stair for a part of its length is judged in several pieces.
    pub fn with_partitions(self, map: &WalkMap, spaces: &Spaces) -> Self {
        self.in_pieces(map, spaces).told_apart(map, spaces)
    }

    fn in_pieces(self, map: &WalkMap, spaces: &Spaces) -> Self {
        let mut pieces = BTreeMap::new();
        let mut parts: Vec<Part> = Vec::new();
        for (mass, part) in self.masses.iter().zip(self.structure.parts()) {
            let stretches = mass.building.map_or(Vec::new(), |building| {
                let storeys = levels(&self.plates[building]);
                let envelope = &self.buildings[building];
                Interior { map, spaces, envelope, storeys }.stretches(part)
            });
            // The longest piece along a stair keeps the identity of the wall.
            let length = |s: &Stretch| s.shape.half.max_element();
            let stairs = stretches.iter().enumerate().filter(|(_, s)| s.stair);
            let main = stairs.max_by(|a, b| length(a.1).total_cmp(&length(b.1))).map(|(n, _)| n);
            for (n, stretch) in stretches.iter().enumerate() {
                let name = format!("{}/stretch/{n}", part.name);
                let own = if main == Some(n) { part.id } else { PartId::from_name(&name) };
                let name = if main == Some(n) { part.name.clone() } else { name };
                pieces.insert(own, part.id);
                parts.push(Part { id: own, name, shape: stretch.shape, ..part.clone() });
            }
            if stretches.is_empty() {
                parts.push(part.clone());
            }
        }
        if pieces.is_empty() {
            return self;
        }
        let structure = Structure::new(parts).expect("the name of a piece is its own");
        Self { source: self.source, pieces, ..Self::of(&structure, &self.buildings) }
    }

    fn told_apart(mut self, map: &WalkMap, spaces: &Spaces) -> Self {
        let structure = &self.structure;
        for (building, envelope) in self.buildings.iter().enumerate() {
            let storeys = levels(&self.plates[building]);
            let interior = Interior { map, spaces, envelope, storeys };
            for (mass, part) in self.masses.iter_mut().zip(structure.parts()) {
                if mass.building == Some(building) {
                    mass.partition = interior.partition(part);
                    mass.parts_flights =
                        part.role == Role::Wall && interior.parts_flights(&part.shape);
                }
            }
            let heads: Vec<(usize, Partition)> = (0..self.masses.len())
                .zip(structure.parts())
                .filter(|(i, part)| {
                    let mass = &self.masses[*i];
                    let beam = mass.building == Some(building) && mass.role == Role::Beam;
                    beam && !interior.faces_outside(&part.shape)
                })
                .filter_map(|(i, _)| Some((i, self.wall_below(i)?)))
                .collect();
            for (i, partition) in heads {
                self.masses[i].partition = Some(partition);
            }
        }
        self
    }

    /// The wall that a beam completes above a doorway. A beam on posts is part of the frame.
    fn wall_below(&self, beam: usize) -> Option<Partition> {
        let foot = self.masses[beam].bounds.min.y;
        let holders = || self.assembly.supports(beam).map(|i| &self.masses[i]);
        let highest = |walls: &mut dyn Iterator<Item = &Mass>| {
            walls.filter_map(|m| m.partition).max_by_key(|wall| wall.divider)
        };
        let under = highest(&mut holders().filter(|m| m.bounds.max.y < foot + TOUCH));
        let framed = holders().any(|m| m.role == Role::Column);
        under.or_else(|| highest(&mut holders().filter(|_| !framed)))
    }

    /// What a part tells apart inside its building.
    #[cfg(test)]
    pub fn partition(&self, part: PartId) -> Option<Partition> {
        self.masses[self.assembly.index(part)?].partition
    }

    /// Whether a part is a wall with a flight of stairs on both sides.
    #[cfg(test)]
    pub fn parts_flights(&self, part: PartId) -> bool {
        self.assembly.index(part).is_some_and(|i| self.masses[i].parts_flights)
    }

    /// The storey in use of each building around the feet. The next one opens when the feet are
    /// about to reach its floor, and not before: from further down, that floor would hide the
    /// figure.
    pub fn storeys(&self, feet: Vec3, previous: &Verdicts) -> Storeys {
        let around = |b: &Envelope| b.holds(feet.xz(), feet.y + 0.5, 0.0);
        let inside = self.buildings.iter().enumerate().filter(|(_, b)| around(b));
        let storey = |building: usize| {
            let plates = &self.plates[building];
            let next = plates.iter().position(|plate| {
                let slab = &self.assembly.parts()[plate.slab];
                let hidden = previous.is_empty() || previous.contains_key(slab);
                let early = if hidden { ARRIVAL } else { ARRIVAL + DEPARTURE };
                feet.y < plate.top - early
            });
            let below = next.unwrap_or(plates.len()).checked_sub(1);
            Storey {
                floor: below.map_or(f32::NEG_INFINITY, |k| plates[k].top),
                ceiling: next.map_or(f32::INFINITY, |k| plates[k].underside - 0.1),
            }
        };
        inside.map(|(building, _)| (building, storey(building))).collect()
    }

    /// Whether a room belongs to a building that the figure is not in. It opens on the way in.
    pub fn is_closed(&self, map: &WalkMap, floor: SurfaceId, storeys: &Storeys) -> bool {
        let Some(surface) = map.surface(floor) else { return false };
        let at = surface.at(surface.boundary.center());
        let inside = |(b, _): &(usize, &Envelope)| !storeys.contains_key(b);
        let mut others = self.buildings.iter().enumerate().filter(inside);
        others.any(|(_, b)| b.holds(at.xz(), at.y + 0.5, 0.0))
    }

    /// Whether a floor belongs to another storey of a building around the feet.
    pub fn is_away(&self, map: &WalkMap, floor: SurfaceId, storeys: &Storeys) -> bool {
        let Some(surface) = map.surface(floor) else { return false };
        let (low, high) = surface.elevation_range();
        let center = surface.boundary.center();
        storeys.iter().any(|(&building, storey)| {
            (low >= storey.ceiling || high < storey.floor - BEARING)
                && self.buildings[building].holds(center, low, BEARING)
        })
    }

    /// Whether a floor belongs to the storey in use. A hall may be several floors high.
    pub fn is_level(&self, map: &WalkMap, floor: SurfaceId, storeys: &Storeys) -> bool {
        let Some(surface) = map.surface(floor) else { return false };
        let (at, low) = (surface.boundary.center(), surface.elevation_range().0);
        let mut inside = storeys.keys().map(|&b| &self.buildings[b]);
        inside.any(|b| b.holds(at, low, BEARING)) && !self.is_away(map, floor, storeys)
    }

    /// Whether the local opening may open a part. A declared building leaves on its own when it is
    /// in the way, and half a post says nothing. What remains is bridges, docks and the like,
    /// which stay in view.
    pub fn may_open(&self, part: PartId) -> bool {
        let Some(i) = self.assembly.index(part) else { return true };
        let mass = &self.masses[self.assembly.host(i)];
        mass.role != Role::Column && mass.building.is_none()
    }

    /// Declared building that a part belongs to.
    pub fn name_of(&self, building: usize) -> &str {
        &self.buildings[building].name
    }

    pub fn building(&self, part: PartId) -> Option<usize> {
        self.masses[self.assembly.index(part)?].building
    }

    /// Wing of its building that a part belongs to, by number.
    pub fn wing_at(&self, index: usize) -> Option<usize> {
        self.masses[index].wing
    }

    /// Declared building of a part, by number.
    pub fn building_at(&self, index: usize) -> Option<usize> {
        self.masses[index].building
    }

    /// Floors that a guardrail runs along, by number.
    pub fn floors_edged(&self, index: usize) -> &[usize] {
        &self.masses[index].edges
    }

    /// Whether this still matches the structure. Closing a gate changes the world, not what
    /// stands in it.
    pub fn describes(&self, structure: &Structure) -> bool {
        structure.parts().map(|p| (p.id, p.shape)).eq(self.source.iter().copied())
    }

    /// Number of the wall that a part belongs to.
    #[cfg(test)]
    pub fn panel(&self, part: PartId) -> Option<usize> {
        Some(self.masses[self.assembly.index(part)?].panel)
    }

    /// Whether a part edges a floor: a guardrail, or anything else fixed to one.
    #[cfg(test)]
    pub fn is_edging(&self, part: PartId) -> bool {
        let Some(i) = self.assembly.index(part) else { return false };
        let host = self.assembly.host(i);
        !self.masses[i].edges.is_empty() || (host != i && self.masses[host].surface.is_some())
    }

    /// Whether this is one of the pieces of a wall judged in several.
    #[cfg(test)]
    pub fn is_piece(&self, part: PartId) -> bool {
        self.pieces.contains_key(&part)
    }

    /// The part of the world that something judged on its own comes from.
    pub fn whole(&self, piece: PartId) -> PartId {
        self.pieces.get(&piece).copied().unwrap_or(piece)
    }
}

/// Slabs of a building that lie at one elevation and cover a good part of it. Balconies and
/// landings do not make a storey.
fn plates(assembly: &Assembly, masses: &[Mass], building: usize) -> Vec<Plate> {
    let slabs = masses.iter().enumerate().filter(|(i, m)| {
        m.building == Some(building) && m.role == Role::Slab && assembly.host(*i) == *i
    });
    let mut slabs: Vec<(usize, &Mass, f32)> =
        slabs.filter_map(|(i, m)| Some((i, m, m.solid.footprint()?.area()))).collect();
    slabs.sort_by(|a, b| a.1.bounds.max.y.total_cmp(&b.1.bounds.max.y).then(a.0.cmp(&b.0)));
    let level = |a: &(usize, &Mass, f32), b: &(usize, &Mass, f32)| {
        b.1.bounds.max.y - a.1.bounds.max.y < BEARING
    };
    let groups: Vec<_> = slabs.chunk_by(level).collect();
    let area = |group: &[(usize, &Mass, f32)]| group.iter().map(|s| s.2).sum::<f32>();
    let widest = groups.iter().map(|g| area(g)).fold(0.0, f32::max);
    let wide = groups.into_iter().filter(|g| area(g) > widest * PLATE);
    wide.map(|group| Plate {
        top: group.iter().map(|s| s.1.bounds.max.y).fold(f32::MIN, f32::max),
        underside: group.iter().map(|s| s.1.bounds.min.y).fold(f32::MAX, f32::min),
        slab: group[0].0,
    })
    .collect()
}

/// Floor and ceiling of every storey. The last one has no ceiling of its own.
fn levels(plates: &[Plate]) -> Vec<[f32; 2]> {
    let ceiling = |k: usize| plates.get(k + 1).map_or(f32::INFINITY, |next| next.underside);
    plates.iter().enumerate().map(|(k, plate)| [plate.top, ceiling(k)]).collect()
}

/// The floors that every piece of a guardrail belongs to. Where a flight meets a landing, the rail
/// of one touches the posts of the other, so contacts alone do not tell.
fn edged_floors(assembly: &Assembly, masses: &[Mass]) -> BTreeMap<usize, Vec<usize>> {
    let trims = || (0..masses.len()).filter(|&i| masses[i].role == Role::Trim);
    let lengthwise = |i: usize| lengthwise(&masses[i].solid);
    let runs = trims().filter(|&i| lengthwise(i).1);
    let mut out: BTreeMap<usize, Vec<usize>> =
        runs.filter_map(|i| Some((i, vec![edged_floor(assembly, masses, i)?]))).collect();
    // A post holds the runs that end on it.
    let posts = trims().filter(|&i| !lengthwise(i).1).filter_map(|i| {
        let at = masses[i].solid.center.xz();
        let touched: BTreeSet<usize> = assembly.supports(i).chain(assembly.carried(i)).collect();
        let ends_here = |run: &usize| {
            let (reach, center) = (lengthwise(*run).0, masses[*run].solid.center);
            [center - reach, center + reach].iter().any(|end| end.xz().distance(at) < JOINT)
        };
        let alike = |run: &usize| masses[*run].owner == masses[i].owner && out.contains_key(run);
        let held = touched.into_iter().filter(alike).filter(ends_here);
        let mut floors: BTreeSet<usize> = held.flat_map(|run| out[&run].iter().copied()).collect();
        // A short piece of a parapet is higher than long.
        if floors.is_empty() {
            floors.extend(edged_floor(assembly, masses, i));
        }
        (!floors.is_empty()).then(|| (i, floors.into_iter().collect()))
    });
    let posts: Vec<(usize, Vec<usize>)> = posts.collect();
    out.extend(posts);
    out
}

/// The floor that a rail or a parapet runs along.
fn edged_floor(assembly: &Assembly, masses: &[Mass], i: usize) -> Option<usize> {
    let mass = &masses[i];
    let touched = assembly.supports(i).chain(assembly.carried(i));
    let fixed = touched.flat_map(|s| std::iter::once(s).chain(assembly.supports(s)));
    let floors: BTreeSet<usize> =
        fixed.filter(|&s| masses[s].surface.is_some() && masses[s].owner == mass.owner).collect();
    let at = mass.solid.center;
    let below = at - Vec3::Y * RAIL;
    let along = floors.into_iter().filter(|&f| masses[f].solid.meets_segment(at, below, EDGE));
    // It stands just outside of its own floor. Another one may pass right under it.
    let away = |f: usize| masses[f].solid.footprint().map_or(f32::MAX, |o| o.distance(at.xz()));
    let rank = |f: usize| if away(f) < 0.03 { EDGE } else { away(f) };
    along.min_by(|&a, &b| rank(a).total_cmp(&rank(b)).then(a.cmp(&b)))
}

/// Splits buildings where their outlines only touch. A setback stands on the wing below it.
fn wings(buildings: &[Envelope], masses: &mut [Mass]) -> Vec<Wing> {
    let mut wings: Vec<Wing> = Vec::new();
    for (building, envelope) in buildings.iter().enumerate() {
        let first = wings.len();
        for tier in &envelope.tiers {
            let shares = |other: &ConvexPolygon| {
                let least = other.area().min(tier.outline.area());
                other.intersection(&tier.outline).is_some_and(|both| both.area() > OVERLAP * least)
            };
            let mut outlines = vec![tier.outline.clone()];
            // A tier may join two wings that were apart so far.
            for k in (first..wings.len()).rev() {
                if wings[k].outlines.iter().any(shares) {
                    outlines.extend(wings.swap_remove(k).outlines);
                }
            }
            wings.push(Wing { outlines, members: Vec::new() });
        }
        for (i, mass) in masses.iter_mut().enumerate() {
            if mass.building != Some(building) || mass.role == Role::Foundation {
                continue;
            }
            let at = mass.solid.center.xz();
            let away =
                |wing: &Wing| wing.outlines.iter().map(|o| o.distance(at)).fold(f32::MAX, f32::min);
            let nearest = (first..wings.len())
                .min_by(|&a, &b| away(&wings[a]).total_cmp(&away(&wings[b])).then(a.cmp(&b)));
            mass.wing = nearest;
            if let Some(k) = nearest {
                wings[k].members.push(i);
            }
        }
    }
    wings
}

/// Beams of one owner held together by leaning ones. Losing a member would leave the others
/// hanging in the air.
fn trusses(assembly: &Assembly, masses: &[Mass]) -> Vec<Vec<usize>> {
    let leans = |i: usize| {
        let rise = masses[i].solid.axes().map(|axis| axis.y.abs());
        masses[i].role == Role::Beam && rise.into_iter().all(|y| y < 0.999)
    };
    let mut seen = vec![false; masses.len()];
    let mut out = Vec::new();
    for start in 0..masses.len() {
        if seen[start] || !leans(start) {
            continue;
        }
        seen[start] = true;
        let mut members = vec![start];
        let mut next = 0;
        while let Some(&i) = members.get(next) {
            next += 1;
            for j in assembly.supports(i).chain(assembly.carried(i)) {
                let same = masses[j].owner == masses[i].owner && masses[j].role == Role::Beam;
                if same && !seen[j] && (leans(i) || leans(j)) {
                    seen[j] = true;
                    members.push(j);
                }
            }
        }
        out.push(members);
    }
    out
}

/// Everything a decision reads.
pub struct Scene<'a> {
    pub map: &'a WalkMap,
    pub spaces: &'a Spaces,
    pub masses: &'a Masses,
    pub focus: &'a Focus,
    pub footing: Footing,
    pub eye: Vec3,
    /// The same from the chosen framing, however close the camera is. Tells the near side of a wall
    /// from its far side: a camera that comes closer than the wall does not change that.
    pub neutral: Vec3,
    /// Way from the feet to the chosen framing once it is at rest. While walking, the eye trails a little
    /// behind it, and what never follows the figure may not follow that either.
    pub offset: Vec3,
    /// The same for the decision that this one may go on from. The view may have turned since.
    pub former: Vec3,
    /// How much further down the camera looks than for that decision, in degrees.
    pub tilt: f32,
    /// How close the camera is, for the walls that then stand again or leave.
    pub close: Closeup,
    pub settings: VerdictSettings,
    /// Storeys of the buildings around the feet, see [`Masses::storeys`].
    pub storeys: &'a Storeys,
}

/// What one rule asks for one part, given by its place in the assembly. `None` leaves it whole.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Proposal {
    pub rule: &'static str,
    pub part: usize,
    pub verdict: Option<Verdict>,
}

/// A floor of a stair, points on it, and what may stand between them and the eye.
type Flight<'a> = (&'a Surface, Vec<Vec3>, Sight);
type Step<'a> = &'a dyn Fn(&mut BTreeMap<usize, Verdict>);

/// What stands in front of an area.
struct Front {
    /// Wings of the declared buildings that the figure is not in. Each one leaves as a whole.
    wings: BTreeSet<usize>,
    /// Single masses.
    parts: Vec<(usize, Verdict)>,
}

/// The floor nearest to a plan position, among those being shown. Its plane is what a wall
/// beside it is cut along.
fn nearest_floor(
    map: &WalkMap,
    floors: impl Iterator<Item = SurfaceId>,
    p: Vec2,
) -> Option<&Surface> {
    let floors = floors.filter_map(|id| map.surface(id));
    floors.map(|s| (s.boundary.distance(p), s)).min_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, s)| s)
}

/// The floor that a wall hides, which its cut follows. Two flights may lie on both sides of it.
pub fn floor_behind(
    map: &WalkMap,
    floors: impl Iterator<Item = SurfaceId>,
    p: Vec2,
    eye: Vec3,
) -> Option<&Surface> {
    nearest_floor(map, floors, p + (p - eye.xz()).normalize_or_zero() * BEHIND)
}

fn level_at(surface: &Surface, p: Vec2) -> f32 {
    let (low, high) = surface.elevation_range();
    surface.height_at(p).clamp(low, high)
}

/// Half of a box along its longest side, and whether that side runs along the ground.
fn lengthwise(solid: &OrientedBox) -> (Vec3, bool) {
    let sides = solid.axes().into_iter().zip(solid.half.to_array());
    let (axis, half) = sides.max_by(|a, b| a.1.total_cmp(&b.1)).unwrap();
    (axis * half, axis.y.abs() < UPRIGHT)
}

/// Whether a wall only meets another part with its end. A partition says nothing about the height
/// of the facade it runs into.
fn ends_at(wall: &Mass, part: &Mass) -> bool {
    let half = wall.solid.half;
    let level = wall.solid.axes().into_iter().zip(half.to_array()).filter(|(a, _)| a.y.abs() < 0.5);
    let longest = level.max_by(|a, b| a.1.total_cmp(&b.1));
    let offset = part.solid.center - wall.solid.center;
    wall.role == Role::Wall && longest.is_some_and(|(axis, half)| axis.dot(offset).abs() > half)
}

/// A point of the ground, clear of the ground itself.
fn raised(at: Vec3) -> Vec3 {
    at + Vec3::Y * 0.1
}

/// What the figure needs to see for its next steps.
struct Route<'a> {
    /// Floors of the stair in use, with points on them.
    flights: Vec<Flight<'a>>,
    /// Ground around the feet.
    near: Vec<Spot>,
    close: Sight,
}

/// What lies between the eye and a group of points. Rejects cheaply what cannot stand in between.
struct Sight {
    eye: Vec3,
    toward: Vec3,
    /// Radius around the middle of the points, at the eye and at the points.
    spread: [f32; 2],
}

impl Sight {
    fn over(eye: Vec3, points: impl Iterator<Item = Vec3> + Clone) -> Self {
        let (center, spread) = Self::around(points);
        Self { eye, toward: center - eye, spread: [0.0, spread] }
    }

    /// The same for parallel lines, each one from its own eye.
    fn along(offset: Vec3, points: impl Iterator<Item = Vec3> + Clone) -> Self {
        let (center, spread) = Self::around(points);
        Self { eye: center + offset, toward: -offset, spread: [spread; 2] }
    }

    fn around(points: impl Iterator<Item = Vec3> + Clone) -> (Vec3, f32) {
        let center = points.clone().sum::<Vec3>() / points.clone().count().max(1) as f32;
        (center, points.map(|p| p.distance(center)).fold(0.0, f32::max))
    }

    fn misses(&self, mass: &Mass, margin: f32) -> bool {
        let offset = mass.solid.center - self.eye;
        let along = (offset.dot(self.toward) / self.toward.length_squared()).clamp(0.0, 1.0);
        let [near, far] = self.spread;
        let limit = mass.solid.half.length() + near.lerp(far, along) + margin;
        offset.distance_squared(self.toward * along) > limit * limit
    }
}

impl Scene<'_> {
    pub fn decide(&self, previous: &Verdicts) -> Verdicts {
        self.decide_with(previous, None)
    }

    /// The same decision, with what every rule asked for on the way.
    pub fn explain(&self, previous: &Verdicts) -> (Verdicts, Vec<Proposal>) {
        let mut log = Vec::new();
        (self.decide_with(previous, Some(&mut log)), log)
    }

    fn decide_with(&self, previous: &Verdicts, mut log: Option<&mut Vec<Proposal>>) -> Verdicts {
        // Proposals of all rules and areas, reduced to one per mass.
        let mut chosen: BTreeMap<usize, Verdict> = BTreeMap::new();
        let climbs = self.climbs();
        let route = self.route(&climbs);
        let ahead = self.landings_ahead(&climbs, &route, previous);
        let settled = self.settled_walls(previous);
        let limited = self.limited_walls();
        let mut propose = |rule: &'static str, part: usize, mut verdict: Verdict| {
            let follows = matches!(verdict.reason, Reason::Boundary | Reason::Foreground);
            if ahead.contains(&part) || (follows && settled.contains_key(&part)) {
                return;
            }
            if let (Treatment::CutAt(level), Some(limit)) = (verdict.treatment, limited.get(&part))
            {
                verdict.treatment = Treatment::CutAt(level.min(*limit));
            }
            if let Some(log) = &mut log {
                log.push(Proposal { rule, part, verdict: Some(verdict) });
            }
            let kept = chosen.entry(part).or_insert(verdict);
            if verdict.outranks(kept) {
                *kept = verdict;
            }
        };
        let ceilings = self.ceilings();
        for (&building, &level) in &ceilings {
            // Lintels go along with the heads of the walls, but for those of the far side.
            let ceiling = self.storeys.get(&building).map_or(level, |s| s.ceiling - BEARING);
            let stays = |i: &usize| {
                self.mass(*i).bounds.min.y < ceiling && self.is_outer(*i, building, FAR)
            };
            for i in self.above(building, level).filter(|i| !stays(i)) {
                propose("above the storey", i, OVERHEAD);
            }
        }
        let common = self.settings.common_height();
        let shared = self.is_shared();
        for (&building, storey) in self.storeys {
            let backs = |i: &usize, highest: f32| {
                let mut floors = climbs.iter().filter(|f| f.elevation_range().1 > highest);
                !shared && floors.any(|floor| self.closes(*i, floor))
            };
            // A flight climbs up to the cut. The walls beside it would vanish there. Those of a
            // stair further away enclose it from every side. In the stair in use, the one on this
            // side is in the way.
            let cut = self.cut(storey);
            let mut flights = if shared { Vec::new() } else { self.flights(building, cut) };
            flights.retain(|flight| climbs.iter().all(|climb| climb.id != flight.id));
            let whole = |i: &usize| {
                backs(i, cut - STATURE)
                    || flights.iter().any(|flight| self.flanks(*i, flight))
                    || self.is_outer(*i, building, FAR)
                    || settled.contains_key(i)
            };
            for i in self.sliced(building, cut).filter(|i| !whole(i)) {
                let treatment = Treatment::CutAt(cut);
                propose("cut of the storey", i, Verdict { treatment, reason: Reason::Storey });
            }
            let near = self.near_side(building).filter(|i| {
                // At the corner with a far side, a detail goes with its wall and a post stays.
                let corner = shared && self.is_outer(self.facade_of(*i), building, FAR);
                !backs(i, f32::MIN) && !corner && !self.is_free(*i)
            });
            for i in near {
                if let Some(verdict) = self.lowered(i, storey.floor, common, Reason::Boundary) {
                    propose("near side", i, verdict);
                }
            }
        }
        for (&i, &level) in &settled {
            if let Some(verdict) = level.and_then(|at| self.lowered(i, at, 0.0, Reason::Storey)) {
                propose("interior walls", i, verdict);
            }
        }
        for (&i, &limit) in &limited {
            if let Some(verdict) = self.lowered(i, limit, 0.0, Reason::Storey) {
                propose("interior walls", i, verdict);
            }
        }
        let mut leaving: BTreeMap<usize, Vec<&Patch>> = BTreeMap::new();
        let mut singles = Vec::new();
        for patch in &self.focus.patches {
            let kept = |i: &usize| settled.contains_key(i) || self.clears(patch, *i);
            for i in self.overhead(patch).into_iter().filter(|i| !kept(i)) {
                propose("above the room", i, OVERHEAD);
            }
            let Front { wings, parts } = self.in_front(patch, previous);
            for wing in wings {
                leaving.entry(wing).or_default().push(patch);
            }
            singles.extend(parts);
        }
        // Only the places it hides settle how a wing leaves, whatever their order.
        for (&wing, hidden) in &leaving {
            for (i, verdict) in self.leaves(&self.masses.wings[wing], hidden) {
                propose("wing in front", i, verdict);
            }
        }
        for (i, verdict) in self.facades(&singles) {
            propose("same facade", i, verdict);
        }
        for (i, verdict) in singles {
            if !self.mass(i).wing.is_some_and(|w| leaving.contains_key(&w)) {
                propose("in front", i, verdict);
            }
        }
        // With a shared height, the walls of a stair are settled like the others.
        if !shared {
            for (i, verdict) in self.beside_climbs(&route, previous) {
                propose("hides a flight", i, verdict);
            }
        }
        // What is left has to hold together. Every step has the last word on the parts it changes.
        let steps: [(&'static str, Step); 6] = [
            ("up close", &|chosen| self.come_closer(previous, chosen)),
            ("above a flight", &|chosen| {
                if !shared {
                    self.continue_walls(&climbs, chosen);
                }
            }),
            ("carries a walkway", &|chosen| self.keep_walkways_carried(chosen)),
            ("without support", &|chosen| self.drop_what_would_float(chosen)),
            ("carries nothing", &|chosen| self.drop_idle_beams(chosen)),
            ("detail", &|chosen| self.fix_details(chosen)),
        ];
        for (rule, step) in steps {
            let before = log.is_some().then(|| chosen.clone());
            step(&mut chosen);
            if let (Some(log), Some(before)) = (&mut log, before) {
                let parts: BTreeSet<usize> = before.keys().chain(chosen.keys()).copied().collect();
                let changed = parts.into_iter().filter(|i| before.get(i) != chosen.get(i));
                let state = |part| Proposal { rule, part, verdict: chosen.get(&part).copied() };
                log.extend(changed.map(state));
            }
        }
        chosen.into_iter().map(|(i, v)| (self.masses.assembly.parts()[i], v)).collect()
    }

    /// Whether everything that is cut ends at one height. What the figure hides behind then never
    /// follows it: its outline shows through.
    fn is_shared(&self) -> bool {
        self.settings.walls.common_height().is_some()
    }

    /// Whether the view turned so much since the former decision that nothing in front can be
    /// expected to stay in front.
    fn has_turned(&self) -> bool {
        let [now, then] = [self.offset, self.former].map(|way| way.xz().normalize_or_zero());
        now.dot(then) < TURNED || self.tilt.abs() > TILTED
    }

    /// How a mass already gave way for what it hides.
    fn already<'p>(&self, i: usize, previous: &'p Verdicts) -> Option<&'p Verdict> {
        previous.get(&self.masses.assembly.parts()[i]).filter(|_| !self.has_turned())
    }

    /// Whether the former decision looked at a wall from the side it is looked at now. A wall that
    /// stood whole behind a flight says nothing once it stands in front of it.
    fn same_side(&self, i: usize) -> bool {
        let Some((_, across)) = level_axes(&self.mass(i).solid) else { return true };
        let [now, then] = [self.offset, self.former].map(|way| self.faces(across, way));
        now == then
    }

    /// Which face of a wall is seen along a way to the camera: 1, -1, or 0 along its length.
    fn faces(&self, across: Vec2, way: Vec3) -> i8 {
        let toward = across.normalize_or_zero().dot(way.xz().normalize_or_zero());
        if toward.abs() <= EDGE_ON { 0 } else { toward.signum() as i8 }
    }

    fn mass(&self, i: usize) -> &Mass {
        &self.masses.masses[i]
    }

    /// Where the line of sight from a point leaves what the point lies against.
    fn clear_of(&self, at: Vec3, by: f32) -> Vec3 {
        at + (self.eye - at).normalize_or_zero() * by
    }

    /// Storey in use of the building that a mass belongs to.
    fn storey(&self, i: usize) -> Option<&Storey> {
        self.storeys.get(&self.mass(i).building?)
    }

    /// Where the walls of a storey end, when all of them end at the common height. A storey as high
    /// as a hall, or open to the sky, has no such line.
    fn common(&self, storey: &Storey) -> Option<f32> {
        let height = self.settings.walls.common_height()?;
        let ordinary = storey.floor.is_finite() && storey.ceiling - storey.floor <= TALL;
        ordinary.then(|| storey.cut().min(storey.floor + height))
    }

    fn cut(&self, storey: &Storey) -> f32 {
        self.common(storey).unwrap_or(storey.cut())
    }

    /// Whether a part belongs to the open frame of a hall or of a passage: a post or a beam too
    /// thin to hide more than a piece of the figure, and not set in a wall that is cut.
    fn is_free(&self, i: usize) -> bool {
        let mass = self.mass(i);
        let set_in = |j: usize| {
            let wall = self.mass(j);
            let shared =
                wall.bounds.max.y.min(mass.bounds.max.y) - wall.bounds.min.y.max(mass.bounds.min.y);
            wall.role == Role::Wall && shared > self.settings.common_height()
        };
        matches!(mass.role, Role::Column | Role::Beam)
            && mass.girth <= SLENDER
            && self.settings.walls.common_height().is_some()
            && self.storey(i).is_some_and(|storey| self.common(storey).is_none())
            && !self.hosts_near(&mass.bounds).any(set_in)
    }

    /// The rest of the facades that lose a part for what they hide. A window, its lintel and the
    /// post beside it end together.
    fn facades(&self, singles: &[(usize, Verdict)]) -> Vec<(usize, Verdict)> {
        let mut out = Vec::new();
        for &(i, verdict) in singles {
            let Some((building, storey)) =
                self.mass(i).building.and_then(|b| Some((b, self.storeys.get(&b)?)))
            else {
                continue;
            };
            let here = self.mass(i).bounds.min.y < storey.ceiling - BEARING;
            let level = self.common(storey).filter(|_| here && self.is_outer(i, building, FAR));
            let Some(level) = level else { continue };
            let solid = &self.mass(i).solid;
            let (axis, level_axis) = lengthwise(solid);
            if !level_axis {
                continue;
            }
            let across = axis.xz().normalize_or_zero().perp();
            let along = |j: &usize| {
                let mass = self.mass(*j);
                let offset = (mass.solid.center - solid.center).xz();
                offset.dot(across).abs() < ALIGNED
                    && mass.bounds.min.y < storey.ceiling
                    && mass.bounds.max.y > level
                    && self.is_outer(*j, building, FAR)
            };
            let height = self.settings.common_height();
            let parts = (0..self.masses.masses.len()).filter(along);
            out.extend(
                parts.filter_map(|j| {
                    Some((j, self.lowered(j, storey.floor, height, verdict.reason)?))
                }),
            );
        }
        out
    }

    /// Whether an area climbs by more than a person looks over. Its floors then hide one another
    /// and its walls hide some of them only, so each one is judged on its own.
    fn is_climb(&self, patch: &Patch) -> bool {
        patch.space.is_some() && climbs(self.map, &patch.floors)
    }

    /// Whether the figure is on a stair, one of its landings included.
    fn is_climbing(&self) -> bool {
        self.focus.patches.iter().any(|p| p.claim == Claim::Place && self.is_climb(p))
    }

    /// Interior walls whose height does not follow the figure, with the elevation where each one
    /// ends. Those of the storeys below stay whole, under their ceiling. So does the wall behind the
    /// flight in use: it hides nothing of that flight, and closes the one on its other side.
    fn settled_walls(&self, previous: &Verdicts) -> BTreeMap<usize, Option<f32>> {
        let walls = self.masses.masses.iter().enumerate();
        let settle = |(i, mass): (usize, &Mass)| {
            let storey = self.storey(i)?;
            if self.is_shared() && self.stands_behind(i, previous) {
                return Some((i, None));
            }
            let wall = mass.partition?;
            let level = self.settings.walls.settle(wall, storey.cut())?;
            if wall.divider == Divider::Stair && self.common(storey).is_none() {
                let foot = self.flight_behind(i).unwrap_or(wall.floor);
                let hiding = Partition { floor: foot, ..wall };
                let level = self.settings.walls.settle(hiding, storey.cut()).unwrap_or(level);
                return Some((i, self.turn(i, wall, level, previous)));
            }
            match wall.floor - storey.floor {
                above if above > BEARING => None,
                below if below < -BEARING => Some((i, None)),
                _ => Some((i, Some(level))),
            }
        };
        walls.filter_map(settle).collect()
    }

    /// Where a wall of an open stair ends, in a hall that no floor divides. The landings of the
    /// stair stand for storeys: nothing shows of a wall above the one in use, and the walls below
    /// it are whole. The one in use ends at `level`.
    fn turn(&self, i: usize, wall: Partition, level: f32, previous: &Verdicts) -> Option<f32> {
        let part = &self.masses.assembly.parts()[i];
        let known = !previous.is_empty() && self.same_side(i);
        let former = previous.get(part).map(|v| v.treatment).filter(|_| known);
        let whole = known && former.is_none();
        let feet = self.footing.position.y;
        let arrived =
            |landing: f32, was: bool| feet >= landing - ARRIVAL - if was { DEPARTURE } else { 0.0 };
        if arrived(wall.leads_to, whole) {
            None
        } else if arrived(wall.floor, known && former != Some(Treatment::Hidden)) {
            match former {
                Some(Treatment::CutAt(at)) if self.flight_in_front(i).is_some() => Some(at),
                _ => Some(level),
            }
        } else {
            Some(f32::MIN)
        }
    }

    /// Whether a wall between two flights is behind the one in use. Around the ends of that flight
    /// the wall stays as it was, so hesitating there changes nothing.
    fn stands_behind(&self, i: usize, previous: &Verdicts) -> bool {
        let Some(flight) = self.flight_in_front(i) else { return false };
        let whole = !previous.is_empty()
            && !previous.contains_key(&self.masses.assembly.parts()[i])
            && self.same_side(i);
        let (low, high) = flight.elevation_range();
        let feet = self.footing.position.y;
        whole || (feet > low + DEPARTURE && feet < high - DEPARTURE)
    }

    /// The flight in use, when a wall between two flights is on its far side.
    fn flight_in_front(&self, i: usize) -> Option<&Surface> {
        let used = self.map.surface(self.footing.surface).filter(|floor| !floor.is_flat())?;
        (self.parts_from(i, used) == Some(false)).then_some(used)
    }

    /// Foot of the flight that a wall hides, when the figure is on it or right before it.
    fn flight_behind(&self, i: usize) -> Option<f32> {
        let used = self.map.surface(self.footing.surface)?;
        let next = self.map.exits(used.id).filter_map(|p| self.map.surface(p.other(used.id)));
        let floors = next.filter(|_| used.is_flat()).chain([used]);
        let flights = floors.filter(|floor| !floor.is_flat());
        let hidden = flights.filter(|flight| self.parts_from(i, flight) == Some(true));
        hidden.map(|flight| flight.elevation_range().0).reduce(f32::min)
    }

    /// Whether a wall between two flights stands between one of them and the camera, `None` for
    /// anything else. Only the direction of the view counts, so the answer is the same from all of
    /// the stair. Seen along its length, a wall hides neither side.
    fn parts_from(&self, i: usize, flight: &Surface) -> Option<bool> {
        let foot = flight.elevation_range().0;
        if !self.mass(i).parts_flights || !self.runs_along(i, flight, [WAIST, foot], |_| true) {
            return None;
        }
        let solid = &self.mass(i).solid;
        let across = level_axes(solid)?.1.normalize_or_zero();
        let side = across.dot(flight.boundary.center() - solid.center.xz());
        Some(f32::from(self.faces(across, self.offset)) * side < 0.0)
    }

    /// Pieces of long walls beside a stair, with the elevation of the pieces next to them. They
    /// still give way for the stair, and never come higher.
    fn limited_walls(&self) -> BTreeMap<usize, f32> {
        let pieces = self.masses.pieces.keys().filter_map(|id| self.masses.assembly.index(*id));
        let limit = |i: usize| {
            let (wall, storey) = (self.mass(i).partition?, self.storey(i)?);
            let here = (wall.floor - storey.floor).abs() < BEARING;
            let settled = self.settings.walls.settle(wall, storey.cut()).is_some();
            let beside = here && !settled && wall.divider == Divider::Stair;
            beside.then(|| self.settings.walls.height(wall, storey.cut())).flatten()
        };
        pieces.filter_map(|i| Some((i, limit(i)?))).collect()
    }

    /// Whether a mass is a wall of the stair of an area. What starts above its last step, such as
    /// a footbridge close by, only stands in front of it.
    fn encloses_climb(&self, patch: &Patch, i: usize) -> bool {
        let floors = patch.floors.iter().filter_map(|id| self.map.surface(*id));
        let top = floors.map(|floor| floor.elevation_range().1).fold(f32::MIN, f32::max);
        self.is_climb(patch)
            && self.mass(i).bounds.min.y <= top + BEARING
            && self.is_beside(patch, i)
    }

    /// Floors of the stairs in use and of those a few steps away. What encloses a stair depends
    /// on them and never on the step the figure stands on.
    fn climbs(&self) -> Vec<&Surface> {
        let patches = self.focus.patches.iter().filter(|p| self.is_climb(p));
        let floors = patches.flat_map(|p| &p.floors);
        floors.filter_map(|id| self.map.surface(*id)).collect()
    }

    /// Whether a part of the building in use tells its rooms apart: it stands on the floor of the
    /// storey, and the cut of that storey leaves it low enough to see most of the floor behind.
    /// The wall of a high hall hides much more, and what hangs above only gets in the way.
    fn is_partition(&self, i: usize) -> bool {
        let mass = self.mass(i);
        let stands = |storey: &Storey| {
            let top = mass.bounds.max.y.min(storey.cut());
            mass.bounds.min.y < storey.floor + BEARING && top < storey.floor + OVERLOOKED
        };
        matches!(mass.role, Role::Wall | Role::Volume | Role::Column)
            && self.storey(i).is_some_and(stands)
    }

    /// Flights of a building that start below an elevation and come close to it, or go past it.
    fn flights(&self, building: usize, level: f32) -> Vec<&Surface> {
        let masses = self.masses.masses.iter().filter(|m| m.building == Some(building));
        let floors = masses.filter_map(|m| self.map.surface(m.surface?));
        let passes = |floor: &&Surface| {
            let (low, high) = floor.elevation_range();
            !floor.is_flat() && low < level && high > level - STATURE
        };
        floors.filter(passes).collect()
    }

    /// The ground that has to stay in view for the next steps.
    fn route<'s>(&'s self, climbs: &[&'s Surface]) -> Route<'s> {
        let flight = |floor: &&'s Surface| {
            let points = floor.boundary.grid(FINE).into_iter().map(|p| raised(floor.at(p)));
            let points: Vec<Vec3> = points.collect();
            let sight = Sight::over(self.eye, points.iter().copied());
            (*floor, points, sight)
        };
        let near: Vec<Spot> = self.focus.vicinity.spots(self.map, FINE, NEAR[1]).collect();
        let close = Sight::over(self.eye, near.iter().map(|s| raised(s.at)));
        Route { flights: climbs.iter().map(flight).collect(), near, close }
    }

    /// Whether a mass gives way for a floor of a stair. On a flight, a wall does not yet for the one
    /// after the next landing: it stands behind the figure, and says where the stair goes on.
    fn counts(&self, mass: &Mass, floor: &Surface) -> bool {
        let used = self.footing.surface;
        mass.role != Role::Wall
            || self.map.surface(used).is_none_or(Surface::is_flat)
            || floor.id == used
            || self.map.exits(used).any(|portal| portal.other(used) == floor.id)
    }

    /// Floors of the stair in use that a mass hides a good part of, while they are still to climb.
    /// A mass that already gave way does so a little sooner.
    fn flights_behind<'r>(
        &'r self,
        route: &'r Route,
        mass: &'r Mass,
        gone: bool,
    ) -> impl Iterator<Item = &'r Flight<'r>> {
        let k = usize::from(gone);
        let flights = route.flights.iter().filter(|(floor, ..)| self.counts(mass, floor));
        let hidden = move |(floor, points, sight): &&Flight| {
            // The step right below is still where the figure stands.
            let counts = |at: &&Vec3| {
                (floor.id == self.footing.surface || at.y >= self.footing.position.y - BELOW[k])
                    && mass.solid.meets_segment(self.clear_of(**at, AT_FOOT), self.eye, 0.0)
            };
            !sight.misses(mass, 0.0)
                && points.iter().filter(counts).count() as f32 >= SHARE[k] * points.len() as f32
        };
        flights.filter(hidden)
    }

    /// Whether a mass hides a good part of a flight still to climb, and the floors around the feet
    /// that it hides.
    fn blocks(&self, route: &Route, i: usize, gone: bool) -> (bool, BTreeSet<SurfaceId>) {
        let (mass, k) = (self.mass(i), usize::from(gone));
        let ahead = self.flights_behind(route, mass, gone).next().is_some();
        let hides = |at| mass.solid.meets_segment(self.clear_of(at, AT_FOOT), self.eye, 0.0);
        let matters = |at: Vec3| at.y >= self.footing.position.y - BELOW[k];
        let spots = route.near.iter().filter(|s| s.distance <= NEAR[k] && matters(s.at));
        (ahead, spots.filter(|s| hides(raised(s.at))).map(|s| s.floor).collect())
    }

    /// The landing that a wall gave way for, while the figure is on it or on the first steps
    /// beside it. The wall between two flights is judged by the flights alone.
    fn holds_landing(&self, route: &Route, i: usize) -> Option<SurfaceId> {
        let (mass, feet) = (self.mass(i), self.footing.position);
        if route.flights.iter().any(|(floor, ..)| !floor.is_flat() && self.closes(i, floor)) {
            return None;
        }
        let landings = route.flights.iter().filter(|(floor, _, sight)| {
            let climbed = feet.y - floor.elevation_range().0;
            floor.is_flat() && climbed.abs() < LEFT[0] && !sight.misses(mass, 0.0)
        });
        let hidden = |at: &Vec3| {
            at.xz().distance(feet.xz()) < TURN
                && mass.solid.meets_segment(self.clear_of(*at, AT_FOOT), self.eye, 0.0)
        };
        landings.filter(|(_, points, _)| points.iter().any(hidden)).map(|(f, ..)| f.id).next()
    }

    /// Landings that the stair in use leads up to. Each one belongs to the next storey, and says
    /// where the flight ends as soon as it is clear of the way there.
    fn landings_ahead(
        &self,
        climbs: &[&Surface],
        route: &Route,
        previous: &Verdicts,
    ) -> BTreeSet<usize> {
        let feet = self.footing.position;
        let used = |floor: &&&Surface| {
            let mut places = self.focus.patches.iter().filter(|p| p.claim == Claim::Place);
            places.any(|p| p.floors.contains(&floor.id))
        };
        let exits = climbs.iter().filter(used).flat_map(|floor| {
            let top = floor.elevation_range().1;
            let beyond =
                self.map.exits(floor.id).filter_map(|p| self.map.surface(p.other(floor.id)));
            beyond.filter(move |next| next.is_flat() && next.elevation_range().0 > top - BEARING)
        });
        let above: BTreeSet<SurfaceId> =
            exits.filter(|next| next.elevation_range().0 > feet.y).map(|next| next.id).collect();
        let masses = self.masses.masses.iter().enumerate();
        let landings =
            masses.filter(|(_, mass)| mass.surface.is_some_and(|id| above.contains(&id)));
        if self.is_shared() {
            // The flight in use shows where it ends, on all of its steps and from all of the
            // landing at its foot.
            let around = |id: SurfaceId| {
                let next = self.map.exits(id).filter_map(move |p| self.map.surface(p.other(id)));
                next.filter(|floor| !floor.is_flat())
            };
            let under = self.map.surface(self.footing.surface);
            let flights: Vec<&Surface> = match under {
                Some(floor) if floor.is_flat() => around(floor.id)
                    .filter(|f| f.elevation_range().0 > floor.elevation_range().0 - BEARING)
                    .collect(),
                floor => floor.into_iter().collect(),
            };
            let leads = |id: SurfaceId| {
                let ends = |f: &&Surface| self.map.exits(f.id).any(|p| p.other(f.id) == id);
                flights.iter().any(ends)
            };
            let own = landings.filter(|(_, mass)| mass.surface.is_some_and(leads));
            return own.map(|(i, _)| i).collect();
        }
        let clear = |(i, mass): &(usize, &Mass)| {
            // A first look knows nothing of what was in view.
            let unknown = previous.is_empty() || self.has_turned();
            let gone = unknown || self.already(*i, previous).is_some();
            let (ahead, spots) = self.blocks(route, *i, gone);
            let covers =
                |height: &f32| mass.solid.meets_segment(feet + Vec3::Y * *height, self.eye, 0.0);
            !ahead && spots.is_empty() && !BODY.iter().any(covers)
        };
        landings.filter(clear).map(|(i, _)| i).collect()
    }

    /// Walls of the building in use that hide a stair, or the ground right around the feet.
    ///
    /// A wall between two flights hides one and is the back of the other. It gives way while it
    /// hides a good part of a floor that the figure is on or about to climb, or the place it may
    /// step to next. What lies below the feet has been climbed and claims nothing.
    fn beside_climbs(&self, route: &Route, previous: &Verdicts) -> Vec<(usize, Verdict)> {
        let feet = self.footing.position;
        let Route { flights: grids, near, close } = route;
        if self.storeys.is_empty() || near.is_empty() {
            return Vec::new();
        }
        let points = || {
            let floors = grids.iter().flat_map(|(_, points, _)| points.iter().copied());
            floors.chain(near.iter().map(|s| raised(s.at)))
        };
        let around = Bounds {
            min: points().fold(self.eye, Vec3::min),
            max: points().fold(self.eye, Vec3::max),
        };
        let mut out = Vec::new();
        for i in self.hosts_near(&around) {
            let mass = self.mass(i);
            let Some(storey) = self.storey(i).filter(|_| !self.is_shown(mass)) else { continue };
            let passes = matches!(mass.role, Role::Foundation | Role::Bracket | Role::Trim);
            let hopeless =
                close.misses(mass, 0.0) && grids.iter().all(|(.., sight)| sight.misses(mass, 0.0));
            if passes || mass.girth < BROAD_INDOORS || hopeless {
                continue;
            }
            let former = self.already(i, previous).filter(|v| v.reason == Reason::Boundary);
            let hides = |at| mass.solid.meets_segment(self.clear_of(at, AT_FOOT), self.eye, 0.0);
            let (ahead, mut spots) = self.blocks(route, i, former.is_some());
            spots.extend(former.and_then(|_| self.holds_landing(route, i)));
            if !(ahead || !spots.is_empty()) || self.is_guard(i) || self.is_free(i) {
                continue;
            }
            let mut lowest = [f32::MAX; 2];
            // The floors it hides, but for those a flight or more below.
            let mut serves = |floor: &Surface| {
                let (low, high) = floor.elevation_range();
                for (lowest, left) in lowest.iter_mut().zip(LEFT) {
                    if high >= feet.y - left {
                        *lowest = lowest.min(low);
                    }
                }
            };
            for (floor, points, sight) in
                grids.iter().filter(|(floor, ..)| self.counts(mass, floor))
            {
                let hidden = || points.iter().filter(|p| hides(**p)).count() as f32;
                if !sight.misses(mass, 0.0) && hidden() >= SHARE[1] * points.len() as f32 {
                    serves(floor);
                }
            }
            spots.iter().filter_map(|id| self.map.surface(*id)).for_each(&mut serves);
            let [strict, loose] = lowest.map(|low| {
                let low = if low == f32::MAX { storey.floor } else { low };
                // A wall also says where its own floor ends, whatever lies below. On the way up
                // to that floor, it is in the way like any other.
                let arrived = feet.y >= storey.floor - BELOW[1];
                let stands_here = arrived && mass.bounds.min.y >= storey.floor - BEARING;
                if stands_here { low.max(storey.floor) } else { low }
            });
            let height = self.settings.cut_height;
            // It stays where it was cut as long as that still makes sense.
            let level = match former.map(|v| v.treatment) {
                Some(Treatment::CutAt(level)) => (level - height).clamp(loose.min(strict), strict),
                _ => strict,
            };
            let floor = if storey.floor.is_finite() { level } else { f32::NEG_INFINITY };
            let verdict = self.lowered(i, floor, height, Reason::Boundary);
            out.extend(verdict.map(|verdict| (i, verdict)));
        }
        out
    }

    /// Keeps the walls of the next storey on top of one that stays whole along a flight. Without them, nothing would be left of the wall behind the figure at
    /// the top of the climb.
    fn continue_walls(&self, climbs: &[&Surface], chosen: &mut BTreeMap<usize, Verdict>) {
        let now = &*chosen;
        let asked = |i: &usize| now.get(i).is_some_and(|v| v.reason == Reason::Boundary);
        let assembly = &self.masses.assembly;
        let flights = climbs.iter().filter(|floor| !floor.is_flat());
        let walls = flights.flat_map(|floor| {
            let high = floor.elevation_range().1;
            let (min, max) = floor.boundary.bounds();
            let around = Bounds {
                min: Vec3::new(min.x - BESIDE, high - BEARING, min.y - BESIDE),
                max: Vec3::new(max.x + BESIDE, high + BEARING, max.y + BESIDE),
            };
            let starts = move |i: &usize| (self.mass(*i).bounds.min.y - high).abs() < BEARING;
            let near: Vec<usize> = self.hosts_near(&around).filter(starts).collect();
            let whole = move |i: &usize| {
                assembly.supports(*i).any(|j| self.closes(j, floor) && !now.contains_key(&j))
            };
            let near = near.into_iter().filter(whole);
            near.filter(move |i| self.runs_behind(*i, floor, high)).map(move |i| (i, high))
        });
        let concerned = |i: &usize| now.contains_key(i) && !asked(i);
        let walls: Vec<(usize, f32)> = walls.filter(|(i, _)| concerned(i)).collect();
        for (i, level) in walls {
            // The height it will have at the next landing, so that it moves once.
            let treatment = Treatment::CutAt(level + self.settings.cut_height);
            chosen.insert(i, Verdict { treatment, reason: Reason::Storey });
        }
    }

    /// Whether a part is fixed to a floor.
    fn is_rail(&self, i: usize) -> bool {
        let host = self.masses.assembly.host(i);
        !self.mass(i).edges.is_empty() || (host != i && self.mass(host).surface.is_some())
    }

    /// Whether a part only comes up to the waist along the floor it edges. Guardrails and
    /// parapets say where the ground ends and hide next to nothing.
    fn is_guard(&self, i: usize) -> bool {
        let mass = self.mass(i);
        if self.is_rail(i) {
            return true;
        }
        let at = mass.solid.center.xz();
        let floor = floor_behind(self.map, self.focus.floors(), at, self.neutral);
        let level = floor.filter(|f| f.boundary.distance(at) < BESIDE).map(|f| level_at(f, at));
        level.is_some_and(|y| mass.bounds.max.y <= y + WAIST && mass.bounds.max.y > y)
    }

    /// The floors being shown never give way.
    fn is_shown(&self, mass: &Mass) -> bool {
        mass.surface.is_some_and(|id| self.focus.floors().any(|f| f == id))
    }

    /// A floor inside a declared building comes and goes with it. Any other walkway is a bridge,
    /// a dock, or a street, and stays in view unless it covers a room.
    fn is_kept(&self, mass: &Mass) -> bool {
        mass.surface.is_some() && (mass.building.is_none() || self.is_shown(mass))
    }

    /// Buildings with a room in view, and the elevation of its ceiling. The room under the
    /// feet decides for its own building.
    fn ceilings(&self) -> BTreeMap<usize, f32> {
        let feet = self.footing.position.xz();
        let limited = self.storeys.iter().filter(|(_, storey)| storey.ceiling.is_finite());
        let mut out: BTreeMap<_, _> = limited.map(|(b, storey)| (*b, self.cut(storey))).collect();
        for patch in &self.focus.patches {
            let space = patch.space.and_then(|id| self.spaces.get(id));
            let Some(space) = space.filter(|s| s.height.is_finite()) else {
                continue;
            };
            let occupied = patch.floors.contains(&self.footing.surface);
            let (at, floor) = if occupied {
                // The lowest floor of a stair, so that nothing changes until its next landing.
                let floors = space.floors.iter().filter_map(|id| self.map.surface(*id));
                (feet, floors.map(|s| s.elevation_range().0).reduce(f32::min))
            } else {
                (space.outline.center(), space.floor_at(self.map, feet).map(|(_, y)| y))
            };
            let Some(floor) = floor else { continue };
            let inside = |b: &Envelope| b.holds(at, floor + 0.5 * space.height, 0.0);
            for (building, _) in self.masses.buildings.iter().enumerate().filter(|(_, b)| inside(b))
            {
                out.entry(building).or_insert(floor + space.height - 0.1);
            }
        }
        out
    }

    /// Everything of a building from an elevation up. A mass that starts lower stays, and may
    /// still give way for what it hides.
    fn above(&self, building: usize, level: f32) -> impl Iterator<Item = usize> + '_ {
        let masses = self.masses.masses.iter().enumerate();
        let concerned = move |(i, mass): &(usize, &Mass)| {
            mass.building == Some(building)
                && mass.bounds.min.y >= level
                && self.masses.assembly.host(*i) == *i
                && !self.is_shown(mass)
        };
        masses.filter(concerned).map(|(i, _)| i)
    }

    /// Parts of a building that an elevation goes through, floors left aside.
    fn sliced(&self, building: usize, level: f32) -> impl Iterator<Item = usize> + '_ {
        let masses = self.masses.masses.iter().enumerate();
        let crosses = move |(_, mass): &(usize, &Mass)| {
            mass.building == Some(building)
                && mass.surface.is_none()
                && mass.role != Role::Foundation
                && mass.bounds.min.y < level
                && mass.bounds.max.y > level
        };
        masses.filter(crosses).map(|(i, _)| i)
    }

    /// Outer walls of the building in use that face the camera. They stay low from the moment the
    /// figure is inside, wherever it goes on that storey.
    fn near_side(&self, building: usize) -> impl Iterator<Item = usize> + '_ {
        let outer = move |i: &usize| {
            (self.is_outer(*i, building, NEAR_EYE) || self.closes_hall(*i, building))
                && !self.is_guard(*i)
        };
        (0..self.masses.masses.len()).filter(outer)
    }

    /// Whether a wall closes a hall toward the camera, while the building goes on behind it.
    fn closes_hall(&self, i: usize, building: usize) -> bool {
        let mass = self.mass(i);
        let hall = mass.partition.is_some_and(|wall| wall.divider == Divider::Hall);
        if !self.is_shared() || !hall || mass.building != Some(building) {
            return false;
        }
        let toward = self.offset.xz().normalize_or_zero();
        let ground = |side: f32| {
            let at = mass.solid.center.xz() + toward * (side * OUTSIDE);
            self.map.surfaces().iter().any(|floor| floor.boundary.contains(at, 0.0))
        };
        ground(FAR) && !ground(NEAR_EYE)
    }

    /// Whether a part belongs to the outer walls of a building, on the side of the camera or on
    /// the far one. Those of the far side hide nothing of what is inside.
    fn is_outer(&self, i: usize, building: usize, side: f32) -> bool {
        let mass = self.mass(i);
        let toward = self.offset.xz().normalize_or_zero();
        let center = mass.solid.center;
        let beyond = center.xz() + toward * (side * OUTSIDE);
        mass.building == Some(building)
            && mass.surface.is_none()
            && !matches!(mass.role, Role::Foundation | Role::Slab)
            && !self.masses.buildings[building].holds(beyond, center.y, 0.0)
    }

    /// How a mass that gives way is cut at a height above a floor. What is lower than that stays.
    fn lowered(&self, i: usize, floor: f32, height: f32, reason: Reason) -> Option<Verdict> {
        let mass = self.mass(i);
        let level = floor + height;
        let treatment = if !level.is_finite() {
            Treatment::CutAlongFloors(height)
        } else if mass.bounds.max.y <= level {
            return None;
        } else if mass.bounds.min.y >= level - BEARING {
            Treatment::Hidden
        } else {
            Treatment::CutAt(level)
        };
        Some(Verdict { treatment, reason })
    }

    /// Masses near a volume. Details are left out, they follow their host.
    fn hosts_near(&self, bounds: &Bounds) -> impl Iterator<Item = usize> + '_ {
        let assembly = &self.masses.assembly;
        let near = self.masses.structure.solids().parts_near(bounds, 0.0);
        near.into_iter()
            .filter_map(|id| assembly.index(id))
            .filter(|&i| assembly.host(i) == i && self.mass(i).role != Role::Foundation)
    }

    /// Where the camera is once the figure stands on a point. An area inside a building is looked
    /// at this way, point by point, so that the answer is the same from all of it.
    fn eye_from(&self, at: Vec3) -> Vec3 {
        at + self.offset
    }

    /// Whether an area is a room of a building in use.
    fn is_inside(&self, patch: &Patch) -> bool {
        let Some(space) = patch.space.and_then(|id| self.spaces.get(id)) else { return false };
        let (center, level) = (space.outline.center(), patch.lowest() + 0.5);
        self.storeys.keys().any(|&b| self.masses.buildings[b].holds(center, level, 0.0))
    }

    /// Whether a part is a floor of a stair.
    fn is_flight(&self, i: usize) -> bool {
        let space = self.mass(i).surface.and_then(|id| self.spaces.of_floor(id));
        space.is_some_and(|space| climbs(self.map, &space.floors))
    }

    /// Whether a part is a floor that the stair of an area leads to.
    fn is_landing(&self, patch: &Patch, i: usize) -> bool {
        let Some(floor) = self.mass(i).surface.filter(|_| self.is_climb(patch)) else {
            return false;
        };
        self.map.exits(floor).any(|portal| patch.floors.contains(&portal.other(floor)))
    }

    /// Whether a part tops an area inside the open volume of a hall and hides nothing that
    /// matters: the frame of a stair, a landing further up. What spans the hall is no part of it.
    fn clears(&self, patch: &Patch, i: usize) -> bool {
        let hall = |storey: &Storey| {
            self.common(storey).is_none() && self.mass(i).bounds.max.y < storey.cut()
        };
        let space = patch.space.and_then(|id| self.spaces.get(id));
        let within = |p: &Vec3| space.is_some_and(|s| s.outline.contains(p.xz(), PROUD));
        let hides = |s: &Sample| self.mass(i).solid.meets_segment(s.at, self.eye_from(s.at), 0.0);
        self.is_shared()
            && self.storey(i).is_some_and(hall)
            && (self.is_flight(i)
                || self.mass(i).solid.corners().iter().all(within)
                    && !patch.samples.iter().any(hides))
    }

    /// Roofs and upper floors of a space, down to its clear height.
    fn overhead(&self, patch: &Patch) -> Vec<usize> {
        let space = patch.space.and_then(|id| self.spaces.get(id));
        let Some(space) = space.filter(|s| s.height.is_finite()) else {
            return Vec::new();
        };
        let (min, max) = space.outline.bounds();
        let levels = patch.samples.iter().map(|s| s.at.y);
        let lowest = levels.fold(f32::MAX, f32::min) + space.height - 0.1;
        // A camera that comes down does not put a roof back over the figure.
        let highest = lowest.max(self.eye.y).max(self.neutral.y);
        let above =
            Bounds { min: Vec3::new(min.x, lowest, min.y), max: Vec3::new(max.x, highest, max.y) };
        let covers = |i: &usize| {
            let mass = self.mass(*i);
            let center = mass.bounds.min.midpoint(mass.bounds.max).xz();
            if self.is_shown(mass) {
                return false;
            }
            let Some((_, floor)) = space.floor_at(self.map, center) else {
                return false;
            };
            if mass.bounds.min.y < floor + space.height - 0.1 {
                return false;
            }
            let shared = mass.solid.footprint().and_then(|own| {
                let area = own.area();
                Some(own.intersection(&space.outline)?.area() / area)
            });
            space.outline.contains(center, 0.0) || shared.is_some_and(|s| s > 0.25)
        };
        self.hosts_near(&above).filter(covers).collect()
    }

    /// What hides a good part of an area from the camera.
    fn in_front(&self, patch: &Patch, previous: &Verdicts) -> Front {
        let total = patch.total();
        let indoors = patch.space.is_some();
        // Inside the building in use, an area is looked at from all of it at once, see `eye_from`.
        let steady = self.is_shared() && self.is_inside(patch);
        let points = || patch.samples.iter().map(|s| s.at);
        let ends = || points().chain(points().filter(|_| steady).map(|at| self.eye_from(at)));
        let low = ends().fold(self.eye, Vec3::min);
        let high = ends().fold(self.eye, Vec3::max);
        let ground = patch.lowest();
        let sights = [Sight::over(self.eye, points()), Sight::along(self.offset, points())];
        let broad = if indoors { BROAD_INDOORS } else { BROAD };

        let wider = if self.is_climbing() { RELEASE_CLIMBING } else { RELEASE_MARGIN };
        let share = |mask: u64| {
            let samples = patch.samples.iter().enumerate();
            samples.filter(|(k, _)| mask >> k & 1 == 1).map(|(_, s)| s.weight).sum::<f32>() / total
        };
        let passes = |share: f32, threshold: f32, gone: bool| {
            share >= threshold * if gone { RELEASE } else { 1.0 }
        };
        // Ground also ends at the foot of the wall behind it, which hides none of it. A mass that
        // already gave way is taken a little larger, so its foot is further out.
        let clear = |margin: f32| -> Vec<Vec3> {
            points().map(|at| self.clear_of(at, AT_FOOT + 2.0 * margin)).collect()
        };
        let (strict, loose) = (clear(0.0), clear(wider));
        let own: Vec<[Vec3; 2]> = points()
            .map(|at| (at, self.eye_from(at)))
            .map(|(at, eye)| [at + (eye - at).normalize_or_zero() * AT_FOOT, eye])
            .collect();
        let height = self.settings.common_height();
        let mut out = Vec::new();
        let mut hits: Vec<(usize, u64, bool)> = Vec::new();
        let mut owners: BTreeMap<GroupId, (u64, bool)> = BTreeMap::new();
        for i in self.hosts_near(&Bounds { min: low, max: high }) {
            let mass = self.mass(i);
            let eligible = match mass.role {
                Role::Volume | Role::Wall | Role::Slab | Role::Column => true,
                // A truss in the street stays. A beam over a room belongs to its ceiling.
                Role::Beam => indoors || mass.building.is_some(),
                // Docks and bridges open locally. What they rest on usually carries others.
                Role::Deck => mass.building.is_some() && !self.is_shown(mass),
                Role::Foundation | Role::Bracket | Role::Trim => false,
            };
            // A stair shows whole in the building in use.
            let steady = steady && self.storey(i).is_some();
            let kept = steady && self.is_flight(i);
            if !eligible || kept || mass.girth < broad || mass.bounds.max.y < ground + 0.15 {
                continue;
            }
            if sights[usize::from(steady)].misses(mass, wider) {
                continue;
            }
            let former = self.already(i, previous);
            let gone = !steady && former.is_some_and(|v| v.reason != Reason::Storey);
            // Whatever makes a mass give way also keeps it away. It would flicker otherwise. What
            // a partition hides of its room barely depends on the place of the figure.
            let wide = gone && !self.is_partition(i);
            let hidden = |k: usize| {
                if steady {
                    return mass.solid.meets_segment(own[k][0], own[k][1], 0.0);
                }
                mass.solid.meets_segment(strict[k], self.eye, 0.0)
                    || wide && mass.solid.meets_segment(loose[k], self.eye, wider)
            };
            let mask = (0..patch.samples.len()).filter(|k| hidden(*k));
            let mask = mask.fold(0_u64, |mask, k| mask | 1 << k);
            if mask != 0 {
                hits.push((i, mask, gone));
                let owner = owners.entry(mass.owner).or_default();
                *owner = (owner.0 | mask, owner.1 | gone);
            }
        }
        let blocking: BTreeMap<GroupId, bool> = owners
            .into_iter()
            .map(|(id, (mask, gone))| (id, passes(share(mask), self.settings.obstruction, gone)))
            .collect();
        let blocks = |i: usize| blocking.get(&self.mass(i).owner).copied().unwrap_or(false);
        // A wing in front leaves as one, and in one manner. Judged part by part, its roof, its
        // posts and its walls would go at different places along the street.
        let away = |i: usize| {
            let mass = self.mass(i);
            mass.wing.filter(|_| mass.building.is_some_and(|b| !self.storeys.contains_key(&b)))
        };
        let mut wings: BTreeMap<usize, (u64, bool)> = BTreeMap::new();
        for &(i, mask, gone) in hits.iter().filter(|h| blocks(h.0)) {
            if let Some(wing) = away(i) {
                let wing = wings.entry(wing).or_default();
                *wing = (wing.0 | mask, wing.1 | gone);
            }
        }
        wings.retain(|_, (mask, gone)| passes(share(*mask), BOUNDARY_SHARE, *gone));
        let mut wings: BTreeSet<usize> = wings.into_keys().collect();
        if patch.claim == Claim::Place {
            wings.extend(self.looked_through(previous));
        }
        for (i, mask, gone) in hits {
            let beside = self.is_beside(patch, i);
            let passes = if self.is_partition(i) {
                // A room reads well with a corner behind a wall. The next steps are judged apart.
                share(mask) >= CORNER[usize::from(gone)]
            } else {
                blocks(i) || indoors && beside && passes(share(mask), BOUNDARY_SHARE, gone)
            };
            if !passes || away(i).is_some_and(|w| !wings.contains(&w)) {
                continue;
            }
            let verdict = if let Some(storey) = self.storey(i) {
                // The next room shows over the walls of this one. Those beside a stair are judged
                // flight by flight, see `beside_climbs`.
                let moves = patch.claim == Claim::Place || !self.is_partition(i);
                let climb = if self.is_shared() {
                    self.is_landing(patch, i)
                } else {
                    self.encloses_climb(patch, i)
                };
                if !moves || climb || self.is_guard(i) {
                    continue;
                }
                if self.is_free(i) {
                    continue;
                }
                self.lowered(i, storey.floor, height, Reason::Boundary)
            } else if beside {
                if self.is_guard(i) {
                    continue;
                }
                let treatment = Treatment::CutAlongFloors(height);
                Some(Verdict { treatment, reason: Reason::Boundary })
            } else {
                Some(self.withdrawn(i, ground, height))
            };
            out.extend(verdict.map(|verdict| (i, verdict)));
        }
        Front { wings, parts: out }
    }

    /// Wings that a camera looks through because it came down to them. Nothing but thin parts may
    /// be in its way at the height of a shop window, and yet it stands inside the shop. From the
    /// chosen framing one looks at the walls above, which are judged like any other mass.
    fn looked_through(&self, previous: &Verdicts) -> Vec<usize> {
        if self.eye.y >= self.neutral.y {
            return Vec::new();
        }
        let body = self.footing.position + Vec3::Y * WAIST;
        let steps = (body.distance(self.eye) / STRIDE).ceil();
        let inside = |wing: &Wing, building: usize, margin: f32| {
            let mut points = (0..=steps as u32).map(|k| body.lerp(self.eye, k as f32 / steps));
            points.any(|at| {
                self.masses.buildings[building].holds(at.xz(), at.y, margin)
                    && wing.outlines.iter().any(|o| o.distance(at.xz()) <= margin)
            })
        };
        let wings = self.masses.wings.iter().enumerate();
        let away = wings.filter_map(|(k, wing)| {
            let building = self.mass(*wing.members.first()?).building?;
            let gone =
                |i: &usize| self.already(*i, previous).is_some_and(|v| v.reason != Reason::Storey);
            let margin = if wing.members.iter().any(gone) { BESIDE } else { 0.0 };
            (!self.storeys.contains_key(&building) && inside(wing, building, margin)).then_some(k)
        });
        away.collect()
    }

    /// How a single mass further in front gives way: like a wall beside the ground, as long as
    /// it stands lower.
    fn withdrawn(&self, i: usize, ground: f32, height: f32) -> Verdict {
        let stands = self.mass(i).bounds.min.y < ground - BEARING;
        let level = ground + height;
        let treatment = if stands { Treatment::CutAt(level) } else { Treatment::Hidden };
        Verdict { treatment, reason: Reason::Foreground }
    }

    /// What a wing loses when it hides some places. Its foot stays, at one height for all of it,
    /// and says where the building stands. Nothing is left of what starts higher.
    fn leaves(&self, wing: &Wing, hidden: &[&Patch]) -> Vec<(usize, Verdict)> {
        let assembly = &self.masses.assembly;
        let Some(ground) = self.ground_beside(wing, hidden) else { return Vec::new() };
        let own = wing.members.iter().copied().filter(|&i| {
            let floor = self.mass(assembly.host(i)).surface;
            !self.is_shown(self.mass(i)) && (floor.is_none() || assembly.host(i) == i)
        });
        let (low, sloped, reason) = ground;
        let height = self.settings.common_height();
        let leave = |i: usize| {
            if !sloped {
                return self.lowered(i, low, height, reason);
            }
            let bounds = self.mass(i).bounds;
            let cut = Verdict { treatment: Treatment::CutAlongFloors(height), reason };
            let level = self.kept(cut, bounds.min.midpoint(bounds.max).xz());
            let gone = bounds.min.y >= level - BEARING;
            Some(if gone { Verdict { treatment: Treatment::Hidden, ..cut } } else { cut })
        };
        own.filter_map(|i| Some((i, leave(i)?))).collect()
    }

    /// What the walls of a wing in front are measured from: the lowest ground beside it, and
    /// whether that ground slopes. They then end along the slope.
    fn ground_beside(&self, wing: &Wing, hidden: &[&Patch]) -> Option<(f32, bool, Reason)> {
        let gap = |floor: &Surface| {
            wing.outlines.iter().map(|o| floor.boundary.gap(o)).fold(f32::MAX, f32::min)
        };
        // The place of the figure comes first. Whatever lies lower further away would otherwise
        // take the edge of the ground it stands on.
        let first = hidden.iter().map(|p| p.claim).min()?;
        let patches = hidden.iter().filter(|p| p.claim == first);
        let floors = patches.flat_map(|p| &p.floors).filter_map(|id| self.map.surface(*id));
        let gaps: Vec<(f32, &Surface)> = floors.map(|floor| (gap(floor), floor)).collect();
        let nearest = gaps.iter().map(|g| g.0).fold(f32::MAX, f32::min);
        let beside = nearest < BESIDE;
        let (mut low, mut high) = (f32::MAX, f32::MIN);
        for (_, floor) in gaps.iter().filter(|g| g.0 <= nearest.max(BESIDE)) {
            let (a, b) = floor.elevation_range();
            (low, high) = (low.min(a), high.max(b));
        }
        let reason = if beside { Reason::Boundary } else { Reason::Foreground };
        let sloped = beside && high - low >= BEARING;
        (low < f32::MAX).then_some((low, sloped, reason))
    }

    /// Whether a wall runs along the far side of a floor, with no way through that side. Between
    /// two flights of a stair, the same wall hides one and closes the other.
    fn closes(&self, i: usize, floor: &Surface) -> bool {
        let (low, high) = floor.elevation_range();
        self.runs_behind(i, floor, low.midpoint(high))
    }

    /// Whether a wall runs along one side of a flight, whichever it is.
    fn flanks(&self, i: usize, flight: &Surface) -> bool {
        self.runs_along(i, flight, [0.0, flight.elevation_range().1], |_| true)
    }

    /// Whether a wall that starts no higher than an elevation runs along the far side of a floor.
    fn runs_behind(&self, i: usize, floor: &Surface, highest: f32) -> bool {
        self.runs_along(i, floor, [WAIST, highest], |faces_eye| faces_eye)
    }

    /// The same for the sides that `counts` accepts, given whether each one is a far side, and for a
    /// wall that comes at least so far above the low end of the side.
    fn runs_along(
        &self,
        i: usize,
        floor: &Surface,
        [above, highest]: [f32; 2],
        counts: impl Fn(bool) -> bool,
    ) -> bool {
        let mass = self.mass(i);
        if mass.role != Role::Wall {
            return false;
        }
        let corners = mass.solid.corners();
        let ways: Vec<Vec2> = self.map.exits(floor.id).map(|p| p.middle().xz()).collect();
        floor.boundary.edges().any(|(a, b)| {
            let along = (b - a).normalize_or_zero();
            let mut inward = along.perp();
            if inward.dot(floor.boundary.center() - a) < 0.0 {
                inward = -inward;
            }
            let faces_eye = inward.dot(self.neutral.xz() - a) > 0.0;
            let leads = |p: &Vec2| (*p - a).dot(inward).abs() < 0.1;
            if !counts(faces_eye) || ways.iter().any(leads) {
                return false;
            }
            let span = |axis: Vec2| {
                let reach = corners.iter().map(|p| axis.dot(p.xz() - a));
                reach.fold((f32::MAX, f32::MIN), |(low, high), at| (low.min(at), high.max(at)))
            };
            let ((back, front), (start, end)) = (span(inward), span(along));
            let shared = end.min(a.distance(b)) - start.max(0.0);
            let levels = [a, b].map(|p| level_at(floor, p));
            let stands = mass.bounds.max.y > levels[0].min(levels[1]) + above
                && mass.bounds.min.y < highest + BEARING;
            // The end of a wall that meets the side at an angle does not close it.
            stands && (-BESIDE..0.1).contains(&front) && shared >= (front - back).max(CLOSING)
        })
    }

    fn is_beside(&self, patch: &Patch, i: usize) -> bool {
        let Some(own) = self.mass(i).solid.footprint() else {
            return false;
        };
        let close = |ground: &ConvexPolygon| ground.gap(&own) < BESIDE;
        match patch.space.and_then(|id| self.spaces.get(id)) {
            Some(space) => close(&space.outline),
            None => {
                let mut floors = patch.floors.iter().filter_map(|id| self.map.surface(*id));
                floors.any(|s| close(&s.boundary))
            }
        }
    }

    /// Elevation kept of a mass at a plan position.
    pub fn kept(&self, verdict: Verdict, p: Vec2) -> f32 {
        match verdict.treatment {
            Treatment::Hidden => f32::NEG_INFINITY,
            Treatment::CutAt(level) => level,
            Treatment::CutAlongFloors(height) => {
                let floor = floor_behind(self.map, self.focus.floors(), p, self.neutral);
                floor.map_or(f32::INFINITY, |s| level_at(s, p) + height)
            }
        }
    }

    /// Whether a verdict leaves anything of a mass to look at.
    fn leaves_some(&self, i: usize, verdict: Verdict) -> bool {
        let mass = self.mass(i);
        self.kept(verdict, mass.solid.center.xz()) > mass.bounds.min.y + TOUCH
    }

    /// Whether `support` holds up `part` rather than touching its side.
    fn bears(&self, support: usize, part: usize) -> bool {
        // A deck may hang halfway up a truss. Elsewhere, only what is below carries. Two
        // attached buildings touch at every storey, and neither holds the other up.
        let (support, part) = (self.mass(support), self.mass(part));
        let apart = support.building.zip(part.building).is_some_and(|(a, b)| a != b);
        (support.role == Role::Beam && !apart) || support.bounds.max.y < part.bounds.min.y + BEARING
    }

    /// Chosen parts that hold up a walkway still in view, directly or through others. Only
    /// follows what rests on them, however large the city is. A building in cutaway shows its
    /// floors without the walls below, so those claim nothing.
    fn carrying(&self, chosen: &BTreeMap<usize, Verdict>) -> Vec<bool> {
        let assembly = &self.masses.assembly;
        let mut concerned = vec![false; self.masses.masses.len()];
        let mut stack: Vec<usize> = chosen.keys().copied().collect();
        let mut above = Vec::new();
        while let Some(i) = stack.pop() {
            if std::mem::replace(&mut concerned[i], true) {
                continue;
            }
            let mass = self.mass(i);
            if mass.surface.is_some() && mass.building.is_none() && !chosen.contains_key(&i) {
                above.push(i);
            }
            stack.extend(assembly.carried(i).filter(|&c| self.bears(i, c)));
        }
        let mut carrying = vec![false; concerned.len()];
        while let Some(i) = above.pop() {
            for s in assembly.supports(i) {
                if concerned[s] && !carrying[s] && self.bears(s, i) {
                    carrying[s] = true;
                    above.push(s);
                }
            }
        }
        carrying
    }

    /// Restores what a visible walkway needs. A truss stays or goes as one piece.
    fn keep_walkways_carried(&self, chosen: &mut BTreeMap<usize, Verdict>) {
        let carrying = self.carrying(chosen);
        let trusses: BTreeSet<usize> = chosen.keys().filter_map(|&i| self.mass(i).truss).collect();
        chosen.retain(|&i, verdict| {
            let mass = self.mass(i);
            let at = mass.bounds.min.midpoint(mass.bounds.max).xz();
            let loses_top = self.kept(*verdict, at) < mass.bounds.max.y - BEARING;
            !(carrying[i] && (loses_top || mass.role == Role::Beam))
        });
        for members in trusses.into_iter().map(|t| &self.masses.trusses[t]) {
            let first = members.iter().filter_map(|i| chosen.get(i)).min_by_key(|v| v.reason);
            let Some(reason) = first.map(|v| v.reason) else {
                continue;
            };
            for &i in members {
                if members.iter().any(|&m| carrying[m]) {
                    chosen.remove(&i);
                } else {
                    chosen.insert(i, Verdict { treatment: Treatment::Hidden, reason });
                }
            }
        }
    }

    /// Gives details the verdict of what they are fixed to. A pilaster often runs along several
    /// masses. It ends where the lowest of those that give way ends.
    fn fix_details(&self, chosen: &mut BTreeMap<usize, Verdict>) {
        let assembly = &self.masses.assembly;
        let mut details: Vec<usize> = chosen
            .keys()
            .flat_map(|&i| {
                let rails = self.masses.rails.get(&i).into_iter().flatten().copied();
                assembly.details(i).chain(assembly.carried(i)).chain(rails)
            })
            .filter(|&d| assembly.host(d) != d)
            .collect();
        details.sort_unstable();
        details.dedup();
        for d in details {
            let own = self.mass(d);
            // A rail belongs to the floor it edges, whatever its ends touch. A post that two
            // floors share stays with the last of them.
            let still = own.edges.iter().find(|&floor| !chosen.contains_key(floor));
            let host = *still.or(own.edges.first()).unwrap_or(&self.facade_of(d));
            let at = own.bounds.min.midpoint(own.bounds.max).xz();
            let main = chosen.get(&host).copied();
            // A rail belongs to its floor, whatever wall it touches. A detail that starts no
            // lower than a mass on its way out goes with it, in the same manner.
            let base = self.mass(host).bounds.min.y;
            let starts_there = own.bounds.min.y > base - BEARING;
            // Whether anything is left of what it belongs to. A duct along a building does not
            // outlast it on the ground of another one.
            let owned = own.role == Role::Bracket
                || assembly.supports(d).any(|s| {
                    let verdict = chosen.get(&s);
                    let mass = assembly.host(s) == s && self.mass(s).owner == own.owner;
                    mass && verdict.is_none_or(|v| self.leaves_some(s, *v))
                });
            // A roof cut along a floor below it is gone, although another floor may be nearer to
            // what stands on that roof.
            let sunk = |v: &Verdict| {
                let along = matches!(v.treatment, Treatment::CutAlongFloors(_));
                along && !owned && self.kept(*v, at) > own.bounds.min.y
            };
            if starts_there && host != d && main.as_ref().is_some_and(sunk) {
                let reason = main.map_or(Reason::Boundary, |v| v.reason);
                chosen.insert(d, Verdict { treatment: Treatment::Hidden, reason });
                continue;
            }
            let alone = self.mass(host).surface.is_some()
                || (starts_there && main.is_some_and(|v| v.treatment == Treatment::Hidden));
            // The next wing may leave alone, and its neighbor keeps its own details.
            let wing = self.mass(host).wing;
            let alike = |s: usize| {
                let mass = self.mass(s);
                mass.owner == own.owner && mass.wing == wing && !ends_at(mass, own)
            };
            let beside = assembly
                .supports(d)
                .filter(|&s| !alone && s != host && assembly.host(s) == s && alike(s));
            // Highest point at which it still touches a mass in view.
            let held = |chosen: &BTreeMap<usize, Verdict>| {
                let masses = assembly.supports(d).filter(|&s| assembly.host(s) == s);
                let tops = masses.map(|s| {
                    let kept = chosen.get(&s).map_or(f32::MAX, |v| self.kept(*v, at));
                    kept.min(self.mass(s).bounds.max.y)
                });
                tops.fold(f32::NEG_INFINITY, f32::max)
            };
            let lowest = std::iter::once(host)
                .chain(beside)
                .filter_map(|m| {
                    let verdict = *chosen.get(&m)?;
                    if verdict.treatment != Treatment::Hidden {
                        return Some((self.kept(verdict, at), verdict));
                    }
                    // What runs below it ends where the rest still holds it.
                    let base = self.mass(m).bounds.min.y.min(held(chosen));
                    let runs_below = own.bounds.min.y < base - BEARING && (alone || owned);
                    let treatment =
                        if runs_below { Treatment::CutAt(base) } else { Treatment::Hidden };
                    Some((base, Verdict { treatment, ..verdict }))
                })
                .min_by(|a, b| a.0.total_cmp(&b.0));
            // Once the lintel above a window is gone, its panes end with the rest of the facade.
            let set = chosen.get(&d).filter(|v| v.treatment != Treatment::Hidden).copied();
            let set = set.filter(|_| main.is_none_or(|v| v.treatment == Treatment::Hidden));
            let verdict = set.or(lowest.map(|found| found.1));
            if let Some(mut verdict) = verdict {
                // A panel hung from a rail that is gone ends with the bench at its foot.
                let left = held(chosen);
                let once = assembly.supports(d).map(|s| self.mass(s).bounds.max.y);
                let once = once.fold(f32::NEG_INFINITY, f32::max).min(own.bounds.max.y);
                if left > own.bounds.min.y + BEARING
                    && self.kept(verdict, at).min(once) > left + LOOSE
                {
                    verdict.treatment = Treatment::CutAt(left);
                }
                chosen.insert(d, verdict);
            }
        }
    }

    /// What a detail is fixed to. Neither the end of a partition nor the post at a corner says
    /// anything about a facade: a detail that lies in the line of one belongs to it.
    fn facade_of(&self, d: usize) -> usize {
        let assembly = &self.masses.assembly;
        let (own, host) = (self.mass(d), assembly.host(d));
        if host == d || !(self.mass(host).role == Role::Column || ends_at(self.mass(host), own)) {
            return host;
        }
        let mut found: Option<(usize, Vec2)> = None;
        for s in assembly.supports(d) {
            let mass = self.mass(s);
            let axis = lengthwise(&mass.solid).0.xz().normalize_or_zero();
            let offset = (own.solid.center - mass.solid.center).xz();
            let in_line = mass.role == Role::Wall && offset.dot(axis.perp()).abs() < TOUCH;
            if !in_line || mass.owner != own.owner || ends_at(mass, own) {
                continue;
            }
            match found {
                // Two facades meet here.
                Some((_, other)) if other.dot(axis).abs() < 0.5 => return host,
                Some((kept, _)) if self.mass(kept).bounds.max.y >= mass.bounds.max.y => {}
                _ => found = Some((s, axis)),
            }
        }
        found.map_or(host, |(s, _)| s)
    }

    /// Beams of a hall that only carried a floor leave with it. What a beam meets at one of its
    /// ends does not rest on it.
    fn drop_idle_beams(&self, chosen: &mut BTreeMap<usize, Verdict>) {
        if !self.is_shared() {
            return;
        }
        let assembly = &self.masses.assembly;
        let hidden = |i: usize| chosen.get(&i).filter(|v| v.treatment == Treatment::Hidden);
        let floors = chosen.keys().filter(|i| self.mass(**i).surface.is_some());
        let floors = floors.filter_map(|&i| Some((i, *hidden(i)?)));
        let beams = floors.flat_map(|(i, verdict)| assembly.supports(i).map(move |b| (b, verdict)));
        let idle = |(b, _): &(usize, Verdict)| {
            let mass = self.mass(*b);
            let along = |j: usize| {
                let (own, other) = (mass.bounds, self.mass(j).bounds);
                let shared = (own.max.min(other.max) - own.min.max(other.min)).xz();
                let size = (own.max - own.min).xz();
                if size.x > size.y { shared.x > 0.1 } else { shared.y > 0.1 }
            };
            let carried = assembly.carried(*b).filter(|&j| assembly.host(j) == j);
            let mut carried = carried.filter(|&j| along(j));
            mass.role == Role::Beam
                && self.storey(*b).is_some_and(|storey| self.common(storey).is_none())
                && !chosen.contains_key(b)
                && carried.all(|j| hidden(j).is_some())
        };
        let beams: Vec<(usize, Verdict)> = beams.filter(idle).collect();
        chosen.extend(beams);
    }

    fn drop_what_would_float(&self, chosen: &mut BTreeMap<usize, Verdict>) {
        let assembly = &self.masses.assembly;
        let with_details: Vec<usize> =
            chosen.keys().flat_map(|&i| std::iter::once(i).chain(assembly.details(i))).collect();
        let holds = |support: usize, part: usize| {
            let carried = self.mass(part).bounds;
            let at = carried.min.midpoint(carried.max).xz();
            let verdict = chosen.get(&assembly.host(support));
            verdict.is_none_or(|v| self.kept(*v, at) > carried.min.y + 0.02)
        };
        let mut floating = assembly.left_floating(&with_details, holds);
        // What is itself cut may have lost everything below as well.
        let hidden = |i: &usize| {
            let verdict = chosen.get(&assembly.host(*i));
            verdict.is_some_and(|v| v.treatment == Treatment::Hidden)
        };
        let gone: Vec<usize> = with_details.iter().copied().filter(hidden).collect();
        let hanging = assembly.left_floating(&gone, holds).into_iter();
        floating.extend(hanging.filter(|i| {
            let verdict = chosen.get(i);
            verdict.is_none_or(|v| self.leaves_some(*i, *v))
        }));
        for i in floating {
            // Details follow their host. Bridges and floors in use are never dropped for this.
            if assembly.host(i) == i && !self.is_kept(self.mass(i)) {
                let hidden = Treatment::Hidden;
                chosen.insert(i, Verdict { treatment: hidden, reason: Reason::Unsupported });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::azimuth::ORIGINAL;
    use crate::camera::{Lens, player_view};
    use crate::focus::{Reach, Site};
    use crate::scenes::Scene as Views;
    use district_demo::{District, Layout, Stage};
    use strate_core::contract::Tier;
    use strate_core::space::SpacePlan;
    use strate_core::structure::Era;
    use strate_core::surface::{Footing, WalkPlan};

    const REACH: Reach = Reach { ground: 8.0, doorway: 3.5 };

    fn part(name: &str, role: Role, min: [f32; 3], max: [f32; 3]) -> Part {
        let shape = OrientedBox::from_bounds(Bounds { min: min.into(), max: max.into() });
        let owner = name.split('/').next().unwrap_or(name);
        Part::new(name, owner, Era(0), role, shape)
    }

    /// A small house with a doorway to a street, a tower in front of it, another behind, and a
    /// footbridge that rests on a pier in the line of sight.
    fn town() -> (WalkMap, Spaces, Structure) {
        let floor = |min: [f32; 2], max: [f32; 2]| ConvexPolygon::rect(min.into(), max.into());
        let mut plan = WalkPlan::default();
        plan.add(Surface::flat("hall", floor([0.0, 0.0], [10.0, 10.0]), 0.0));
        plan.add(Surface::flat("street", floor([-20.0, 0.0], [0.0, 10.0]), 0.0));
        plan.add(Surface::flat("bridge", floor([12.0, 10.0], [16.0, 30.0]), 12.5));
        plan.add(Surface::flat("attic", floor([2.0, 2.0], [8.0, 8.0]), 8.4));
        plan.link("hall", "street");
        let map = plan.build().unwrap();
        let hall = SpacePlan {
            name: "hall".into(),
            floors: vec!["hall".into()],
            height: 4.0,
            outline: None,
        };
        let spaces = Spaces::new(&map, [hall]).unwrap();
        let mut deck = part("deck/bridge", Role::Deck, [12.0, 12.0, 10.0], [16.0, 12.5, 30.0]);
        deck.surface = map.surface_named("bridge").map(|s| s.id);
        let mut attic = part("deck/attic", Role::Deck, [2.0, 8.0, 2.0], [8.0, 8.4, 8.0]);
        attic.surface = map.surface_named("attic").map(|s| s.id);
        let structure = Structure::new([
            part("bed", Role::Foundation, [-60.0, -3.0, -60.0], [60.0, -0.5, 60.0]),
            part("house/roof", Role::Slab, [-0.3, 4.0, -0.3], [10.3, 4.4, 10.3]),
            part("house/loft", Role::Volume, [2.0, 4.4, 2.0], [8.0, 8.0, 8.0]),
            part("house/south", Role::Wall, [0.0, -0.5, 10.0], [10.0, 4.0, 10.3]),
            part("house/east", Role::Wall, [10.0, -0.5, 0.0], [10.3, 4.0, 10.0]),
            part("house/north", Role::Wall, [0.0, -0.5, -0.3], [10.0, 4.0, 0.0]),
            part("house/pilaster", Role::Trim, [4.0, -0.5, 10.3], [4.4, 7.0, 10.5]),
            part("tower/body", Role::Volume, [17.0, -0.5, 17.0], [22.0, 21.0, 22.0]),
            part("mast/pole", Role::Column, [19.0, 21.0, 19.0], [19.2, 26.0, 19.2]),
            part("kiosk/body", Role::Volume, [12.0, -0.5, 5.0], [15.0, 12.0, 9.0]),
            part("rear/body", Role::Volume, [-20.0, -0.5, -20.0], [-12.0, 21.0, -12.0]),
            part("pier/body", Role::Volume, [12.5, -0.5, 11.0], [15.5, 12.0, 15.0]),
            deck,
            attic,
        ])
        .unwrap();
        (map, spaces, structure)
    }

    struct Seen {
        focus: Focus,
        verdicts: Verdicts,
    }

    fn look(
        (map, spaces, structure): (&WalkMap, &Spaces, &Structure),
        masses: &Masses,
        footing: Footing,
        previous: &Seen,
    ) -> Seen {
        look_through(Lens::P1, (map, spaces, structure), masses, footing, previous)
    }

    fn look_through(
        lens: Lens,
        (map, spaces, structure): (&WalkMap, &Spaces, &Structure),
        masses: &Masses,
        footing: Footing,
        previous: &Seen,
    ) -> Seen {
        let storeys = &masses.storeys(footing.position, &previous.verdicts);
        let away = |floor| masses.is_away(map, floor, storeys);
        let closed = |floor| masses.is_closed(map, floor, storeys);
        let level = |floor| masses.is_level(map, floor, storeys);
        let site = Site { map, spaces, structure, away: &away, closed: &closed, level: &level };
        let focus = Focus::around(site, footing, REACH, &previous.focus);
        let eye = player_view(footing.position, lens, ORIGINAL).translation;
        let offset = player_view(Vec3::ZERO, lens, ORIGINAL).translation;
        let settings = VerdictSettings::default();
        let scene = {
            let focus = &focus;
            Scene {
                map,
                spaces,
                masses,
                focus,
                footing,
                eye,
                neutral: eye,
                offset,
                former: offset,
                tilt: 0.0,
                close: Closeup::default(),
                settings,
                storeys,
            }
        };
        let verdicts = scene.decide(&previous.verdicts);
        Seen { focus, verdicts }
    }

    fn nothing() -> Seen {
        Seen { focus: Focus::default(), verdicts: Verdicts::new() }
    }

    fn in_town(surface: &str, x: f32, z: f32) -> BTreeMap<String, Verdict> {
        let (map, spaces, structure) = town();
        let floor = map.surface_named(surface).unwrap();
        let footing = Footing { surface: floor.id, position: floor.at(Vec2::new(x, z)) };
        let masses = Masses::of(&structure, &[]);
        let seen = look((&map, &spaces, &structure), &masses, footing, &nothing());
        let name = |id: PartId| structure.part(id).unwrap().name.clone();
        seen.verdicts.into_iter().map(|(id, v)| (name(id), v)).collect()
    }

    #[test]
    fn a_room_loses_its_roof_and_keeps_the_foot_of_its_near_walls() {
        let seen = in_town("hall", 5.0, 5.0);
        let verdict = |name: &str| seen.get(name).map(|v| (v.treatment, v.reason));
        let overhead = Some((Treatment::Hidden, Reason::Overhead));
        assert_eq!(verdict("house/roof"), overhead);
        assert_eq!(verdict("house/loft"), overhead);
        let cut = Some((Treatment::CutAlongFloors(1.8), Reason::Boundary));
        assert_eq!(verdict("house/south"), cut);
        assert_eq!(verdict("house/east"), cut);
        assert_eq!(verdict("house/north"), None, "the far wall bounds the room");
    }

    #[test]
    fn a_mass_in_front_keeps_its_foot_and_loses_what_stands_on_it() {
        let seen = in_town("hall", 5.0, 5.0);
        let foreground = Verdict { treatment: Treatment::CutAt(1.8), reason: Reason::Foreground };
        assert_eq!(seen["tower/body"], foreground);
        let falls = Verdict { treatment: Treatment::Hidden, reason: Reason::Unsupported };
        assert_eq!(seen["mast/pole"], falls);
        assert!(!seen.contains_key("rear/body"), "nothing behind the room is concerned");
    }

    /// A building with a tall wing in the line of sight and a low one beside it.
    #[test]
    fn only_the_wing_in_front_leaves_and_its_foot_stays() {
        let (map, spaces, structure) = town();
        let ell = [
            part("ell/tall", Role::Volume, [14.0, -0.5, 14.0], [22.0, 21.0, 22.0]),
            part("ell/cornice", Role::Trim, [13.8, 20.0, 14.0], [14.0, 21.0, 22.0]),
            part("ell/low", Role::Volume, [22.0, -0.5, 14.0], [50.0, 4.0, 18.0]),
            part("ell/plinth", Role::Trim, [22.0, -0.5, 13.8], [50.0, 2.0, 14.0]),
        ];
        let others = structure.parts().filter(|p| !p.name.starts_with("tower"));
        let others = others.filter(|p| !p.name.starts_with("mast")).cloned();
        let structure = Structure::new(others.chain(ell)).unwrap();
        let tier = |x: [f32; 2], z: [f32; 2], top: f32| Tier {
            outline: ConvexPolygon::rect(Vec2::new(x[0], z[0]), Vec2::new(x[1], z[1])),
            base: -0.5,
            top,
        };
        let tiers =
            vec![tier([14.0, 22.0], [14.0, 22.0], 21.0), tier([22.0, 50.0], [14.0, 18.0], 4.0)];
        let masses = Masses::of(&structure, &[Envelope { name: "ell".into(), tiers }]);
        let hall = map.surface_named("hall").unwrap();
        let footing = Footing { surface: hall.id, position: hall.center() };
        let seen = look((&map, &spaces, &structure), &masses, footing, &nothing()).verdicts;
        let treatment = |name| seen.get(&PartId::from_name(name)).map(|v| v.treatment);
        assert_eq!(treatment("ell/tall"), Some(Treatment::CutAt(1.8)));
        let gone = [Some(Treatment::Hidden), Some(Treatment::CutAt(1.8))];
        assert!(gone.contains(&treatment("ell/cornice")), "nothing is left at its height");
        assert_eq!(treatment("ell/low"), None, "it hides nothing");
        assert_eq!(treatment("ell/plinth"), None);
    }

    #[test]
    fn a_detail_ends_where_its_wall_is_cut() {
        // It also runs past the edge of the roof, which goes entirely.
        let seen = in_town("hall", 5.0, 5.0);
        assert_eq!(seen["house/pilaster"].treatment, Treatment::CutAlongFloors(1.8));
    }

    #[test]
    fn a_visible_walkway_keeps_what_it_rests_on() {
        let seen = in_town("hall", 5.0, 5.0);
        assert!(!seen.contains_key("pier/body") && !seen.contains_key("deck/bridge"));
    }

    #[test]
    fn an_upper_floor_leaves_unless_it_is_shown_as_well() {
        assert_eq!(in_town("hall", 5.0, 5.0)["deck/attic"].reason, Reason::Overhead);
        let (map, spaces, structure) = town();
        let site = Site {
            map: &map,
            spaces: &spaces,
            structure: &structure,
            away: &|_| false,
            closed: &|_| false,
            level: &|_| false,
        };
        let floor = |name: &str, p: Vec2| {
            let floor = map.surface_named(name).unwrap();
            Footing { surface: floor.id, position: floor.at(p) }
        };
        let around = |footing| Focus::around(site, footing, REACH, &Focus::default());
        let mut focus = around(floor("hall", Vec2::splat(5.0)));
        focus.patches.extend(around(floor("attic", Vec2::splat(5.0))).patches);
        let scene = Scene {
            map: &map,
            spaces: &spaces,
            masses: &Masses::of(&structure, &[]),
            focus: &focus,
            footing: floor("hall", Vec2::splat(5.0)),
            eye: player_view(Vec3::new(5.0, 0.0, 5.0), Lens::P1, ORIGINAL).translation,
            neutral: player_view(Vec3::new(5.0, 0.0, 5.0), Lens::P1, ORIGINAL).translation,
            offset: player_view(Vec3::ZERO, Lens::P1, ORIGINAL).translation,
            former: player_view(Vec3::ZERO, Lens::P1, ORIGINAL).translation,
            tilt: 0.0,
            close: Closeup::default(),
            settings: VerdictSettings::default(),
            storeys: &Storeys::new(),
        };
        let verdicts = scene.decide(&Verdicts::new());
        let gives_way = |name: &str| verdicts.contains_key(&PartId::from_name(name));
        assert!(!gives_way("deck/attic") && !gives_way("house/loft"), "one floor on another");
        assert!(gives_way("tower/body"));
    }

    #[test]
    fn a_mass_returns_only_once_it_hides_much_less() {
        let (map, spaces, structure) = town();
        let masses = Masses::of(&structure, &[]);
        let hall = map.surface_named("hall").unwrap();
        let footing = Footing { surface: hall.id, position: hall.center() };
        let site = Site {
            map: &map,
            spaces: &spaces,
            structure: &structure,
            away: &|_| false,
            closed: &|_| false,
            level: &|_| false,
        };
        let focus = Focus::around(site, footing, REACH, &Focus::default());
        let kiosk = PartId::from_name("kiosk/body");
        let gives_way = |obstruction: f32, previous: &Verdicts| {
            let scene = Scene {
                map: &map,
                spaces: &spaces,
                masses: &masses,
                focus: &focus,
                footing,
                eye: player_view(footing.position, Lens::P1, ORIGINAL).translation,
                neutral: player_view(footing.position, Lens::P1, ORIGINAL).translation,
                offset: player_view(Vec3::ZERO, Lens::P1, ORIGINAL).translation,
                former: player_view(Vec3::ZERO, Lens::P1, ORIGINAL).translation,
                tilt: 0.0,
                close: Closeup::default(),
                settings: VerdictSettings { obstruction, ..default() },
                storeys: &Storeys::new(),
            };
            scene.decide(previous).contains_key(&kiosk)
        };
        let gone = Verdict { treatment: Treatment::Hidden, reason: Reason::Foreground };
        let (fresh, gone) = (Verdicts::new(), Verdicts::from([(kiosk, gone)]));
        // The share it hides, found from outside.
        let share = (1..100).map(|i| i as f32 * 0.01).take_while(|t| gives_way(*t, &fresh)).last();
        let share = share.expect("it hides something");
        assert!(share * 1.8 < 1.0, "{share}");
        assert!(!gives_way(share * 1.8, &fresh) && gives_way(share * 1.8, &gone));
        assert!(!gives_way(1.0 / RELEASE + 0.1, &gone));
    }

    #[test]
    fn a_house_beside_the_street_stays_whole_until_it_hides_it() {
        assert!(in_town("street", -14.0, 5.0).is_empty());
    }

    /// Every floor of the district, a few places on each.
    fn places(district: &District) -> Vec<Footing> {
        let floors = district.map.surfaces().iter();
        let spots = floors.flat_map(|s| {
            let grid = s.boundary.grid(6.0);
            let points = if grid.is_empty() { vec![s.boundary.center()] } else { grid };
            points.into_iter().map(|p| Footing { surface: s.id, position: s.at(p) })
        });
        spots.collect()
    }

    /// Every state of every layout, with the framing it opens in.
    fn scenes() -> Vec<(District, Lens)> {
        let mut out = Vec::new();
        for layout in Layout::ALL {
            let lens = Views::of(layout).framings[0].lens();
            let mut district = District::of(layout);
            if district.stage().is_none() {
                out.push((district, lens));
                continue;
            }
            for stage in Stage::ALL {
                district.set_stage(stage);
                out.push((district.clone(), lens));
            }
        }
        out
    }

    fn world(district: &District) -> (&WalkMap, &Spaces, &Structure) {
        (&district.map, &district.spaces, &district.structure)
    }

    /// Parts held by the ground when only what stays in view can carry them.
    fn held(district: &District, seen: &Seen, masses: &Masses) -> Vec<bool> {
        let District { map, spaces, .. } = district;
        let (eye, offset) = (Vec3::ZERO, Vec3::ZERO);
        let (focus, settings) = (&seen.focus, VerdictSettings::default());
        let footing = district.spawn();
        let storeys = &Storeys::new();
        let scene = Scene {
            map,
            spaces,
            masses,
            focus,
            footing,
            eye,
            neutral: eye,
            offset,
            former: offset,
            tilt: 0.0,
            close: Closeup::default(),
            settings,
            storeys,
        };
        let assembly = &masses.assembly;
        let verdict = |i: usize| seen.verdicts.get(&assembly.parts()[i]).copied();
        let mut held: Vec<bool> =
            masses.masses.iter().map(|m| m.role == Role::Foundation).collect();
        let mut next: Vec<usize> = (0..held.len()).filter(|&i| held[i]).collect();
        while let Some(support) = next.pop() {
            for i in assembly.carried(support) {
                let bounds = masses.masses[i].bounds;
                let at = bounds.min.midpoint(bounds.max).xz();
                let top = verdict(support).map_or(f32::MAX, |v| scene.kept(v, at));
                if !held[i] && top > bounds.min.y + 0.02 {
                    held[i] = true;
                    next.push(i);
                }
            }
        }
        held
    }

    #[test]
    fn no_floor_in_use_gives_way_and_nothing_is_left_in_the_air() {
        for (district, lens) in scenes() {
            let masses = Masses::of(&district.structure, &district.program.envelopes);
            let whole = held(&district, &nothing(), &masses);
            for footing in places(&district) {
                let seen = look_through(lens, world(&district), &masses, footing, &nothing());
                let shown: Vec<_> = seen.focus.floors().collect();
                assert!(shown.contains(&footing.surface));
                let still = held(&district, &seen, &masses);
                for (i, id) in masses.assembly.parts().iter().enumerate() {
                    let part = district.structure.part(*id).unwrap();
                    let gone = seen.verdicts.contains_key(id);
                    let floor = part.surface.is_some_and(|s| shown.contains(&s));
                    assert!(!(gone && floor), "{} from {:?}", part.name, footing);
                    // Walkways are drawn whatever happens to the terrain around them.
                    let walkway = part.surface.is_some()
                        || masses.masses[masses.assembly.host(i)].surface.is_some();
                    let floating = whole[i] && !still[i] && !gone && !walkway;
                    assert!(!floating, "{} floats from {:?}", part.name, footing);
                }
            }
        }
    }

    #[test]
    fn decisions_settle_while_hesitating_anywhere() {
        for layout in Layout::ALL {
            let district = District::of(layout);
            let lens = Views::of(layout).framings[0].lens();
            let masses = Masses::of(&district.structure, &district.program.envelopes);
            let mut restless = Vec::new();
            for footing in places(&district) {
                let near = |dx: f32| {
                    let floor = district.map.surface(footing.surface).unwrap();
                    let p = footing.position.xz() + Vec2::splat(dx);
                    Footing { position: floor.at(p), ..footing }
                };
                let mut seen = look_through(lens, world(&district), &masses, footing, &nothing());
                seen = look_through(lens, world(&district), &masses, near(0.1), &seen);
                seen = look_through(lens, world(&district), &masses, footing, &seen);
                let there = look_through(lens, world(&district), &masses, near(0.1), &seen);
                let back = look_through(lens, world(&district), &masses, footing, &there);
                if back.verdicts != seen.verdicts {
                    restless.push(footing);
                }
            }
            assert!(restless.is_empty(), "{layout:?}: {restless:?}");
        }
    }

    #[test]
    fn a_decision_never_depends_on_the_order_of_the_parts() {
        let district = District::reference();
        let mut parts: Vec<Part> = district.structure.parts().cloned().collect();
        parts.reverse();
        let shuffled = Structure::new(parts).unwrap();
        let (a, b) = (
            Masses::of(&district.structure, &district.program.envelopes),
            Masses::of(&shuffled, &district.program.envelopes),
        );
        for footing in places(&district).into_iter().step_by(5) {
            let one = look(world(&district), &a, footing, &nothing());
            let site = (&district.map, &district.spaces, &shuffled);
            assert_eq!(one.verdicts, look(site, &b, footing, &nothing()).verdicts);
        }
    }

    #[test]
    fn a_large_hall_keeps_its_far_side_and_loses_the_buildings_in_front() {
        let district = District::reference();
        let masses = Masses::of(&district.structure, &district.program.envelopes);
        let floor = district.map.surface_named("upper-nave").unwrap();
        let footing = Footing { surface: floor.id, position: floor.at(Vec2::new(-21.0, -21.0)) };
        let seen = look(world(&district), &masses, footing, &nothing());
        let gives_way = |name: &str| seen.verdicts.contains_key(&PartId::from_name(name));
        for name in ["nave/roof/crown/2", "nave/pillar/3", "east-workshop/tank/0"] {
            assert!(gives_way(name), "{name}");
        }
        for name in ["nave/pillar/0", "nave/pillar/1", "nave/pillar/2", "nave/wall/north"] {
            assert!(!gives_way(name), "{name}");
        }
        // No sample of the hall is left behind a mass that could have given way.
        let eye = player_view(footing.position, Lens::P1, ORIGINAL).translation;
        let clear = seen.focus.patches[0].samples.iter().filter(|s| {
            let blocks = |p: &Part| {
                !seen.verdicts.contains_key(&p.id) && p.shape.meets_segment(s.at, eye, 0.0)
            };
            !district.structure.parts().any(blocks)
        });
        let share = clear.count() as f32 / seen.focus.patches[0].samples.len() as f32;
        assert!(share > 0.9, "{share}");
    }

    /// Attached buildings lean on one another at every storey. The one around the figure still
    /// opens, even though a walkway starts from its neighbour.
    #[test]
    fn a_building_opens_whatever_it_is_attached_to() {
        let district = District::of(Layout::Scale);
        let masses = Masses::of(&district.structure, &district.program.envelopes);
        let floor = district.map.surface_named("high/passage").unwrap();
        let footing = Footing { surface: floor.id, position: floor.center() };
        let seen = look_through(Lens::DISTANT, world(&district), &masses, footing, &nothing());
        let building = masses.building(PartId::from_name("gatehouse/beam/0")).unwrap();
        let above = |p: &&Part| p.shape.bounds().min.y > footing.position.y + 3.3;
        let own = district.structure.parts().filter(|p| masses.building(p.id) == Some(building));
        let left: Vec<_> = own
            .filter(above)
            .filter(|p| !seen.verdicts.contains_key(&p.id))
            .map(|p| &p.name)
            .collect();
        assert!(left.is_empty(), "{left:?}");
    }

    /// Whatever belongs to a building leaves the line between the camera and the body, at every
    /// distance. The local opening deals with the rest.
    #[test]
    fn no_building_is_left_in_front_of_the_figure() {
        let district = District::of(Layout::Scale);
        let masses = Masses::of(&district.structure, &district.program.envelopes);
        let mut left = Vec::new();
        for lens in [Lens::P1, Lens::DISTANT, Lens::REMOTE] {
            for footing in places(&district) {
                let seen = look_through(lens, world(&district), &masses, footing, &nothing());
                let eye = player_view(footing.position, lens, ORIGINAL).translation;
                let chest = footing.position + Vec3::Y;
                for p in district.structure.parts().filter(|p| masses.building(p.id).is_some()) {
                    let broad = matches!(p.role, Role::Volume | Role::Wall | Role::Slab);
                    // The grid of places also runs along the walls, where nobody fits.
                    let touches = p.shape.meets_segment(chest, chest, 0.35);
                    let stays = !seen.verdicts.contains_key(&p.id);
                    if broad && stays && !touches && p.shape.meets_segment(chest, eye, 0.0) {
                        left.push(format!("{} m: {} from {}", lens.distance, p.name, chest));
                    }
                }
            }
        }
        assert!(left.is_empty(), "{} {left:#?}", left.len());
    }
    /// The end of the walk: the street it started from shows again, far below.
    #[test]
    fn the_belvedere_looks_down_on_the_lower_street() {
        let district = District::of(Layout::Scale);
        let masses = Masses::of(&district.structure, &district.program.envelopes);
        let (_, name, at, _) =
            Views::of(Layout::Scale).places().find(|p| p.0 == "belvedere").unwrap();
        let floor = district.map.surface_named(name).unwrap();
        let street = district.map.surface_named("low/street").unwrap();
        for lens in [Lens::P1, Lens::DISTANT, Lens::REMOTE] {
            let footing = Footing { surface: floor.id, position: floor.at(at) };
            let seen = look_through(lens, world(&district), &masses, footing, &nothing());
            let view = player_view(footing.position, lens, ORIGINAL);
            let edge = (lens.field_of_view.to_radians() * 0.5).tan();
            let framed = |p: Vec3| {
                let local = view.rotation.inverse() * (p - view.translation);
                local.y.abs() < -local.z * edge && local.x.abs() < -local.z * edge * 16.0 / 9.0
            };
            let clear = |p: Vec3| {
                !district.structure.parts().any(|part| {
                    !seen.verdicts.contains_key(&part.id)
                        && part.shape.meets_segment(p + Vec3::Y * 0.1, view.translation, 0.0)
                })
            };
            let spots = street.boundary.grid(1.0).into_iter().map(|p| street.at(p));
            let area = spots.filter(|p| framed(*p) && clear(*p)).count();
            assert!(area >= 10, "{} m: {area} m² of the street", lens.distance);
        }
    }

    /// Demos name a rail after its floor. The engine finds it from the geometry alone.
    #[test]
    fn every_guardrail_belongs_to_the_floor_it_edges() {
        for district in Layout::ALL.map(District::of) {
            let masses = Masses::of(&district.structure, &district.program.envelopes);
            let name = |i: usize| {
                let part = district.structure.part(masses.assembly.parts()[i]).unwrap();
                part.name.clone()
            };
            let count = 0..masses.masses.len();
            let rails: Vec<usize> = count.filter(|&i| name(i).starts_with("edging/")).collect();
            assert!(rails.len() > 100);
            let floors = |i: usize| -> Vec<String> {
                masses.masses[i].edges.iter().map(|&floor| name(floor)).collect()
            };
            let own = |i: usize| {
                let rail = name(i);
                let surface = rail.strip_prefix("edging/")?.rsplitn(4, '/').nth(3)?;
                Some(format!("plate/{surface}"))
            };
            // Two floors may share a post. A rail between two posts has one floor.
            let right = |i: usize| {
                let floors = floors(i);
                let post = ["post", "end"].iter().any(|piece| name(i).ends_with(piece));
                own(i).is_some_and(|own| floors.contains(&own)) && (post || floors.len() == 1)
            };
            let wrong: Vec<usize> = rails.iter().copied().filter(|&i| !right(i)).collect();
            let first: Vec<_> = wrong.iter().take(9).map(|&i| (name(i), floors(i))).collect();
            assert!(wrong.is_empty(), "{} of {}: {first:#?}", wrong.len(), rails.len());
        }
    }

    /// Two halves of a house whose floors do not line up. Nothing says how high a storey is.
    #[test]
    fn a_storey_is_read_from_the_slabs_and_changes_near_its_floor() {
        let slab = |name: &str, x: [f32; 2], top: f32| {
            part(name, Role::Slab, [x[0], top - 0.3, 0.0], [x[1], top, 10.0])
        };
        let post = |name: &str, x: f32, top: f32| {
            part(name, Role::Wall, [x, -0.5, 0.0], [x + 0.3, top, 10.0])
        };
        let structure = Structure::new([
            part("bed", Role::Foundation, [-30.0, -3.0, -30.0], [40.0, -0.5, 40.0]),
            slab("low/ground", [0.0, 10.0], 0.0),
            slab("low/first", [0.0, 10.0], 3.1),
            slab("low/second", [0.0, 10.0], 7.7),
            post("low/wall", 0.0, 7.4),
            slab("high/ground", [10.0, 20.0], 1.4),
            slab("high/first", [10.0, 20.0], 6.0),
            post("high/wall", 19.7, 5.7),
        ])
        .unwrap();
        let envelope = |name: &str, x: [f32; 2]| Envelope {
            name: name.into(),
            tiers: vec![Tier {
                outline: ConvexPolygon::rect(Vec2::new(x[0], 0.0), Vec2::new(x[1], 10.0)),
                base: -0.5,
                top: 12.0,
            }],
        };
        let buildings = [envelope("low", [0.0, 10.0]), envelope("high", [10.0, 20.0])];
        let masses = Masses::of(&structure, &buildings);
        let floor = |x: f32, y: f32, previous: &Verdicts| {
            let storeys = masses.storeys(Vec3::new(x, y, 5.0), previous);
            assert_eq!(storeys.len(), 1);
            storeys.into_values().next().unwrap().floor
        };
        let none = Verdicts::new();
        assert_eq!(
            [0.0, 2.5, 2.7, 3.1, 7.1].map(|y| floor(5.0, y, &none)),
            [0.0, 0.0, 3.1, 3.1, 3.1]
        );
        assert!(floor(15.0, 5.4, &none) < 1.5 && floor(15.0, 5.6, &none) > 5.9);
        // On the way down the storey stays a little longer than it waited on the way up.
        let gone = |name: &str| {
            let verdict = Verdict { treatment: Treatment::Hidden, reason: Reason::Overhead };
            Verdicts::from([(PartId::from_name(name), verdict)])
        };
        assert_eq!(floor(5.0, 2.45, &gone("low/first")), 0.0);
        assert_eq!(floor(5.0, 2.45, &gone("low/second")), 3.1);
        assert_eq!(floor(5.0, 2.2, &gone("low/second")), 0.0);
    }
}
