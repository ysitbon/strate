//! A scripted mode that saves short sequences as numbered images.
//!
//! Time advances by a fixed step per image, so two runs show the same movement whatever the
//! speed of the machine. Each sequence comes with a trace of what opened, and why.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use bevy::prelude::*;
use bevy::render::view::screenshot::{Screenshot, ScreenshotCaptured};
use bevy::tasks::AsyncComputeTaskPool;
use bevy::time::TimeUpdateStrategy;
use strate_core::surface::Footing;

use crate::LogicalWorld;
use crate::azimuth::{Azimuth, ORIGINAL, swept};
use crate::camera::{Framing, Tracking};
use crate::explorer::{Autopilot, Explorer, Intent};
use crate::glide::Glide;
use crate::occlusion::OcclusionSettings;
use crate::route::Route;
use crate::scenes::Action::{self, Along, Follow, Place, Together, Turn, Wait, Walk};
use crate::scenes::Scene;
use crate::schedule::Phase;
use crate::study::{self, Blocks, Study, StudySettings};
use crate::trace::{HEADER, Seen};
use crate::verdict::Masses;
use crate::zoom::{ARRIVED, Curve, Zoom, ZoomSettings};

const STEP: Duration = Duration::from_nanos(1_000_000_000 / 30);
/// Real time given to pipelines before the first image.
const WARM_UP: Duration = Duration::from_millis(2500);
/// Images on their way to the disk before the clock waits for them.
const BACKLOG: usize = 24;

#[derive(Resource)]
struct Recording {
    directory: PathBuf,
    /// Part of the names of the sequences to save.
    wanted: String,
    launched: Instant,
    clip: usize,
    action: usize,
    /// Seconds spent in the current action.
    clock: f32,
    route: Option<Route>,
    /// Angle of the camera when the current action began.
    side: f32,
    /// The distance of the camera, which goes on while other actions follow.
    glide: Glide,
    /// Offset it heads for, and the seconds that takes.
    goal: [f32; 2],
    image: usize,
    /// Sequence and image of the frame being drawn, until it is traced.
    due: Option<(usize, usize)>,
    trace: String,
    /// What the treatments of the camera did, and why.
    reasons: String,
    pending: Arc<AtomicUsize>,
}

pub fn plugin(directory: PathBuf, wanted: String) -> impl Fn(&mut App) {
    move |app| {
        app.insert_resource(Autopilot)
            .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::ZERO))
            .insert_resource(Recording {
                directory: directory.clone(),
                wanted: wanted.clone(),
                launched: Instant::now(),
                clip: 0,
                action: 0,
                clock: 0.0,
                route: None,
                side: ORIGINAL,
                glide: Glide::default(),
                goal: [0.0; 2],
                image: 0,
                due: None,
                trace: HEADER.into(),
                reasons: study::HEADER.into(),
                pending: Arc::default(),
            })
            .add_systems(Update, (play.in_set(Phase::Edit), trace.after(Phase::Occlude)));
    }
}

