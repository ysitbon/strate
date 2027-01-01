//! Docks of the Absent: a hand-authored district built on `strate-core`.
//!
//! This crate owns every place name, coordinate, and local rule. It has no renderer.

mod district;
mod docks;
mod foundry;
mod ground;
mod layout;
mod massing;
mod program;
mod rails;
mod relief;
mod scale;
mod setting;
mod site;
mod spaces;
mod storeys;
mod three_thresholds;
mod ways;

pub use district::{BODY, CLEARANCE, District, GROUND, Landmark, Stage, UPPER_ASCENT};
pub use foundry::GROUPS as FOUNDRY_GROUPS;
pub use layout::{Layout, Place};
pub use program::{PRIVATE, PUBLIC, Program, STAIRS};
pub use relief::OWNERS as RELIEF_OWNERS;
pub use scale::OWNERS as SCALE_OWNERS;
pub use storeys::{CUT, Storey, stands_in};
pub use ways::Steps;
