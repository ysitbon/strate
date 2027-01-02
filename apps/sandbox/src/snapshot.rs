//! Lets the player report a defect with one key.
//!
//! F12 writes a folder that is enough to bring the view back: the state and the walk that led
//! there, the picture, and what changed in it over the next images, taken while the game keeps
//! its own frame rate. Nothing here runs until the key is pressed.

use std::fmt::Write;
use std::path::{Path, PathBuf};

use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use bevy::render::renderer::RenderAdapterInfo;
use bevy::tasks::AsyncComputeTaskPool;
use bevy::window::PrimaryWindow;

use crate::LogicalWorld;
use crate::azimuth::Azimuth;
use crate::camera::{Orbit, Tracking, ViewMode};
use crate::clearance::Clearance;
use crate::cutaway::Cutaway;
use crate::diagnostics::Readout;
use crate::display::DisplayMode;
use crate::dissolve::Paint;
use crate::edits::Notice;
use crate::explorer::{Autopilot, Explorer, Intent};
use crate::occlusion::OcclusionSettings;
use crate::reasons;
use crate::report::{Expected, Report, Setting, closed_passages, masses_digest, world_digest};
use crate::reveal::Reveal;
use crate::schedule::Phase;
use crate::series::{Series, Shots, save};
use crate::study::Label;
use crate::suspects::Suspects;
use crate::trail::{self, Trail, moment};
use crate::tuning::{Board, Settings};
use crate::verdict::Masses;
use crate::zoom::{Viewpoint, Zooming};

/// Where reports go, from the folder the game was started in.
const FOLDER: &str = "captures/defects";
const REPORT: &str = "report.txt";
const VISIBILITY: &str = "visibility.csv";
/// Images compared with one another, about a second at 60 Hz.
const IMAGES: usize = 60;
/// Clusters named in the summary.
const NAMED: usize = 8;

/// Text drawn over the picture.
type Overlay = Or<(With<Readout>, With<Board>, With<Label>)>;

/// The report being written.
#[derive(Resource)]
struct Burst {
    directory: PathBuf,
    shots: Shots,
    asked: usize,
    compared: usize,
    series: Series,
    /// Camera of the first image. The picture is only expected to stay the same without a move.
    eye: Transform,
    moved: bool,
    /// Overlays hidden meanwhile, with what they were.
    overlays: Vec<(Entity, Visibility)>,
    /// Shortest and longest frame, in milliseconds.
    pace: [f32; 2],
}

pub fn plugin(app: &mut App) {
    app.add_systems(
        Update,
        (
            start.run_if(not(resource_exists::<Autopilot>)).run_if(not(resource_exists::<Burst>)),
            shoot.run_if(resource_exists::<Burst>),
        )
            .chain()
            .after(Phase::Occlude)
            .after(trail::follow),
    );
}

/// The report named on the command line: a file, or the folder that holds it.
pub fn read(path: &Path) -> Result<(Report, district_demo::District), String> {
    let file = if path.is_dir() { path.join(REPORT) } else { path.to_path_buf() };
    let text = std::fs::read_to_string(&file).map_err(|e| format!("{}: {e}", file.display()))?;
    Report::read(&text).map_err(|e| format!("{}: {e}", file.display()))
}

fn machine(card: &RenderAdapterInfo, window: &Window) -> Vec<(String, String)> {
    let notes = [
        ("build", env!("STRATE_REVISION").to_string()),
        ("graphics card", card.name.clone()),
        ("backend", format!("{:?}", card.backend)),
        ("driver", format!("{} {}", card.driver, card.driver_info)),
        ("system", format!("{} {}", std::env::consts::OS, std::env::consts::ARCH)),
        ("presentation", format!("{:?}", window.present_mode)),
        ("display scale", window.scale_factor().to_string()),
    ];
    notes.map(|(name, value)| (name.to_string(), value)).into()
}

/// The first folder name that is not taken.
fn free_folder() -> PathBuf {
    let numbered = (1..).map(|n| Path::new(FOLDER).join(format!("defect-{n:03}")));
    let mut free = numbered.skip_while(|path| path.exists());
    free.next().expect("numbers never run out")
}

/// Everything the picture depends on.
#[derive(SystemParam)]
pub struct Scenery<'w, 's> {
    time: Res<'w, Time>,
    world: Res<'w, LogicalWorld>,
    reveal: Res<'w, Reveal>,
    masses: Res<'w, Masses>,
    trail: Res<'w, Trail>,
    mode: Res<'w, ViewMode>,
    orbit: Res<'w, Orbit>,
    masking: Res<'w, OcclusionSettings>,
    display: Res<'w, DisplayMode>,
    paint: Res<'w, Paint>,
    cutaway: Res<'w, Cutaway>,
    settings: Settings<'w>,
    intent: Res<'w, Intent>,
    tracking: Res<'w, Tracking>,
    azimuth: Res<'w, Azimuth>,
    viewpoint: Viewpoint<'w>,
    zooming: Res<'w, Zooming>,
    clearance: Res<'w, Clearance>,
    explorer: Single<'w, 's, &'static Explorer>,
    camera: Single<'w, 's, &'static Transform, With<Camera3d>>,
}

impl Scenery<'_, '_> {
    /// Why every part of the view stands, ends lower, or is gone.
    pub fn visibility(&self) -> String {
        let (rules, curve) = (self.settings.rules(), self.settings.curve());
        let scene = self.reveal.scene(&self.world, &self.masses, rules, &curve);
        let judged = scene.map(|(scene, previous)| scene.explain(previous));
        let (verdicts, log) = judged.unwrap_or_default();
        reasons::table(&self.masses, &verdicts, &log)
    }

