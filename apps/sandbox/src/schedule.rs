//! Ordering between features whose results depend on one another within a frame.

use bevy::prelude::*;

#[derive(SystemSet, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Phase {
    /// Accepted logical changes, so that movement in the same frame sees them.
    Edit,
    /// Which camera is in use and from which side it looks. The figure moves relative to that side.
    Steer,
    Move,
    /// Entities, meshes, and materials derived from logical state.
    Project,
    Camera,
    Occlude,
}

pub fn plugin(app: &mut App) {
    let frame = (Phase::Edit, Phase::Steer, Phase::Move, Phase::Camera, Phase::Occlude);
    app.configure_sets(Update, frame.chain())
        .configure_sets(Update, Phase::Project.after(Phase::Edit).before(Phase::Occlude));
}
