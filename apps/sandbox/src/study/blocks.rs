//! What may leave the view as one thing: a building, one of its wings, or a deck.
//!
//! A building is a declared one, or everything that one owner built. A deck is one walkway with
//! its rails. Ground is neither: it never leaves.

use std::collections::{BTreeMap, BTreeSet};

use bevy::prelude::*;
use strate_core::id::{GroupId, SpaceId, SurfaceId};
use strate_core::structure::{Part, Role};
use strate_core::surface::{Surface, WalkMap};

use crate::occlusion::{Bulk, bulk};
use crate::verdict::Masses;

/// A walkway thicker than this is ground with a paving, in meters.
const DECK: f32 = 1.2;
/// Parts that reach this much higher than a level do not stay below it, in meters.
const LEVEL: f32 = 0.05;

/// Two flights closer than this to both sides of a part have it between them, in meters.
const ALONGSIDE: f32 = 0.4;
/// Length over which a flight has to run along the part, in meters.
const SHARED: f32 = 1.5;
/// Flights, landings and turns between two flights around one core: first, turn, second, half,
/// third.
const TURNS: u32 = 4;
/// Anything wider is a building with a stair on each side, in meters.
const DIVIDER: f32 = 4.5;

/// Position in the list of blocks. Stable as long as the structure is.
pub type BlockId = usize;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Building,
    /// A walkway that one can see under.
    Deck,
}

#[derive(Clone, Debug)]
pub struct Block {
    pub name: String,
    pub kind: Kind,
    /// Numbers of its parts in the assembly.
    pub parts: Vec<usize>,
}

/// Why a block that should leave stays.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Obstacle {
    /// The floor in use, or the next one, is a part of it.
    Floor,
    /// That floor rests on it.
    Support,
    /// Another building rests on it.
    Building,
}

/// The blocks of a world. Built with [`Masses`], and as rarely.
#[derive(Resource, Clone, Debug, Default)]
pub struct Blocks {
    blocks: Vec<Block>,
    /// Block of each part, seen from the street.
    of: Vec<Option<BlockId>>,
    /// Wing of each part, for a building with several.
    wings: Vec<Option<BlockId>>,
    /// Whether a part can hide anything worth seeing.
    hides: Vec<bool>,
    /// Everything that stands in front of a point, down to a window pane. Rails are left out.
    shields: Vec<bool>,
    rooms: BTreeMap<SurfaceId, SpaceId>,
    /// Parts of each walkway.
    floors: BTreeMap<SurfaceId, Vec<usize>>,
    /// The same with its rails, and whatever else is fixed to it.
    furnished: BTreeMap<SurfaceId, Vec<usize>>,
    /// A floor and its rails, without the walls along it.
    railed: BTreeMap<SurfaceId, Vec<usize>>,
    /// What stands between two flights of stairs, with both of them.
    dividers: BTreeMap<usize, BTreeSet<SurfaceId>>,
}

/// What a block is made from, in the order of the list.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Key {
    Declared(usize),
    Owner(GroupId),
    Deck(usize),
    Wing(usize),
}

