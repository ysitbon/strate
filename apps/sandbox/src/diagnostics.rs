//! Unobtrusive readout of the logical and visual state.

use bevy::prelude::*;

use crate::LogicalWorld;
use crate::azimuth::Azimuth;
use crate::camera::{Framing, ViewMode};
use crate::clearance::Clearance;
use crate::cutaway::Cutaway;
use crate::display::DisplayMode;
use crate::dissolve::Paint;
use crate::edits::Notice;
use crate::explorer::Explorer;
use crate::occlusion::{Hidden, Masking, OcclusionSettings, Sight};
use crate::reveal::Reveal;
use crate::schedule::Phase;
use crate::study::Study;
use crate::veil::Candidates;
use crate::verdict::VerdictSettings;
use crate::zoom::{Viewpoint, Zooming};

#[derive(Component)]
pub struct Readout;

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, spawn).add_systems(Update, refresh.after(Phase::Occlude));
}

fn spawn(mut commands: Commands) {
    commands.spawn((
        Readout,
        Text::default(),
        TextFont::from_font_size(13.0),
        TextColor(Color::srgba(1.0, 1.0, 1.0, 0.8)),
        Node {
            position_type: PositionType::Absolute,
            top: px(12),
            left: px(14),
            padding: UiRect::axes(px(10), px(6)),
            ..default()
        },
        BackgroundColor(Color::srgba(0.06, 0.08, 0.1, 0.72)),
    ));
}

fn refresh(
    world: Res<LogicalWorld>,
    (mode, framing, azimuth): (Res<ViewMode>, Res<Framing>, Res<Azimuth>),
    (viewpoint, zooming, clearance): (Viewpoint, Res<Zooming>, Res<Clearance>),
    display: Res<DisplayMode>,
    cutaway: Res<Cutaway>,
    occlusion: Res<OcclusionSettings>,
    paint: Res<Paint>,
    sight: Res<Sight>,
    notice: Res<Notice>,
    explorer: Single<&Explorer>,
    (candidates, reveal, rules, study): (
        Res<Candidates>,
        Res<Reveal>,
        Res<VerdictSettings>,
        Res<Study>,
    ),
    hidden: Query<(), With<Hidden>>,
    mut readout: Single<&mut Text, With<Readout>>,
) {
    let name = world.0.map.surface(explorer.footing.surface).map_or("nowhere", |s| &s.name);
    let camera = match *mode {
        ViewMode::Player => "player",
        ViewMode::Inspect => "inspection",
    };
    let hiding = match occlusion.masking() {
        Masking::Off => "off".into(),
        Masking::Legacy => format!("legacy ({} hidden)", hidden.iter().count()),
        Masking::Dissolve => format!("dissolve ({} candidates)", candidates.0),
        Masking::Hybrid => {
            format!(
                "hybrid ({} parts give way, {} candidates)",
                reveal.verdicts().len(),
                candidates.0
            )
        }
        // The label at the bottom says the rest.
        _ => format!(
            "study ({} parts give way, {} sections may open)",
            study.given_way(),
            candidates.0
        ),
    };
    let space = reveal.occupied().and_then(|id| world.0.spaces.get(id));
    let space = space.map_or(String::new(), |s| format!("   in {}", s.name));
    let mut next = format!(
        "{:+.1} m   {name}{space}\nview: {camera}   azimuth: {:.1} deg   occlusion: {hiding}   colors: {:?}\n",
        explorer.footing.position.y,
        azimuth.degrees(),
        *display,
    );
    match world.0.stage() {
        Some(stage) => next.push_str(&format!("foundry: {stage:?}")),
        None => next.push_str(&format!("framing: {}", framing.name())),
    }
    if occlusion.masking() == Masking::Hybrid {
        next.push_str(&format!("   interior walls (I): {}", rules.walls));
    }
    // The framing says it all as long as nobody zooms.
    if !(zooming.is_neutral() && viewpoint.zoom().offset() == 0.0) {
        next.push('\n');
        next.push_str(&viewpoint.described(&zooming, clearance.lift()));
    }
    if *paint != Paint::Nothing {
        next.push_str(&format!("   showing: {:?}", *paint));
    }
    if cutaway.on {
        next.push_str("   cutaway");
    }
    if !sight.defects.is_empty() {
        next.push_str(&format!("   sight defects: {}", sight.defects.len()));
    }
    if !notice.0.is_empty() {
        next.push('\n');
        next.push_str(&notice.0);
    }
    if readout.0 != next {
        readout.0 = next;
    }
}
