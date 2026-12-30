//! How high the ordinary walls between rooms stay, and the height that other cuts share with them.
//!
//! These walls end at one low height above their floor. The project owner chose it after playing
//! three policies, and the two others stay for comparison. [`InteriorWalls::settle`] says where
//! such a wall ends for good. [`InteriorWalls::common_height`] gives facades, corners and
//! buildings in front the same height. How much of the figure they hide never changes it: only a
//! wall that would still hide the stair in use ends lower.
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
        // A stair needs its walls lowered flight by flight. The walls of a high hall hide too much
        // at the height of its cut, and the outer ones open the building.
        if !matches!(wall.divider, Divider::Rooms | Divider::Void) {
            return None;
        }
        self.height(wall, cut)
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
