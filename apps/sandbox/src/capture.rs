//! A scripted mode that saves reference views to disk.

use std::path::PathBuf;

use bevy::input::InputSystems;
use bevy::prelude::*;
use bevy::render::view::screenshot::{Screenshot, save_to_disk};
use strate_core::surface::Footing;

use crate::LogicalWorld;
use crate::camera::{OVERVIEW, Orbit, Tracking, ViewMode};
use crate::explorer::{Autopilot, Explorer};

/// Seconds before each capture, so that shadows settle and hidden sections finish fading.
const SETTLE: f32 = 0.4;
/// Pipelines compile during the first view.
const FIRST_SETTLE: f32 = 2.0;

/// Seconds left for the last image to reach the disk.
const FLUSH: f32 = 0.6;

enum View {
    Walk { surface: &'static str, at: Vec2, heading: Vec2 },
    Orbit(Orbit),
}

struct Shot {
    name: &'static str,
    /// Diagnostic keys pressed first. Their effect lasts until pressed again.
    keys: &'static [KeyCode],
    view: View,
}

const fn walk(surface: &'static str, x: f32, z: f32, heading: Vec2) -> View {
    View::Walk { surface, at: Vec2::new(x, z), heading }
}

/// The four stages share this exact framing.
const FOUNDRY: Orbit =
    Orbit { focus: Vec3::new(-22.0, 22.0, -8.0), yaw: 38.0, pitch: 24.0, distance: 105.0 };
const BLOCK: Orbit =
    Orbit { focus: Vec3::new(24.0, 3.0, 0.0), yaw: 45.0, pitch: 42.0, distance: 120.0 };

const NORTH: Vec2 = Vec2::NEG_Y;
const EAST: Vec2 = Vec2::X;
const WEST: Vec2 = Vec2::NEG_X;
/// Straight up the screen.
const AWAY: Vec2 = Vec2::NEG_ONE;

const UNDER_THE_DECK: View = walk("lane/undercroft", 12.0, -20.0, NORTH);

/// Facing left on the screen, with a cornice near the way ahead and nothing hidden.
const BESIDE_A_CORNICE: View = walk("foundry-street/terrace", -27.4, -1.5, Vec2::new(-1.0, 1.0));

const IN_THE_HALL: View = walk("house/hall", 35.0, 18.0, NORTH);

const SHOTS: &[Shot] = &[
    shot("overview", &[], View::Orbit(OVERVIEW)),
    shot("plaza", &[], walk("lower-plaza", 20.0, 20.0, Vec2::NEG_ONE)),
    shot("under-the-bridge", &[], walk("lane/underpass", 3.0, -3.0, NORTH)),
    shot("on-the-bridge", &[], walk("great-bridge", 3.0, -3.0, Vec2::new(0.7, -0.7))),
    shot("three-thresholds", &[], View::Orbit(BLOCK)),
    shot("street-terrace", &[], walk("street/terrace", 22.0, 0.5, NORTH)),
    shot("gallery", &[], walk("gallery", 27.0, 0.0, EAST)),
    shot("toll-hall", &[], IN_THE_HALL),
    shot("courtyard", &[], walk("house/courtyard", 35.5, -5.5, NORTH)),
    shot("porch", &[], walk("porch", 17.5, 11.6, EAST)),
    shot("pump-room", &[], walk("lane/pump-room", 7.5, -10.0, EAST)),
    shot("second-crossing", &[], UNDER_THE_DECK),
    shot("back-stairs", &[], walk("lane/back-stairs", 13.0, -33.0, EAST)),
    shot("east-dock", &[], walk("east-dock", 21.0, -21.0, WEST)),
    shot("quay", &[], walk("quay/overlook", 1.0, 21.5, WEST)),
    shot("west-dock", &[], walk("west-dock", -22.0, 21.0, NORTH)),
    shot("under-the-foundry", &[], walk("foundry-street/upper-flight", -22.0, -9.0, NORTH)),
    shot("nave", &[], walk("upper-nave", -21.0, -21.0, EAST)),
    shot("raised-second-crossing", &[KeyCode::KeyC], UNDER_THE_DECK),
    shot("raised-gallery", &[], walk("gallery", 27.0, 0.0, EAST)),
    shot("raised-foundry", &[], walk("foundry-street/upper-flight", -22.0, -9.0, NORTH)),
    shot("raised-nave", &[], walk("upper-nave", -21.0, -21.0, EAST)),
    // Walls that hide nothing, however the figure faces them.
    shot("facing-lodge", &[KeyCode::KeyC], walk("house/recess", 30.0, 21.0, WEST)),
    shot("facing-sump", &[], walk("lane/sump", 12.0, -27.0, AWAY)),
    shot("leaving-sump", &[], walk("lane/sump", 12.0, -27.0, Vec2::ONE)),
    shot("facing-arcade", &[], walk("house/rear-arcade", 33.0, -12.0, AWAY)),
    shot("facing-court", &[], walk("house/courtyard", 33.0, -3.0, AWAY)),
    shot("facing-workshop", &[], walk("upper-nave", -27.0, -18.0, AWAY)),
    shot("facing-recess", &[], walk("foundry/rebuilt-recess", -30.0, -2.0, WEST)),
    shot("beside-cornice", &[], BESIDE_A_CORNICE),
    shot("tuning", &[KeyCode::KeyC, KeyCode::KeyT], UNDER_THE_DECK),
    shot("view-region", &[KeyCode::KeyT, KeyCode::KeyV], UNDER_THE_DECK),
    shot("view-region-cornice", &[], BESIDE_A_CORNICE),
    shot("view-mask", &[KeyCode::KeyV], UNDER_THE_DECK),
    shot("view-protected", &[KeyCode::KeyV], UNDER_THE_DECK),
    shot("view-candidates", &[KeyCode::KeyV], UNDER_THE_DECK),
    shot("view-targets", &[KeyCode::KeyV], walk("house/courtyard", 33.0, -3.0, AWAY)),
    shot("view-reasons", &[KeyCode::KeyV], IN_THE_HALL),
    shot("view-masses", &[KeyCode::KeyV], IN_THE_HALL),
    shot("view-spaces", &[KeyCode::KeyV], IN_THE_HALL),
    shot("foundry-1", &[KeyCode::KeyV, KeyCode::Digit7], View::Orbit(FOUNDRY)),
    shot("foundry-2", &[KeyCode::Digit8], View::Orbit(FOUNDRY)),
    shot("foundry-3", &[KeyCode::Digit9], View::Orbit(FOUNDRY)),
    shot("foundry-4", &[KeyCode::Digit0], View::Orbit(FOUNDRY)),
    shot("foundry-section", &[KeyCode::F7, KeyCode::F8], View::Orbit(FOUNDRY)),
    shot(
        "closed-stairs",
        &[KeyCode::F7, KeyCode::F8, KeyCode::F6],
        walk("street/terrace", 22.0, 0.5, NORTH),
    ),
    shot("routes", &[KeyCode::F6, KeyCode::F5], View::Orbit(BLOCK)),
    shot("structure", &[KeyCode::F5, KeyCode::F3], View::Orbit(BLOCK)),
];

const fn shot(name: &'static str, keys: &'static [KeyCode], view: View) -> Shot {
    Shot { name, keys, view }
}

/// Name, floor, position, and heading of the player views taken without any key.
pub fn places() -> impl Iterator<Item = (&'static str, &'static str, Vec2, Vec2)> {
    SHOTS.iter().take_while(|shot| shot.keys.is_empty()).filter_map(|shot| match shot.view {
        View::Walk { surface, at, heading } => Some((shot.name, surface, at, heading)),
        View::Orbit(_) => None,
    })
}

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
    keys.release_all();
    script.wait -= time.delta_secs();
    if script.wait > 0.0 {
        return;
    }
    if !script.taken {
        script.taken = true;
        let path = script.directory.join(format!("{}.png", SHOTS[script.next - 1].name));
        commands.spawn(Screenshot::primary_window()).observe(save_to_disk(path));
        script.wait = if script.next == SHOTS.len() { FLUSH } else { 0.0 };
        return;
    }
    let Some(shot) = SHOTS.get(script.next) else {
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