fn play(
    mut commands: Commands,
    time: Res<Time>,
    world: Res<LogicalWorld>,
    mut strategy: ResMut<TimeUpdateStrategy>,
    mut recording: ResMut<Recording>,
    (mut tracking, mut azimuth): (ResMut<Tracking>, ResMut<Azimuth>),
    (framing, reach, mut zoom): (Res<Framing>, Res<ZoomSettings>, ResMut<Zoom>),
    mut intent: ResMut<Intent>,
    mut explorer: Single<&mut Explorer>,
    mut exit: MessageWriter<AppExit>,
) {
    let recording = &mut *recording;
    let pending = recording.pending.load(Ordering::Acquire);
    let ready = recording.launched.elapsed() > WARM_UP && pending < BACKLOG;
    let step = if ready { STEP } else { Duration::ZERO };
    *strategy = TimeUpdateStrategy::ManualDuration(step);
    // Nothing moves during a frame without time, and no image is due.
    if time.delta().is_zero() {
        return;
    }
    let Some(clip) = Scene::of(world.0.layout()).clips.get(recording.clip) else {
        if pending == 0 {
            exit.write(AppExit::Success);
        }
        return;
    };
    if !clip.name.contains(&recording.wanted) {
        recording.clip += 1;
        return;
    }
    recording.clock += time.delta_secs();
    intent.direction = Vec2::ZERO;
    // A placement takes no time, so the next action starts on the same frame.
    while let Some(Place(name, x, z)) = clip.actions.get(recording.action) {
        let surface = world.0.map.surface_named(name).expect("clips name real surfaces");
        explorer.footing = Footing { surface: surface.id, position: surface.at(Vec2::new(*x, *z)) };
        tracking.snap();
        recording.action += 1;
    }
    let actions = match clip.actions.get(recording.action) {
        Some(Together(actions)) => actions,
        action => action.map_or(&[][..], std::slice::from_ref),
    };
    let mut done = true;
    for action in actions {
        done &= match action {
            Walk(direction, seconds) => {
                intent.direction = *direction;
                recording.clock >= *seconds
            }
            Follow(surfaces) => {
                let route = recording.route.get_or_insert_with(|| Route::through(&world, surfaces));
                intent.direction = route.direction(explorer.footing.position);
                route.is_done()
            }
            Along(places) => {
                let route = recording.route.get_or_insert_with(|| Route::along(places));
                intent.direction = route.direction(explorer.footing.position);
                route.is_done()
            }
            Wait(seconds) => recording.clock >= *seconds,
            Turn(by, seconds) => {
                let next = azimuth.at(swept(recording.side, *by, recording.clock / seconds));
                azimuth.set_if_neq(next);
                recording.clock >= *seconds
            }
            Action::Zoom(distance, seconds) => {
                let curve = Curve::around(framing.lens(), &reach);
                let to = if *distance > 0.0 { curve.offset_of(*distance) } else { 0.0 };
                recording.goal = [to, *seconds];
                recording.clock >= *seconds
            }
            Place(..) | Together(_) => true,
        };
    }
    let [goal, duration] = recording.goal;
    recording.glide.toward(goal, duration, ARRIVED, time.delta_secs());
    let closer = zoom.at(recording.glide.at);
    zoom.set_if_neq(closer);
    let path = recording.directory.join(clip.name).join(format!("{:04}.png", recording.image));
    recording.due = Some((recording.clip, recording.image));
    recording.image += 1;
    recording.pending.fetch_add(1, Ordering::AcqRel);
    commands.spawn(Screenshot::primary_window()).observe(save(path, recording.pending.clone()));
    if done {
        (recording.action, recording.clock, recording.route) = (recording.action + 1, 0.0, None);
        recording.side = azimuth.degrees();
        if recording.action >= clip.actions.len() {
            info!("{}: {} images", clip.name, recording.image);
            (recording.clip, recording.action, recording.image) = (recording.clip + 1, 0, 0);
            // Every sequence begins from the same view, whichever ones are saved.
            (recording.side, *azimuth) = (ORIGINAL, Azimuth::default());
            (recording.glide, recording.goal) = (Glide::default(), [0.0; 2]);
            *zoom = Zoom::default();
        }
    }
}

/// Adds the frame to the trace, which is saved with the last image of its sequence.
fn trace(
    world: Res<LogicalWorld>,
    explorer: Single<&Explorer>,
    seen: Seen,
    (study, blocks, masses, trial): (Res<Study>, Res<Blocks>, Res<Masses>, Res<StudySettings>),
    masking: Res<OcclusionSettings>,
    mut recording: ResMut<Recording>,
) {
    let Some((clip, image)) = recording.due.take() else {
        return;
    };
    let time = image as f32 * STEP.as_secs_f32();
    let line = seen.line(&world, &explorer, image, time);
    recording.trace.push_str(&line);
    let why = study::line(&study, (&blocks, &masses), &trial, masking.masking(), image, time);
    recording.reasons.push_str(&why);
    if recording.clip == clip {
        return;
    }
    let text = std::mem::replace(&mut recording.trace, HEADER.into());
    let reasons = std::mem::replace(&mut recording.reasons, study::HEADER.into());
    let directory = recording.directory.join(Scene::of(world.0.layout()).clips[clip].name);
    let written = std::fs::create_dir_all(&directory)
        .and_then(|()| std::fs::write(directory.join("trace.csv"), text))
        .and_then(|()| std::fs::write(directory.join("reasons.csv"), reasons));
    if let Err(problem) = written {
        error!("a trace was not saved: {problem}");
    }
}

/// Encodes away from the main thread, which would otherwise wait for every image.
fn save(path: PathBuf, pending: Arc<AtomicUsize>) -> impl FnMut(On<ScreenshotCaptured>) {
    move |captured| {
        let (image, path, pending) = (captured.image.clone(), path.clone(), pending.clone());
        let write = move || -> Result<(), Box<dyn std::error::Error>> {
            std::fs::create_dir_all(path.parent().expect("images live in a directory"))?;
            Ok(image.try_into_dynamic()?.to_rgb8().save(&path)?)
        };
        let task = async move {
            if let Err(problem) = write() {
                error!("an image was not saved: {problem}");
            }
            pending.fetch_sub(1, Ordering::AcqRel);
        };
        AsyncComputeTaskPool::get().spawn(task).detach();
    }
}
