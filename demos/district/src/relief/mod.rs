//! Streets behind the courtyard of the scale section, laid on relief.
//!
//! An old shaft, the Sink, drains the quarter. Streets run down to it, turn around it, and come
//! back over themselves on a roof. `streets` holds the walk and the reasons for its turns. The
//! other modules hold what stands around it.

mod levels;
mod north;
mod section;
mod sink;
mod skyline;
mod south;
mod spaces;
mod streets;
mod viaduct;
mod west;

pub use section::{CLOSABLE, OWNERS, PLACES, build};
