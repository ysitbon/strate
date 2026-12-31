//! Cost of the systems worth watching, recorded where the work happens.

use std::time::Duration;

use bevy::prelude::*;

/// Last recorded cost of each feature. Zeroed at the start of every frame.
#[derive(Resource, Clone, Copy, Debug, Default)]
pub struct Costs {
    pub edit: Duration,
    pub movement: Duration,
    pub projection: Duration,
    /// Looking ahead and updating the region to keep in view.
    pub preview: Duration,
    pub occlusion: Duration,
    /// Judging the masses in front of the camera and moving them.
    pub verdicts: Duration,
    /// Finding from where the camera sees over what stays.
    pub clearance: Duration,
    /// Rebuilding what the verdicts know about the structure.
    pub index: Duration,
    /// Logical parts whose entities were rebuilt.
    pub rebuilt: u32,
    /// Barriers and solids examined by the movement step.
    pub candidates: u32,
}

pub fn plugin(app: &mut App) {
    app.init_resource::<Costs>().add_systems(First, |mut costs: ResMut<Costs>| {
        *costs = Costs::default();
    });
}
