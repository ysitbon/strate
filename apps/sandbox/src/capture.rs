//! Command line, and a scripted mode that saves reference views to disk.

use std::path::PathBuf;

use bevy::prelude::*;
use bevy::render::view::screenshot::{Screenshot, save_to_disk};
use district_demo::Stage;
use strate_core::surface::Footing;

use crate::LogicalWorld;
use crate::camera::{OVERVIEW, Orbit, Tracking, ViewMode};
use crate::explorer::Explorer;
use crate::schedule::Phase;

/// Frames rendered before each capture, so that shadows and occlusion settle.
const SETTLE: u32 = 24;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Options {
    pub capture: Option<PathBuf>,
}

impl Options {
    pub fn parse(mut args: impl Iterator<Item = String>) -> Result<Self, String> {
        let mut options = Self::default();
        while let Some(arg) = args.next() {
            match arg.as_str() {
                "--capture" => {
                    let path = args.next().ok_or("--capture needs a directory")?;
                    options.capture = Some(path.into());
                }
                other => {
                    return Err(format!(
                        "unknown argument `{other}`\nusage: strate-sandbox [--capture DIR]"
                    ));
                }
            }
        }
        Ok(options)
    }

    pub fn is_scripted(&self) -> bool {
        self.capture.is_some()
    }
}

enum Shot {
    Walk { surface: &'static str, at: Vec2, heading: Vec2 },
    Orbit(Orbit),
    Stage(Stage, Orbit),
}

const fn walk(surface: &'static str, x: f32, z: f32, heading: Vec2) -> Shot {
    Shot::Walk { surface, at: Vec2::new(x, z), heading }
}

/// The four stages share this exact framing.
const FOUNDRY: Orbit =
    Orbit { focus: Vec3::new(-22.0, 22.0, -8.0), yaw: 38.0, pitch: 24.0, distance: 105.0 };
const BLOCK: Orbit =
    Orbit { focus: Vec3::new(24.0, 3.0, 0.0), yaw: 45.0, pitch: 42.0, distance: 120.0 };

const NORTH: Vec2 = Vec2::NEG_Y;
const EAST: Vec2 = Vec2::X;
const WEST: Vec2 = Vec2::NEG_X;

const SHOTS: &[(&str, Shot)] = &[
    ("overview", Shot::Orbit(OVERVIEW)),
    ("plaza", walk("lower-plaza", 20.0, 20.0, Vec2::NEG_ONE)),
    ("under-the-bridge", walk("lane/underpass", 3.0, -3.0, NORTH)),
    ("on-the-bridge", walk("great-bridge", 3.0, -3.0, Vec2::new(0.7, -0.7))),
    ("three-thresholds", Shot::Orbit(BLOCK)),
    ("street-terrace", walk("street/terrace", 22.0, 0.5, NORTH)),
    ("gallery", walk("gallery", 27.0, 0.0, EAST)),
    ("toll-hall", walk("house/hall", 35.0, 18.0, NORTH)),
    ("courtyard", walk("house/courtyard", 35.5, -5.5, NORTH)),
    ("porch", walk("porch", 17.5, 11.6, EAST)),
    ("pump-room", walk("lane/pump-room", 7.5, -10.0, EAST)),
    ("second-crossing", walk("lane/undercroft", 12.0, -20.0, NORTH)),
    ("back-stairs", walk("lane/back-stairs", 13.0, -33.0, EAST)),
    ("east-dock", walk("east-dock", 21.0, -21.0, WEST)),
    ("quay", walk("quay/overlook", 1.0, 21.5, WEST)),
    ("west-dock", walk("west-dock", -22.0, 21.0, NORTH)),
    ("under-the-foundry", walk("foundry-street/upper-flight", -22.0, -9.0, NORTH)),
    ("nave", walk("upper-nave", -21.0, -21.0, EAST)),
    ("foundry-1", Shot::Stage(Stage::Origins, FOUNDRY)),
    ("foundry-2", Shot::Stage(Stage::Merger, FOUNDRY)),
    ("foundry-3", Shot::Stage(Stage::Demolition, FOUNDRY)),
    ("foundry-4", Shot::Stage(Stage::Rebuilding, FOUNDRY)),
];

#[derive(Resource)]
struct Script {
    directory: PathBuf,
    next: usize,
    wait: u32,
}

pub fn plugin(options: Options) -> impl Fn(&mut App) {
    move |app| {
        if let Some(directory) = options.capture.clone() {
            app.insert_resource(Script { directory, next: 0, wait: 0 })
                .add_systems(Update, play.in_set(Phase::Edit));
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn play(
    mut commands: Commands,
    mut world: ResMut<LogicalWorld>,
    mut script: ResMut<Script>,
    mut mode: ResMut<ViewMode>,
    mut orbit: ResMut<Orbit>,
    mut tracking: ResMut<Tracking>,
    mut explorer: Single<&mut Explorer>,
    mut exit: MessageWriter<AppExit>,
) {
    if script.wait > 0 {
        script.wait -= 1;
        let (name, shot) = &SHOTS[script.next - 1];
        if let Shot::Orbit(view) | Shot::Stage(_, view) = shot {
            // Someone may be using the mouse over the window.
            orbit.set_if_neq(*view);
        }
        if script.wait == SETTLE / 4 {
            let path = script.directory.join(format!("{name}.png"));
            commands.spawn(Screenshot::primary_window()).observe(save_to_disk(path));
        }
        return;
    }
    let Some((_, shot)) = SHOTS.get(script.next) else {
        exit.write(AppExit::Success);
        return;
    };
    match shot {
        Shot::Walk { surface, at, heading } => {
            mode.set_if_neq(ViewMode::Player);
            tracking.snap();
            if let Some(surface) = world.0.map.surface_named(surface) {
                explorer.footing = Footing { surface: surface.id, position: surface.at(*at) };
                explorer.heading = *heading;
            }
        }
        Shot::Orbit(view) => {
            mode.set_if_neq(ViewMode::Inspect);
            *orbit = *view;
        }
        Shot::Stage(stage, view) => {
            mode.set_if_neq(ViewMode::Inspect);
            *orbit = *view;
            world.0.set_stage(*stage);
        }
    }
    script.next += 1;
    // Pipelines compile during the first views.
    script.wait = if script.next == 1 { SETTLE * 10 } else { SETTLE };
}
