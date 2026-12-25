//! Ordering between features whose results depend on one another within a frame.

use bevy::prelude::*;

#[derive(SystemSet, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Phase {
    /// Accepted logical changes, so that movement in the same frame sees them.
    Edit,
    Move,
    /// Entities, meshes, and materials derived from logical state.
    Project,
    Camera,
    Occlude,
}

pub fn plugin(app: &mut App) {
    app.configure_sets(
        Update,
        (Phase::Edit, Phase::Move, Phase::Camera, Phase::Occlude).chain(),
    )
    .configure_sets(
        Update,
        Phase::Project.after(Phase::Edit).before(Phase::Occlude),
    );
}
