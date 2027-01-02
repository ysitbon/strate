//! Playable graybox of the authored layouts.

mod azimuth;
mod bench;
mod camera;
mod capture;
mod clearance;
#[cfg(test)]
mod climb;
#[cfg(test)]
mod coherence;
#[cfg(test)]
mod comparison;
mod cutaway;
#[cfg(test)]
mod cuts;
mod diagnostics;
mod display;
mod dissolve;
#[cfg(test)]
mod dolly;
mod draws;
mod edits;
#[cfg(test)]
mod enclosure;
mod evidence;
mod explorer;
#[cfg(test)]
mod exposure;
mod focus;
mod foresight;
mod gates;
mod glide;
mod ground;
#[cfg(test)]
mod headless;
mod interior;
mod joints;
mod lighting;
mod measure;
mod meshes;
#[cfg(test)]
mod motion;
mod noise;
mod occlusion;
mod options;
#[cfg(test)]
mod outlook;
mod overlays;
mod partitions;
mod preview;
mod projection;
mod reasons;
mod record;
mod region;
mod replay;
mod report;
mod reveal;
mod route;
mod scenes;
mod schedule;
mod series;
mod silhouette;
mod snapshot;
mod spots;
#[cfg(test)]
mod stairwell;
#[cfg(test)]
mod steady;
mod still;
mod study;
mod suspects;
mod sweep;
mod trace;
mod trail;
mod transition;
mod tuning;
#[cfg(test)]
mod turntable;
mod variants;
mod veil;
mod verdict;
mod zoom;

use std::time::Instant;

use bevy::prelude::*;
use bevy::window::{PresentMode, WindowResolution};
use district_demo::District;

use crate::dissolve::DissolveSettings;
use crate::occlusion::OcclusionSettings;
use crate::options::{Options, Run};
use crate::verdict::VerdictSettings;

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
    let (report, district) = match options.replay.as_deref().map(snapshot::read).transpose() {
        Ok(replayed) => replayed.unzip(),
        Err(message) => {
            eprintln!("{message}");
            return AppExit::from_code(2);
        }
    };
    let present_mode = match options.run {
        Run::Play => PresentMode::AutoVsync,
        _ => PresentMode::AutoNoVsync,
    };
    let reported = report.as_ref().map(|r| r.setting.size.to_array());
    let resolution = match options.size.or(reported) {
        Some([width, height]) => {
            WindowResolution::new(width, height).with_scale_factor_override(1.0)
        }
        None => WindowResolution::new(1600, 900),
    };
    let district = district.unwrap_or_else(|| District::of(options.layout));
    let district_ready = launched.elapsed();
    let mut app = App::new();
    app.add_plugins(DefaultPlugins.set(WindowPlugin {
        primary_window: Some(Window {
            title: "STRATE sandbox".into(),
            resolution,
            present_mode,
            ..default()
        }),
        ..default()
    }))
    .insert_resource(LogicalWorld(district))
    .add_plugins((schedule::plugin, measure::plugin, lighting::plugin, display::plugin))
    .add_plugins((dissolve::render_plugin, dissolve::plugin, veil::plugin, reveal::plugin))
    .add_plugins((edits::plugin, explorer::plugin))
    .add_plugins((azimuth::plugin, zoom::plugin, camera::plugin, clearance::plugin))
    .add_plugins(occlusion::plugin)
    .add_plugins((projection::plugin, gates::plugin, cutaway::plugin, region::plugin))
    .add_plugins((
        overlays::plugin,
        region::overlay_plugin,
        evidence::overlay_plugin,
        reveal::overlay_plugin,
        silhouette::plugin,
        tuning::plugin,
        trail::plugin,
        snapshot::plugin,
        partitions::plugin,
        study::plugin,
    ));
    if !options.clean {
        app.add_plugins(diagnostics::plugin);
    }
    // The images that are compared with one another have no text.
    if !options.clean && matches!(options.run, Run::Play | Run::Capture(_) | Run::Record(_)) {
        app.add_plugins(study::label_plugin);
    }
    app.insert_resource(OcclusionSettings::starting_with(options.masking));
    app.insert_resource(DissolveSettings { pattern: options.pattern, ..default() });
    app.insert_resource(options.paint);
    if options.any_order {
        app.insert_resource(camera::AnyOrder);
    }
    if let Some(report) = report {
        app.add_plugins(replay::plugin(report, options.run == Run::Play));
    }
    if let Some(degrees) = options.azimuth {
        app.insert_resource(azimuth::Azimuth::default().at(degrees));
    }
    if let Some(distance) = options.zoom {
        zoom::start_at(&mut app, distance);
    }
    if let Some(walls) = options.walls {
        app.world_mut().resource_mut::<VerdictSettings>().walls = walls;
    }
    match options.run {
        Run::Play => {}
        Run::Capture(directory) => {
            app.add_plugins(capture::plugin(directory));
        }
        Run::Record(directory) => {
            app.add_plugins(record::plugin(directory, options.clip));
        }
        Run::Still(directory) => {
            app.add_plugins(still::plugin(directory, options.tour));
        }
        Run::Sweep(directory) => {
            app.add_plugins(sweep::plugin(directory, options.tour));
        }
        Run::Bench { short } => {
            app.add_plugins(bench::plugin(launched, district_ready, short));
        }
    }
    app.run()
}
