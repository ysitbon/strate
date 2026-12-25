//! Playable graybox of the reference district.

mod camera;
mod capture;
mod diagnostics;
mod display;
mod explorer;
#[cfg(test)]
mod headless;
mod lighting;
mod meshes;
mod occlusion;
mod projection;
mod schedule;

use bevy::prelude::*;
use bevy::window::{PresentMode, WindowResolution};
use district_demo::District;

/// The authoritative logical state. Presentation systems only read it.
#[derive(Resource)]
pub struct LogicalWorld(pub District);

fn main() -> AppExit {
    let options = match capture::Options::parse(std::env::args().skip(1)) {
        Ok(options) => options,
        Err(message) => {
            eprintln!("{message}");
            return AppExit::from_code(2);
        }
    };
    let mut app = App::new();
    app.add_plugins(DefaultPlugins.set(WindowPlugin {
        primary_window: Some(Window {
            title: "STRATE sandbox".into(),
            resolution: WindowResolution::new(1600, 900),
            present_mode: if options.is_scripted() {
                PresentMode::AutoNoVsync
            } else {
                PresentMode::AutoVsync
            },
            ..default()
        }),
        ..default()
    }))
    .insert_resource(LogicalWorld(District::reference()))
    .add_plugins((
        schedule::plugin,
        lighting::plugin,
        projection::plugin,
        display::plugin,
        explorer::plugin,
        camera::plugin,
        occlusion::plugin,
        diagnostics::plugin,
        capture::plugin(options),
    ));
    app.run()
}
