//! Numeric tolerances shared by movement, contacts, and authoring checks.

/// Largest gap that still counts as a joint between two edges, surfaces, or solids.
pub const JOINT_TOLERANCE: f32 = 0.02;
