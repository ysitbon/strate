//! What may leave the view as one thing: a building, one of its wings, or a deck.
//!
//! A building is a declared one, or everything that one owner built. A deck is one walkway with
//! its rails. Ground is neither: it never leaves.

use std::collections::{BTreeMap, BTreeSet};

use bevy::prelude::*;
use strate_core::id::{GroupId, SpaceId, SurfaceId};
use strate_core::structure::{Part, Role};
use strate_core::surface::WalkMap;

use crate::occlusion::{Bulk, bulk};
use crate::verdict::Masses;

/// A walkway thicker than this is ground with a paving, in meters.
const DECK: f32 = 1.2;
/// Parts that reach this much higher than a level do not stay below it, in meters.
const LEVEL: f32 = 0.05;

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
    rooms: BTreeMap<SurfaceId, SpaceId>,
    /// Parts of each walkway.
    floors: BTreeMap<SurfaceId, Vec<usize>>,
    /// The same with its rails, and whatever else is fixed to it.
    furnished: BTreeMap<SurfaceId, Vec<usize>>,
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
        Self {
            of: number(&keys),
            wings: number(&halls),
            hides: parts.iter().enumerate().map(hides).collect(),
            blocks: members
                .into_iter()
                .map(|(key, parts)| Block { name: name(key, &parts), kind: kind(key), parts })
                .collect(),
            rooms,
            floors,
            furnished,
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

    pub fn hides(&self, part: usize) -> bool {
        self.hides[part]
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
