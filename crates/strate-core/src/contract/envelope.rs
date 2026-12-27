//! What a building claims: the volume it may fill, and the parts of it kept for later.

use glam::Vec2;

use crate::geometry::ConvexPolygon;
use crate::id::GroupId;

/// A stretch of a building with one outline. Setbacks and irregular plans use several.
#[derive(Clone, Debug, PartialEq)]
pub struct Tier {
    pub outline: ConvexPolygon,
    pub base: f32,
    pub top: f32,
}

/// The volume of a building. Tiers that share an elevation do not overlap in plan.
#[derive(Clone, Debug, PartialEq)]
pub struct Envelope {
    /// Also the owner of the parts that belong to it.
    pub name: String,
    pub tiers: Vec<Tier>,
}

impl Envelope {
    #[must_use]
    pub fn owner(&self) -> GroupId {
        GroupId::from_name(&self.name)
    }

    /// Outlines of the building at an elevation.
    pub fn plan_at(&self, y: f32) -> impl Iterator<Item = &ConvexPolygon> + '_ {
        self.tiers.iter().filter(move |t| t.base <= y && y < t.top).map(|t| &t.outline)
    }

    #[must_use]
    pub fn holds(&self, p: Vec2, y: f32, margin: f32) -> bool {
        let near = |t: &&Tier| t.base - margin <= y && y <= t.top + margin;
        self.tiers.iter().filter(near).any(|t| t.outline.distance(p) <= margin)
    }
}

/// Why a volume is kept.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Purpose {
    /// Rooms that nobody can enter yet.
    Interior,
    /// Stairs, lifts, or ducts that run through several storeys.
    Shaft,
    /// Has to stay empty: a light well, a street below a bridge, a connection to come.
    Void,
}

/// Something that belongs in a shaft or a void.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Occupant {
    /// A walkable surface by its name, with the plate under it.
    Walkway(String),
    /// A part by its name, such as the wall between two flights or a beam allowed to cross.
    Part(String),
}

/// A volume set apart inside or beside a building. It is no playable room.
#[derive(Clone, Debug, PartialEq)]
pub struct Reserve {
    pub name: String,
    /// Envelope that contains it. A void outside every building has none.
    pub owner: Option<String>,
    pub purpose: Purpose,
    pub outline: ConvexPolygon,
    /// Finished floor of an interior, lowest point of a shaft or a void.
    pub base: f32,
    /// Clear height that it promises.
    pub height: f32,
    /// The only things that may stand in a shaft or a void. An interior admits nothing.
    pub admits: Vec<Occupant>,
}

impl Reserve {
    #[must_use]
    pub fn top(&self) -> f32 {
        self.base + self.height
    }
}