impl Blocks {
    /// `ground` lists the owners that are no building. `rooms` are the floors inside one.
    pub fn of(
        masses: &Masses,
        map: &WalkMap,
        ground: impl IntoIterator<Item = GroupId>,
        rooms: BTreeMap<SurfaceId, SpaceId>,
    ) -> Self {
        let ground: BTreeSet<GroupId> = ground.into_iter().collect();
        let assembly = &masses.assembly;
        let parts: Vec<&Part> = masses.structure.parts().collect();
        // An owner of floors only is no building either.
        let walkways: BTreeSet<GroupId> =
            parts.iter().filter(|p| p.surface.is_some()).map(|p| p.group).collect();
        let indoors = |i: usize| parts[i].surface.is_some_and(|floor| rooms.contains_key(&floor));
        let own = |i: usize| -> Option<Key> {
            let part = parts[i];
            if part.surface.is_some() {
                let building = masses.building_at(i).filter(|_| indoors(i)).map(Key::Declared);
                let thin = part.shape.bounds();
                let paving = part.shape.half.y * 2.0 <= DECK && thin.max.y > thin.min.y;
                return building.or(paving.then_some(Key::Deck(i)));
            }
            if let Some(building) = masses.building_at(i) {
                return Some(Key::Declared(building));
            }
            let built = !ground.contains(&part.group) && !walkways.contains(&part.group);
            built.then_some(Key::Owner(part.group))
        };
        let key = |i: usize| {
            if let Some(&floor) = masses.floors_edged(i).first() {
                return own(floor);
            }
            let host = assembly.host(i);
            let host = masses.floors_edged(host).first().copied().unwrap_or(host);
            own(host)
        };
        let keys: Vec<Option<Key>> = (0..parts.len()).map(key).collect();
        let wing = |i: usize| {
            let host = masses.floors_edged(i).first().copied().unwrap_or_else(|| assembly.host(i));
            let wing = masses.wing_at(i).or_else(|| masses.wing_at(host));
            wing.filter(|_| matches!(keys[i], Some(Key::Declared(_)))).map(Key::Wing)
        };
        let halls: Vec<Option<Key>> = (0..parts.len()).map(wing).collect();
        let mut members: BTreeMap<Key, Vec<usize>> = BTreeMap::new();
        for (i, key) in keys.iter().enumerate().chain(halls.iter().enumerate()) {
            if let Some(key) = key {
                members.entry(*key).or_default().push(i);
            }
        }
        let numbers: BTreeMap<Key, BlockId> = members.keys().copied().zip(0..).collect();
        let name = |key: Key, members: &[usize]| match key {
            Key::Declared(building) => masses.name_of(building).to_owned(),
            Key::Wing(wing) => {
                let building = members.iter().find_map(|&i| masses.building_at(i));
                format!("{} wing {wing}", building.map_or("", |b| masses.name_of(b)))
            }
            // An owner has no name of its own: the first words of its parts say it.
            Key::Owner(_) => common(members.iter().map(|&i| parts[i].name.as_str())),
            Key::Deck(i) => {
                let floor = parts[i].surface.and_then(|id| map.surface(id));
                floor.map_or_else(|| parts[i].name.clone(), |floor| floor.name.clone())
            }
        };
        let kind = |key: Key| if matches!(key, Key::Deck(_)) { Kind::Deck } else { Kind::Building };
        let number = |keys: &[Option<Key>]| keys.iter().map(|k| Some(numbers[&(*k)?])).collect();
        let hides = |(i, part): (usize, &&Part)| {
            let host = assembly.host(i) == i;
            host && part.role != Role::Trim && bulk(&part.shape) == Bulk::Massive
        };
        let mut floors: BTreeMap<SurfaceId, Vec<usize>> = BTreeMap::new();
        for (i, floor) in parts.iter().enumerate().filter_map(|(i, p)| Some((i, p.surface?))) {
            floors.entry(floor).or_default().push(i);
        }
        let mut furnished = floors.clone();
        for i in 0..parts.len() {
            let host = assembly.host(i);
            let edged = masses.floors_edged(i).iter().chain(masses.floors_edged(host));
            let fixed = edged.copied().chain((host != i).then_some(host));
            let to: BTreeSet<SurfaceId> = fixed.filter_map(|f| parts[f].surface).collect();
            for floor in to {
                furnished.entry(floor).or_default().push(i);
            }
        }
        let hides: Vec<bool> = parts.iter().enumerate().map(hides).collect();
        let mut shields = vec![true; parts.len()];
        let fixed = furnished.values().flatten().filter(|i| parts[**i].surface.is_none());
        fixed.for_each(|i| shields[*i] = hides[*i]);
        let mut railed = furnished.clone();
        for edge in railed.values_mut() {
            edge.retain(|i| parts[*i].surface.is_some() || !shields[*i]);
        }
        Self {
            of: number(&keys),
            wings: number(&halls),
            hides,
            shields,
            blocks: members
                .into_iter()
                .map(|(key, parts)| Block { name: name(key, &parts), kind: kind(key), parts })
                .collect(),
            rooms,
            floors,
            furnished,
            railed,
            dividers: dividers(masses, map),
        }
    }

    pub fn get(&self, id: BlockId) -> &Block {
        &self.blocks[id]
    }

    /// Room that a floor belongs to. Nothing in a street, covered or not.
    pub fn room(&self, floor: SurfaceId) -> Option<SpaceId> {
        self.rooms.get(&floor).copied()
    }

