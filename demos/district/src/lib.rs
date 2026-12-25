//! Docks of the Absent: a hand-authored district built on `strate-core`.
//!
//! This crate owns every place name, coordinate, and local rule. It has no renderer.

mod district;
mod docks;
mod rails;
mod site;
mod ways;

pub use district::{BODY, CLEARANCE, District, GROUND, Landmark};
pub use ways::step_count;
