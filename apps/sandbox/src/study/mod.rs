//! The camera treatments compared by ADR-0004, next to the hybrid view that they may replace.
//!
//! All of them share one policy. `blocks` says what may leave as one thing. `sightlines` measures
//! what hides the figure and the ground it can walk on, from the unmodified geometry. `watch` turns
//! these measures into steady decisions. `section` opens the room in use. `table` carries the
//! result out, and `system` runs it all once per frame.
//!
//! Treatment A removes what is in the way. Treatment B, in `cone`, removes nothing: it opens
//! everything between the camera and the figure, except the floors that `floors` keeps.

mod blocks;
mod cone;
mod controls;
mod floors;
mod report;
mod section;
mod sightlines;
mod system;
mod table;
#[cfg(test)]
mod trials;
mod watch;

pub use blocks::Blocks;
pub use cone::Cone;
#[cfg(test)]
pub use cone::{ABOVE, IN_FRONT, TORSO};
pub use controls::{Label, label_plugin};
pub use report::{HEADER, line};
pub use system::{Study, StudySettings, plugin};
pub use watch::Treatment;
