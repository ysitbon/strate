//! Whether a building holds what it promises, measured from its actual solids and floors.
//!
//! These are the checks S1, S2, S3, and S6 of ADR-0002. Every requirement is an argument: a
//! world decides how wide a door is and what a storey is for. Nothing here changes the model,
//! and nothing knows about a camera.

mod account;
mod capacity;
mod clearance;
mod continuity;
mod envelope;
mod opening;
mod stairs;

pub use account::{Account, account};
pub use capacity::{Capacity, Misfit, measure, misfits};
pub use clearance::{Above, above, headroom};
pub use continuity::{Drift, Overhang, drifts, overhangs};
pub use envelope::{Envelope, Purpose, Reserve, Tier};
pub use opening::{
    Doorway, Entrance, EntranceFault, Window, WindowFault, clear_opening, entrance_fault,
    window_fault,
};
pub use stairs::{Flight, StairFault, StairRule, flights, shaft_blockers, stair_faults};
