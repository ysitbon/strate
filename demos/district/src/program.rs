//! What the buildings of a layout claim, keep for later, and open onto.
//!
//! Declared next to the parts that carry it out, and checked against them.

use strate_core::contract::{Entrance, Envelope, Reserve, StairRule, Window};
use strate_core::tolerance::JOINT_TOLERANCE;

use crate::rails::POST;

/// A public way has to be this wide and this high, everything counted.
pub const PUBLIC: strate_core::contract::Doorway =
    strate_core::contract::Doorway { width: 2.2, height: 2.6 };

/// The door of a room or a shop.
pub const PRIVATE: strate_core::contract::Doorway =
    strate_core::contract::Doorway { width: 1.0, height: 2.2 };

/// What counts as a comfortable stair here. The reference flight rises 1.70 m in ten risers.
pub const STAIRS: StairRule = StairRule {
    gradient: 0.3,
    riser: 0.171,
    tread: 0.28,
    headroom: 2.6,
    landing: 2.2,
    step: 0.35,
    // Half a rail post, and a joint.
    edging: POST * 0.5 + JOINT_TOLERANCE,
};

#[derive(Clone, Debug, Default)]
pub struct Program {
    pub envelopes: Vec<Envelope>,
    pub reserves: Vec<Reserve>,
    pub entrances: Vec<Entrance>,
    pub windows: Vec<Window>,
}
