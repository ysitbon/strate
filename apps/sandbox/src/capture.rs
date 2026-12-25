//! Command line, and a scripted mode that saves reference views to disk.

use std::path::PathBuf;

use bevy::prelude::*;
use bevy::render::view::screenshot::{Screenshot, save_to_disk};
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
    Walk {
        surface: &'static str,
        at: Vec2,
        heading: Vec2,
    },
    Orbit(Orbit),
}

const fn walk(surface: &'static str, x: f32, z: f32, heading: Vec2) -> Shot {
    Shot::Walk {
        surface,
        at: Vec2::new(x, z),
        heading,
    }
}

const SHOTS: &[(&str, Shot)] = &[
    ("overview", Shot::Orbit(OVERVIEW)),
    ("plaza", walk("lower-plaza", 20.0, 20.0, Vec2::NEG_ONE)),
    (
        "under-the-bridge",
        walk("lane/underpass", 3.0, -3.0, Vec2::NEG_Y),
    ),
    (
        "on-the-bridge",
        walk("great-bridge", 3.0, -3.0, Vec2::new(0.7, -0.7)),
    ),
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
            app.insert_resource(Script {
                directory,
                next: 0,
                wait: 0,
            })
            .add_systems(Update, play.in_set(Phase::Edit));
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn play(
    mut commands: Commands,
    world: Res<LogicalWorld>,
    mut script: ResMut<Script>,
    mut mode: ResMut<ViewMode>,
    mut orbit: ResMut<Orbit>,
    mut tracking: ResMut<Tracking>,
    mut explorer: Single<&mut Explorer>,
    mut exit: MessageWriter<AppExit>,
) {
    if script.wait > 0 {
        script.wait -= 1;
        if script.wait == SETTLE / 4 {
            let name = SHOTS[script.next - 1].0;
            let path = script.directory.join(format!("{name}.png"));
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk(path));
        }
        return;
    }
    let Some((_, shot)) = SHOTS.get(script.next) else {
        exit.write(AppExit::Success);
        return;
    };
    match shot {
        Shot::Walk {
            surface,
            at,
            heading,
        } => {
            mode.set_if_neq(ViewMode::Player);
            tracking.snap();
            if let Some(surface) = world.0.map.surface_named(surface) {
                explorer.footing = Footing {
                    surface: surface.id,
                    position: surface.at(*at),
                };
                explorer.heading = *heading;
            }
        }
        Shot::Orbit(view) => {
            mode.set_if_neq(ViewMode::Inspect);
            *orbit = *view;
        }
    }
    script.next += 1;
    // Pipelines compile during the first views.
    script.wait = if script.next == 1 {
        SETTLE * 10
    } else {
        SETTLE
    };
}
