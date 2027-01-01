//! The camera treatments compared by ADR-0004, next to the hybrid view that they may replace.
//!
//! All of them share one policy. `blocks` says what may leave as one thing. `sightlines` measures
//! what hides the figure and the ground it can walk on, from the unmodified geometry. `watch` turns
//! these measures into steady decisions. `section` opens the room in use. `table` carries the
//! result out, and `system` runs it all once per frame.
//!
//! The treatments only differ in what they do with a building close to the figure that hides both
//! the figure and its route: see [`Treatment`].

mod blocks;
mod controls;
mod radial;
mod report;
mod section;
mod sightlines;
mod system;
mod table;
#[cfg(test)]
mod trials;
mod watch;

pub use blocks::Blocks;
pub use controls::{Label, label_plugin};
#[cfg(test)]
pub use radial::{ABOVE, IN_FRONT, TORSO};
pub use radial::{Radial, Variant};
pub use report::{HEADER, line};
pub use system::{Study, StudySettings, plugin};
pub use watch::Treatment;
