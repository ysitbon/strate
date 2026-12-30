//! How high the walls between rooms and around stairs stay, and the height that other cuts share.
//!
//! These walls end at one low height above their floor. The project owner chose it after playing
//! three policies, and the two others stay for comparison. [`InteriorWalls::settle`] says where
//! such a wall ends for good. [`InteriorWalls::common_height`] gives facades, corners and
//! buildings in front the same height. Neither the place of the figure nor how much of it they hide
//! changes that, on a stair as anywhere else.
//! One wall has two states: between two flights in a hall, it is whole behind the flight in use.
//! What a wall is comes from [`crate::interior`].

use bevy::prelude::*;

use crate::interior::{Divider, Partition};
use crate::schedule::Phase;
use crate::verdict::VerdictSettings;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Policy {
    /// Walls that hide the room in use or the next steps are lowered.
    Dynamic,
    /// Walls end at the cut of their storey, wherever the figure is.
    Fixed,
    /// The same at a chosen height above their own floor.
    #[default]
    FixedLow,
}

impl Policy {
    pub const ALL: [Self; 3] = [Self::Dynamic, Self::Fixed, Self::FixedLow];

    pub fn name(self) -> &'static str {
        match self {
            Self::Dynamic => "dynamic",
            Self::Fixed => "fixed",
            Self::FixedLow => "fixed-low",
        }
    }

    pub fn named(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|policy| policy.name() == name)
    }

    /// Order of the comparison key.
    fn next(self) -> Self {
        match self {
            Self::Dynamic => Self::Fixed,
            Self::Fixed => Self::FixedLow,
            Self::FixedLow => Self::Dynamic,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct InteriorWalls {
    pub policy: Policy,
    /// Height above their own floor for [`Policy::FixedLow`], in meters.
    pub low: f32,
}

impl Default for InteriorWalls {
    fn default() -> Self {
        Self { policy: Policy::default(), low: 1.8 }
    }
}

impl InteriorWalls {
    /// Elevation where a wall ends for good, below the cut of its storey. `None` leaves it to the
    /// rules that follow the figure.
    pub fn settle(&self, wall: Partition, cut: f32) -> Option<f32> {
        // The walls of a high hall make its volume, and the outer ones open the building. The walls
        // of a stair stay where the others do. At the cut of a storey they would hide its flights,
        // so `Fixed` lowers them flight by flight.
        let settled = match wall.divider {
            Divider::Rooms | Divider::Void => true,
            Divider::Stair => self.policy == Policy::FixedLow,
            Divider::Hall | Divider::Outside => false,
        };
        settled.then(|| self.height(wall, cut)).flatten()
    }

    /// Height above its own floor that whatever is cut shares with the ordinary walls. The two
    /// policies kept for comparison leave each kind of part at a height of its own.
    pub fn common_height(&self) -> Option<f32> {
        (self.policy == Policy::FixedLow).then_some(self.low)
    }

    /// Where the ordinary walls on the same floor end. The pieces of a long wall beside a stair
    /// come no higher, so that the wall ends in one line while nothing lowers them.
    pub fn height(&self, wall: Partition, cut: f32) -> Option<f32> {
        match self.policy {
            Policy::Dynamic => None,
            Policy::Fixed => Some(cut),
            Policy::FixedLow => Some(cut.min(wall.floor + self.low)),
        }
    }
}

impl std::fmt::Display for InteriorWalls {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self.policy {
            Policy::FixedLow => write!(f, "{} at {:.2} m", self.policy.name(), self.low),
            policy => f.write_str(policy.name()),
        }
    }
}

pub fn plugin(app: &mut App) {
    app.add_systems(Update, switch.in_set(Phase::Edit));
}

fn switch(keys: Res<ButtonInput<KeyCode>>, mut rules: ResMut<VerdictSettings>) {
    if keys.just_pressed(KeyCode::KeyI) {
        rules.walls.policy = rules.walls.policy.next();
    }
}
