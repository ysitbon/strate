//! Elevations of the walk, in the order of the loop. Everything else is measured from them.

/// The arch under the north house, as the courtyard leaves it.
pub const ARCH: f32 = -1.7;
/// Where the street turns away from the old corner house.
pub const CORNER: f32 = -2.35;
/// A level stretch in front of the service stair.
pub const REST: f32 = -3.0;
/// The street bend. The loop starts and ends here.
pub const BEND: f32 = -3.82;
/// Where the lane begins to narrow.
pub const NARROWS: f32 = -4.15;
pub const SILL: f32 = -5.3;
/// Foot of the steps in the lane.
pub const GULLY: f32 = -6.49;
/// The lowest point, under the tannery.
pub const MOUTH: f32 = -7.2;
/// Inside the passage, before and after its own bend.
pub const PIER: f32 = -6.9;
pub const NICHE: f32 = -6.65;
/// Where the passage comes out.
pub const LIP: f32 = -5.3;
/// Both terraces of the court.
pub const LOWER_COURT: f32 = -3.8;
pub const UPPER_COURT: f32 = -2.6;
/// Landings of the climb to the roof.
pub const CLIMB: [f32; 2] = [-0.73, 1.65];
/// The roofs, and the crossing between them.
pub const ROOF: f32 = 3.6;
/// Landings of the service stair.
pub const SERVICE: [f32; 3] = [1.73, -0.82, -2.35];
/// Landings of the conduit.
pub const CONDUIT: [f32; 2] = [-5.35, -3.7];
/// Floor of the Sink.
pub const DEEP: f32 = -27.0;
/// Foot of every wall here.
pub const ROCK: f32 = -30.0;