    pub fn report(&self, mut machine: Vec<(String, String)>, size: UVec2) -> Report {
        let world = &self.world.0;
        let zoom = self.viewpoint.zoom();
        let view = (*self.azimuth, zoom, *self.clearance);
        let end = moment(&self.time, &self.intent, &self.explorer, &self.tracking, view);
        // The values that a replay reads are further down, in units of their own.
        let camera = self.viewpoint.described(&self.zooming, self.clearance.lift());
        machine.push(("camera".into(), camera));
        Report {
            machine,
            setting: Setting {
                layout: world.layout(),
                stage: world.stage(),
                closed: closed_passages(world),
                mode: *self.mode,
                azimuth: *self.azimuth,
                zoom,
                orbit: *self.orbit,
                masking: self.masking.masking(),
                display: *self.display,
                paint: *self.paint,
                cutaway: self.cutaway.on,
                dials: self.settings.dials(),
                size,
            },
            expected: Expected {
                world: world_digest(world),
                masses: masses_digest(self.reveal.verdicts()),
                eye: self.camera.translation,
            },
            start: self.trail.start.unwrap_or(end),
            steps: self.trail.steps.clone(),
            end,
        }
    }
}

fn start(
    mut commands: Commands,
    keys: Res<ButtonInput<KeyCode>>,
    scenery: Scenery,
    card: Res<RenderAdapterInfo>,
    window: Single<&Window, With<PrimaryWindow>>,
    mut overlays: Query<(Entity, &mut Visibility), Overlay>,
    mut notice: ResMut<Notice>,
) {
    if !keys.just_pressed(KeyCode::F12) {
        return;
    }
    let report = scenery.report(machine(&card, &window), window.physical_size());
    let directory = free_folder();
    let written = std::fs::create_dir_all(&directory)
        .and_then(|()| std::fs::write(directory.join(REPORT), report.to_string()))
        .and_then(|()| std::fs::write(directory.join(VISIBILITY), scenery.visibility()));
    if let Err(problem) = written {
        error!("{}: {problem}", directory.display());
        notice.0 = format!("defect not saved: {problem}");
        return;
    }
    // Text that changes would count as a defect.
    let hide = |(entity, mut visibility): (Entity, Mut<Visibility>)| {
        (entity, std::mem::replace(&mut *visibility, Visibility::Hidden))
    };
    commands.insert_resource(Burst {
        directory,
        shots: Shots::default(),
        asked: 0,
        compared: 0,
        series: Series::default(),
        eye: **scenery.camera,
        moved: false,
        overlays: overlays.iter_mut().map(hide).collect(),
        pace: [f32::MAX, 0.0],
    });
}

fn shoot(
    mut commands: Commands,
    time: Res<Time<Real>>,
    mut burst: ResMut<Burst>,
    camera: Single<&Transform, With<Camera3d>>,
    suspects: Suspects,
    mut notice: ResMut<Notice>,
    mut overlays: Query<&mut Visibility>,
) {
    let burst = &mut *burst;
    if burst.asked < IMAGES {
        burst.shots.take(&mut commands, burst.asked);
        burst.asked += 1;
        burst.moved |= camera.translation.distance(burst.eye.translation) > 1e-4;
        let pace = time.delta_secs() * 1000.0;
        burst.pace = [burst.pace[0].min(pace), burst.pace[1].max(pace)];
    }
    while let Some(frame) = burst.shots.collect(burst.compared) {
        burst.compared += 1;
        burst.series.add(frame);
    }
    if burst.compared < IMAGES {
        return;
    }
    for (entity, visibility) in burst.overlays.drain(..) {
        if let Ok(mut own) = overlays.get_mut(entity) {
            *own = visibility;
        }
    }
    let series = std::mem::take(&mut burst.series);
    let seen = series.changing();
    let summary = summary(&series, burst, &suspects);
    let folder = std::path::absolute(&burst.directory).unwrap_or(burst.directory.clone());
    info!("defect saved in {}\n{summary}", folder.display());
    notice.0 = format!(
        "saved in {}\n{}",
        burst.directory.display(),
        if burst.moved {
            "taken while moving".into()
        } else {
            format!("{} pixels changed at rest, {} together", seen.pixels, seen.largest)
        }
    );
    // Encoding takes longer than a frame.
    let directory = burst.directory.clone();
    let write = async move {
        save(directory.join("view.png"), &series.first);
        save(directory.join("heat.png"), &series.heat());
        if let Some(other) = &series.farthest {
            save(directory.join("changed.png"), other);
        }
        if let Err(problem) = std::fs::write(directory.join("summary.md"), summary) {
            error!("{}: {problem}", directory.display());
        }
    };
    AsyncComputeTaskPool::get().spawn(write).detach();
    commands.remove_resource::<Burst>();
}

fn summary(series: &Series, burst: &Burst, suspects: &Suspects) -> String {
    let seen = series.changing();
    let [shortest, longest] = burst.pace;
    let mut out = format!(
        "# What changed over {IMAGES} images\n\n\
         - Camera: {}\n\
         - Frames: {shortest:.1} to {longest:.1} ms\n\
         - Changing pixels: {}, in {} clusters, {} in the largest\n\
         - Largest change: {} levels of 256\n",
        if burst.moved { "moving, so most changes are expected" } else { "still" },
        seen.pixels,
        seen.clusters,
        seen.largest,
        seen.most,
    );
    if burst.moved || seen.clusters == 0 {
        return out;
    }
    out.push_str("\nParts under the largest clusters, nearest first:\n\n");
    for cluster in series.clusters().iter().take(NAMED) {
        let pixel = cluster[cluster.len() / 2];
        let _ = writeln!(out, "- {} pixels at {pixel}: {}", cluster.len(), suspects.under(pixel));
    }
    out
}
