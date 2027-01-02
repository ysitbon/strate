//! The camera treatments compared by ADR-0004, next to the hybrid view that they may replace.
//!
//! All of them share one policy. `blocks` says what may leave as one thing. `sightlines` measures
//! what hides the figure and the ground it can walk on, from the unmodified geometry. `watch` turns
//! these measures into steady decisions. `section` opens the room in use. `table` carries the
//! result out, and `system` runs it all once per frame.
//!
//! Treatment A removes what is in the way. Treatment B removes nothing. `blockers` finds the parts
//! on the way from the camera to the figure and its next steps, and `cone` says where they open.

#[cfg(test)]
mod audit;
mod blockers;
mod blocks;
mod cone;
mod controls;
#[cfg(test)]
mod legibility;
mod report;
mod section;
mod sightlines;
mod system;
mod table;
#[cfg(test)]
mod trials;
mod watch;

pub use blockers::Width;
pub use blocks::Blocks;
pub use cone::Cone;
pub use cone::TIGHT as TIGHT_CONE;
#[cfg(test)]
pub use cone::{ABOVE, IN_FRONT, TORSO};
pub use controls::{Label, label_plugin};
pub use report::{HEADER, line};
pub use system::{Study, StudySettings, plugin};
pub use watch::Treatment;
