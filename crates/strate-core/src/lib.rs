//! Reusable, renderer-independent description of layered walkable worlds.
//!
//! Units are meters in a right-handed, Y-up space. Plan positions are `Vec2(x, z)`.
//! Nothing here knows about a particular world, its names, or how it is drawn.

pub mod assembly;
pub mod building;
pub mod contract;
pub mod convex;
pub mod geometry;
pub mod id;
pub mod outline;
pub mod routes;
pub mod solids;
pub mod space;
pub mod structure;
pub mod surface;
pub mod tolerance;
pub mod vicinity;
pub mod walk;
