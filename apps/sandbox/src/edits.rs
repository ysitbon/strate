//! Diagnostic edits of the logical state: one closable stairway and the foundry stages.

use std::time::Instant;

use bevy::prelude::*;
use district_demo::{BODY, District, Stage, UPPER_ASCENT};
use strate_core::id::PassageId;
use strate_core::surface::{Access, AccessRejection};

use crate::LogicalWorld;
use crate::explorer::Explorer;
use crate::measure::Costs;
use crate::schedule::Phase;

const STAGES: [(KeyCode, Stage); 4] = [
    (KeyCode::Digit7, Stage::Origins),
    (KeyCode::Digit8, Stage::Merger),
    (KeyCode::Digit9, Stage::Demolition),
    (KeyCode::Digit0, Stage::Rebuilding),
];

/// Outcome of the last edit, for the readout.
#[derive(Resource, Default)]
pub struct Notice(pub String);

pub fn plugin(app: &mut App) {
    app.init_resource::<Notice>().add_systems(Update, read_keys.in_set(Phase::Edit));
}

fn read_keys(
    keys: Res<ButtonInput<KeyCode>>,
    mut world: ResMut<LogicalWorld>,
    mut explorer: Single<&mut Explorer>,
    mut notice: ResMut<Notice>,
    mut costs: ResMut<Costs>,
) {
    if keys.just_pressed(KeyCode::F6) {
        notice.0 = match toggle_ascent(&mut world, &explorer, &mut costs) {
            Ok(Access::Closed) => "upper stairs closed".into(),
            Ok(Access::Open) => "upper stairs open".into(),
            Err(AccessRejection::Occupied) => "upper stairs occupied, still open".into(),
            Err(AccessRejection::UnknownPassage) => "no upper stairs in this layout".into(),
        };
    }
    if let Some((_, stage)) = STAGES.into_iter().find(|(key, _)| keys.just_pressed(*key)) {
        show_stage(&mut world, &mut explorer, stage, &mut costs);
        notice.0 = format!("foundry stage 0{}: {stage:?}", stage as u8 + 1);
    }
}

/// Closes or reopens the upper street stairs. A rejected change leaves everything as it was,
/// including change detection, so nothing downstream reacts to it.
pub fn toggle_ascent(
    world: &mut ResMut<LogicalWorld>,
    explorer: &Explorer,
    costs: &mut Costs,
) -> Result<Access, AccessRejection> {
    let start = Instant::now();
    let gate = PassageId::from_name(UPPER_ASCENT);
    let map = &mut world.bypass_change_detection().0.map;
    let wanted = match map.passage_access(gate) {
        Some(Access::Closed) => Access::Open,
        _ => Access::Closed,
    };
    let changed = map.set_access(gate, wanted, &[explorer.footing], BODY.radius)?;
    if changed {
        world.set_changed();
    }
    costs.edit = start.elapsed();
    Ok(wanted)
}

pub fn show_stage(
    world: &mut ResMut<LogicalWorld>,
    explorer: &mut Explorer,
    stage: Stage,
    costs: &mut Costs,
) {
    if world.0.stage() == stage {
        return;
    }
    let start = Instant::now();
    let district: &mut District = &mut world.0;
    district.set_stage(stage);
    explorer.footing = district.footing_or_dock(explorer.footing);
    costs.edit = start.elapsed();
}
