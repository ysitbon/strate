//! A scripted mode that saves reference views to disk, with the size of the figure in each.

use std::fmt::Write;
use std::path::PathBuf;

use bevy::input::InputSystems;
use bevy::prelude::*;
use bevy::render::view::screenshot::{Screenshot, save_to_disk};
use district_demo::BODY;
use strate_core::surface::Footing;

use crate::LogicalWorld;
use crate::apertures::Apertures;
use crate::camera::{Framing, Orbit, Tracking, ViewMode};
use crate::explorer::{Autopilot, Explorer};
use crate::scenes::{Scene, View};

/// Seconds before each capture, so that shadows settle and hidden sections finish fading.
const SETTLE: f32 = 1.5;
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
    /// One line for each view: where the feet and the head of the figure land on screen.
    figures: String,
    /// For each view, why the masses in the way open or stay.
    reasons: String,
}

pub fn plugin(directory: PathBuf) -> impl Fn(&mut App) {
    move |app| {
        if let Err(problem) = std::fs::create_dir_all(&directory) {
            error!("{}: {problem}", directory.display());
        }
        app.insert_resource(Autopilot)
            .insert_resource(Script {
                directory: directory.clone(),
                next: 0,
                wait: 0.0,
                taken: true,
                reasons: String::new(),
                figures: "view,framing,width,height,feet px,head px,share of height\n".into(),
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
    (framing, apertures): (Res<Framing>, Res<Apertures>),
    camera: Single<(&Camera, &GlobalTransform), With<Camera3d>>,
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
        let name = shots[script.next - 1].name;
        let path = script.directory.join(format!("{name}.png"));
        let feet = explorer.footing.position;
        if *mode == ViewMode::Player
            && let Some([low, high, size]) = figure(*camera, feet)
        {
            let (share, framing) = ((low.y - high.y) / size.y, framing.name());
            let _ = writeln!(
                script.figures,
                "{name},{framing},{},{},{:.1},{:.1},{share:.4}",
                size.x, size.y, low.y, high.y
            );
            let _ = write!(script.reasons, "\n# {name}\n{}", apertures.explain(&world));
        }
        commands.spawn(Screenshot::primary_window()).observe(save_to_disk(path));
        script.wait = if script.next == shots.len() { FLUSH } else { 0.0 };
        return;
    }
    let Some(shot) = shots.get(script.next) else {
        for (name, text) in [("figures.csv", &script.figures), ("reasons.csv", &script.reasons)] {
            let path = script.directory.join(name);
            if let Err(problem) = std::fs::write(&path, text) {
                error!("{}: {problem}", path.display());
            }
        }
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

/// Feet and head on screen, and the size of the view, in pixels.
fn figure((camera, place): (&Camera, &GlobalTransform), feet: Vec3) -> Option<[Vec2; 3]> {
    let at = |p: Vec3| camera.world_to_viewport(place, p).ok();
    Some([at(feet)?, at(feet + Vec3::Y * BODY.height)?, camera.logical_viewport_size()?])
}