    /// Parts that carry a walkway on top.
    pub fn floor(&self, floor: SurfaceId) -> &[usize] {
        self.floors.get(&floor).map_or(&[], Vec::as_slice)
    }

    /// The same with its rails and what is fixed to it.
    pub fn furnished(&self, floor: SurfaceId) -> &[usize] {
        self.furnished.get(&floor).map_or(&[], Vec::as_slice)
    }

    /// Ledges and pilasters on a wall, those that also touch another wall included.
    pub fn ornaments<'a>(
        &self,
        masses: &'a Masses,
        wall: usize,
    ) -> impl Iterator<Item = usize> + 'a {
        let (assembly, structure) = (&masses.assembly, &masses.structure);
        let part = move |i: usize| structure.part(assembly.parts()[i]);
        let own = part(wall).map(|p| p.group);
        let on =
            move |i: &usize| part(*i).is_some_and(|p| p.role == Role::Trim && Some(p.group) == own);
        assembly.details(wall).chain(assembly.carried(wall).filter(on))
    }

    /// A floor and its rails or low parapets. A retaining wall or a facade along it is no rail.
    pub fn railed(&self, floor: SurfaceId) -> &[usize] {
        self.railed.get(&floor).map_or(&[], Vec::as_slice)
    }

    /// Walls, or what is left of a chimney, that stand between two flights when one of them is
    /// listed. They tell where the stair turns.
    pub fn dividers(&self, floors: impl IntoIterator<Item = SurfaceId>) -> BTreeSet<usize> {
        let floors: BTreeSet<SurfaceId> = floors.into_iter().collect();
        let beside = self.dividers.iter().filter(|(_, flights)| !flights.is_disjoint(&floors));
        beside.map(|(part, _)| *part).collect()
    }

    pub fn hides(&self, part: usize) -> bool {
        self.hides[part]
    }

    /// Whether the cone counts a part that is in the way. A building is judged by its masses, but
    /// what closes its windows is as opaque as its walls. A rail is never an obstacle.
    pub fn shields(&self, part: usize) -> bool {
        self.shields[part]
    }

    /// Block of a part. From inside a building, each of its wings counts as one.
    pub fn of_part(&self, part: usize, inside: Option<BlockId>) -> Option<BlockId> {
        let block = self.of[part];
        if block.is_some() && block == inside { self.wings[part].or(block) } else { block }
    }

    /// The block seen from the street that a part belongs to.
    pub fn building(&self, part: usize) -> Option<BlockId> {
        self.of[part]
    }

    /// The parts that leave with a block: everything that reaches above `level`, with what is
    /// fixed to it and what would float without it. What ends below that level stays. It hides
    /// nothing higher up, and it may be the street under a bridge.
    ///
    /// `kept` lists the parts that nothing may take away or leave without support.
    pub fn leaving(
        &self,
        masses: &Masses,
        id: BlockId,
        level: f32,
        kept: &BTreeSet<usize>,
    ) -> Result<Vec<usize>, Obstacle> {
        let assembly = &masses.assembly;
        let ids = assembly.parts();
        let top = |i: usize| {
            let part = masses.structure.part(ids[i]).expect("numbered from this structure");
            part.shape.bounds().max.y
        };
        let mut gone = vec![false; ids.len()];
        let own = self.blocks[id].parts.iter().copied();
        let mut leaving: Vec<usize> = Vec::new();
        for i in own.filter(|&i| top(assembly.host(i)) > level + LEVEL) {
            if !gone[i] {
                gone[i] = true;
                leaving.push(i);
            }
        }
        for n in 0..leaving.len() {
            for detail in assembly.details(leaving[n]).filter(|d| !kept.contains(d)) {
                if !gone[detail] {
                    gone[detail] = true;
                    leaving.push(detail);
                }
            }
        }
        if leaving.iter().any(|i| kept.contains(i)) {
            return Err(Obstacle::Floor);
        }
        let floating = assembly.left_floating(&leaving, |support, _| !gone[support]);
        for i in floating {
            if kept.contains(&i) {
                return Err(Obstacle::Support);
            }
            let other = self.of[i].filter(|&other| other != id && self.of[i] != Some(id));
            let wing = self.wings[i] == Some(id) || self.blocks[id].parts.contains(&i);
            if !wing && other.is_some_and(|other| self.blocks[other].kind == Kind::Building) {
                return Err(Obstacle::Building);
            }
            leaving.push(i);
        }
        leaving.sort_unstable();
        Ok(leaving)
    }

    /// Posts, beams and brackets that carry the given parts, directly or not.
    pub fn carriers(&self, masses: &Masses, of: &BTreeSet<usize>) -> BTreeSet<usize> {
        let role = |i: usize| {
            let part = masses.structure.part(masses.assembly.parts()[i]);
            part.map_or(Role::Volume, |p| p.role)
        };
        let frame = [Role::Column, Role::Beam, Role::Bracket, Role::Foundation];
        let mut found = BTreeSet::new();
        let mut next: Vec<usize> = of.iter().copied().collect();
        while let Some(i) = next.pop() {
            for support in masses.assembly.supports(i) {
                if frame.contains(&role(support)) && found.insert(support) {
                    next.push(support);
                }
            }
        }
        found
    }
}

