//! Diagnostic edits of the logical state: one closable passage, and the dated states of a
//! layout that has any.

use std::time::Instant;

use bevy::prelude::*;
use district_demo::{BODY, District, Stage};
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
        let (_, name) = world.0.closable();
        notice.0 = match toggle_passage(&mut world, &explorer, &mut costs) {
            Ok(Access::Closed) => format!("{name} closed"),
            Ok(Access::Open) => format!("{name} open"),
            Err(AccessRejection::Occupied) => format!("{name} occupied, still open"),
            Err(AccessRejection::UnknownPassage) => format!("no {name} in this layout"),
        };
    }
    let asked = STAGES.into_iter().find(|(key, _)| keys.just_pressed(*key));
    if let Some((_, stage)) = asked.filter(|_| world.0.stage().is_some()) {
        show_stage(&mut world, &mut explorer, stage, &mut costs);
        notice.0 = format!("foundry stage 0{}: {stage:?}", stage as u8 + 1);
    }
}

/// Closes or reopens the passage that the layout sets apart for this. A rejected change leaves everything as it was,
/// including change detection, so nothing downstream reacts to it.
pub fn toggle_passage(
    world: &mut ResMut<LogicalWorld>,
    explorer: &Explorer,
    costs: &mut Costs,
) -> Result<Access, AccessRejection> {
    let start = Instant::now();
    let gate = PassageId::from_name(world.0.closable().0);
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
    if world.0.stage().is_none_or(|shown| shown == stage) {
        return;
    }
    let start = Instant::now();
    let district: &mut District = &mut world.0;
    district.set_stage(stage);
    explorer.footing = district.footing_or_dock(explorer.footing);
    costs.edit = start.elapsed();
}
