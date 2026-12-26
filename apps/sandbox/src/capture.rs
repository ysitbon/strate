//! A scripted mode that saves reference views to disk.

use std::path::PathBuf;

use bevy::input::InputSystems;
use bevy::prelude::*;
use bevy::render::view::screenshot::{Screenshot, save_to_disk};
use strate_core::surface::Footing;

use crate::LogicalWorld;
use crate::camera::{Orbit, Tracking, ViewMode};
use crate::explorer::{Autopilot, Explorer};
use crate::scenes::{Scene, View};

/// Seconds before each capture, so that shadows settle and hidden sections finish fading.
const SETTLE: f32 = 0.4;
/// Pipelines compile during the first view.
const FIRST_SETTLE: f32 = 2.0;

/// Seconds left for the last image to reach the disk.
const FLUSH: f32 = 0.6;

#[derive(Resource)]
struct Script {
    directory: PathBuf,
    next: usize,
    wait: f32,
    taken: bool,
}

pub fn plugin(directory: PathBuf) -> impl Fn(&mut App) {
    move |app| {
        app.insert_resource(Autopilot)
            .insert_resource(Script {
                directory: directory.clone(),
                next: 0,
                wait: 0.0,
                taken: true,
            })
            .add_systems(PreUpdate, play.after(InputSystems));
    }
}

/// Runs right after live input, so that its key presses reach the same systems.
fn play(
    mut commands: Commands,
    time: Res<Time<Real>>,
    world: Res<LogicalWorld>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut script: ResMut<Script>,
    mut mode: ResMut<ViewMode>,
    mut orbit: ResMut<Orbit>,
    mut tracking: ResMut<Tracking>,
    mut explorer: Single<&mut Explorer>,
    mut exit: MessageWriter<AppExit>,
) {
    let shots = Scene::of(world.0.layout()).shots;
    keys.release_all();
    script.wait -= time.delta_secs();
    if script.wait > 0.0 {
        return;
    }
    if !script.taken {
        script.taken = true;
        let path = script.directory.join(format!("{}.png", shots[script.next - 1].name));
        commands.spawn(Screenshot::primary_window()).observe(save_to_disk(path));
        script.wait = if script.next == shots.len() { FLUSH } else { 0.0 };
        return;
    }
    let Some(shot) = shots.get(script.next) else {
        exit.write(AppExit::Success);
        return;
    };
    for key in shot.keys {
        keys.press(*key);
    }
    match shot.view {
        View::Walk { surface, at, heading } => {
            mode.set_if_neq(ViewMode::Player);
            tracking.snap();
            if let Some(surface) = world.0.map.surface_named(surface) {
                explorer.footing = Footing { surface: surface.id, position: surface.at(at) };
                explorer.heading = heading;
            }
        }
        View::Orbit(view) => {
            mode.set_if_neq(ViewMode::Inspect);
            *orbit = view;
        }
    }
    script.wait = if script.next == 0 { FIRST_SETTLE } else { SETTLE };
    script.next += 1;
    script.taken = false;
}