/// Whether two flights belong to one stair: a few landings and turns away from each other. A
/// street that climbs on one side of a house and a stair on the other do not.
fn is_one_stair(map: &WalkMap, a: SurfaceId, b: SurfaceId) -> bool {
    let (mut seen, mut edge) = (BTreeSet::from([a]), vec![a]);
    for _ in 0..TURNS {
        let next = edge.iter().flat_map(|id| map.exits(*id).map(|p| p.other(*id)));
        let next: BTreeSet<SurfaceId> = next.filter(|id| !seen.contains(id)).collect();
        seen.extend(&next);
        edge = next.into_iter().collect();
    }
    seen.contains(&b)
}

/// Every part with the flights of one stair along two opposite sides.
fn dividers(masses: &Masses, map: &WalkMap) -> BTreeMap<usize, BTreeSet<SurfaceId>> {
    let mut found = BTreeMap::new();
    let flights: Vec<_> = map.surfaces().iter().filter(|s| !s.is_flat()).collect();
    for (i, part) in masses.structure.parts().enumerate() {
        let solid = matches!(part.role, Role::Volume | Role::Wall | Role::Column);
        if !solid || part.surface.is_some() || !part.shape.is_upright() {
            continue;
        }
        let Some(outline) = part.shape.footprint() else { continue };
        let (bounds, center) = (part.shape.bounds(), outline.center());
        let [x, _, z] = part.shape.axes();
        let [wide, _, deep] = part.shape.half.to_array();
        for (axis, along, half, length) in [(x, z, wide, deep), (z, x, deep, wide)] {
            let [axis, along] = [axis, along].map(|v| Vec2::new(v.x, v.z));
            if half * 2.0 > DIVIDER {
                continue;
            }
            let beside = |sign: f32| -> Vec<SurfaceId> {
                let along = |s: &&&Surface| {
                    let run = s.boundary.points().iter().map(|p| (*p - center).dot(along));
                    let [from, to] =
                        [run.clone().fold(f32::MAX, f32::min), run.fold(f32::MIN, f32::max)];
                    let (low, high) = s.elevation_range();
                    let off = (s.boundary.center() - center).dot(axis) * sign;
                    off > half
                        && to.min(length) - from.max(-length) > SHARED
                        && high > bounds.min.y
                        && low < bounds.max.y
                        && s.boundary.gap(&outline) < ALONGSIDE
                };
                flights.iter().filter(along).map(|s| s.id).collect()
            };
            let others = beside(-1.0);
            for a in beside(1.0) {
                for b in others.iter().filter(|b| is_one_stair(map, a, **b)) {
                    let both: &mut BTreeSet<SurfaceId> = found.entry(i).or_default();
                    both.extend([a, *b]);
                }
            }
        }
    }
    found
}

/// The path that all names start with.
fn common<'a>(mut names: impl Iterator<Item = &'a str>) -> String {
    let first = names.next().unwrap_or_default();
    let shared = names.fold(first, |shared, name| {
        let same = shared.bytes().zip(name.bytes()).take_while(|(a, b)| a == b).count();
        &shared[..same]
    });
    let whole = shared.rfind('/').map_or(shared, |end| &shared[..end]);
    if whole.is_empty() { first.to_owned() } else { whole.to_owned() }
}
