//! Docks of the Absent: a hand-authored district built on `strate-core`.
//!
//! This crate owns every place name, coordinate, and local rule. It has no renderer.

mod district;
mod docks;
mod foundry;
mod massing;
mod rails;
mod site;
mod spaces;
mod three_thresholds;
mod ways;

pub use district::{BODY, CLEARANCE, District, GROUND, Landmark, Stage, UPPER_ASCENT};
pub use foundry::GROUPS as FOUNDRY_GROUPS;
pub use ways::step_count;
