//! Playable graybox of the reference district.

mod bench;
mod camera;
mod capture;
mod cutaway;
mod diagnostics;
mod display;
mod edits;
mod explorer;
mod gates;
mod ground;
#[cfg(test)]
mod headless;
mod lighting;
mod measure;
mod meshes;
mod occlusion;
mod options;
mod overlays;
mod preview;
mod projection;
mod region;
mod schedule;

use std::time::Instant;

use bevy::prelude::*;
use bevy::window::{PresentMode, WindowResolution};
use district_demo::District;

use crate::options::Options;

/// The authoritative logical state. Presentation systems only read it.
#[derive(Resource)]
pub struct LogicalWorld(pub District);

fn main() -> AppExit {
    let launched = Instant::now();
    let options = match Options::parse(std::env::args().skip(1)) {
        Ok(options) => options,
        Err(message) => {
            eprintln!("{message}");
            return AppExit::from_code(2);
        }
    };
    let present_mode = match options {
        Options::Play => PresentMode::AutoVsync,
        Options::Capture(_) | Options::Bench => PresentMode::AutoNoVsync,
    };
    let district = District::reference();
    let district_ready = launched.elapsed();
    let mut app = App::new();
    app.add_plugins(DefaultPlugins.set(WindowPlugin {
        primary_window: Some(Window {
            title: "STRATE sandbox".into(),
            resolution: WindowResolution::new(1600, 900),
            present_mode,
            ..default()
        }),
        ..default()
    }))
    .insert_resource(LogicalWorld(district))
    .add_plugins((schedule::plugin, measure::plugin, lighting::plugin, display::plugin))
    .add_plugins((edits::plugin, explorer::plugin, camera::plugin, occlusion::plugin))
    .add_plugins((projection::plugin, gates::plugin, cutaway::plugin, region::plugin))
    .add_plugins((diagnostics::plugin, overlays::plugin, region::overlay_plugin));
    match options {
        Options::Play => {}
        Options::Capture(directory) => {
            app.add_plugins(capture::plugin(directory));
        }
        Options::Bench => {
            app.add_plugins(bench::plugin(launched, district_ready));
        }
    }
    app.run()
}
