//! A section of a denser district, at human scale.
//!
//! A lower street runs between attached houses toward an industrial hall. A residential block
//! leads up through its own stairs, past a courtyard, to a second street laid on an old viaduct
//! and on the roofs of the row across the way.

mod court;
mod draft;
mod houses;
mod infill;
mod residence;
mod section;
mod skyline;
mod spaces;
mod streets;
mod works;

pub use section::{CLOSABLE, OWNERS, PLACES, build};
