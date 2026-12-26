//! A scripted mode that saves short sequences as numbered images.
//!
//! Time advances by a fixed step per image, so two runs show the same movement whatever the
//! speed of the machine. Each sequence comes with a trace of what opened, and why.

use std::f32::consts::FRAC_1_SQRT_2;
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
use crate::camera::Tracking;
use crate::explorer::{Autopilot, Explorer, Intent};
use crate::route::Route;
use crate::schedule::Phase;
use crate::trace::{HEADER, Seen};

const STEP: Duration = Duration::from_nanos(1_000_000_000 / 30);
/// Real time given to pipelines before the first image.
const WARM_UP: Duration = Duration::from_millis(2500);
/// Images on their way to the disk before the clock waits for them.
const BACKLOG: usize = 24;

enum Action {
    /// A cut to another place.
    Place(&'static str, f32, f32),
    Walk(Vec2, f32),
    Follow(&'static [&'static str]),
    Wait(f32),
}
use Action::{Follow, Place, Wait, Walk};

struct Clip {
    name: &'static str,
    actions: &'static [Action],
}

const NORTH: Vec2 = Vec2::NEG_Y;
const SOUTH: Vec2 = Vec2::Y;
const EAST: Vec2 = Vec2::X;
const WEST: Vec2 = Vec2::NEG_X;
/// Straight up, then across the screen, at full speed.
const AWAY: Vec2 = Vec2::new(-FRAC_1_SQRT_2, -FRAC_1_SQRT_2);
const LEFT: Vec2 = Vec2::new(-FRAC_1_SQRT_2, FRAC_1_SQRT_2);
const RIGHT: Vec2 = Vec2::new(FRAC_1_SQRT_2, -FRAC_1_SQRT_2);

const CLIPS: &[Clip] = &[
    Clip {
        name: "under-the-bridge",
        actions: &[Place("lane/bend", 3.0, -10.5), Wait(0.4), Walk(SOUTH, 3.0), Wait(0.8)],
    },
    Clip {
        name: "onto-a-hidden-deck",
        actions: &[
            Place("lane/underpass", 3.0, -3.0),
            Wait(1.0),
            Place("great-bridge", 3.0, -3.0),
            Wait(1.0),
            Walk(EAST, 1.5),
        ],
    },
    Clip {
        name: "in-and-out",
        actions: &[
            Place("lane/forecourt", 11.0, 11.0),
            Follow(&["lane/forecourt", "porch", "gallery", "porch", "lane/forecourt"]),
            Wait(0.4),
        ],
    },
    Clip {
        name: "gallery",
        actions: &[
            Place("street/terrace", 22.0, 0.5),
            Follow(&["street/terrace", "gallery", "house/crossing", "house/courtyard"]),
            Wait(0.4),
        ],
    },
    Clip {
        name: "overlapping-structures",
        actions: &[
            Place("lane/undercroft", 12.0, -14.0),
            Follow(&["lane/undercroft", "lane/back-stairs"]),
            Wait(0.4),
        ],
    },
    Clip {
        name: "reversing",
        actions: &[
            Place("lane/underpass", 3.0, -3.0),
            Walk(SOUTH, 0.7),
            Walk(NORTH, 0.7),
            Walk(SOUTH, 0.25),
            Walk(NORTH, 0.25),
            Walk(SOUTH, 0.25),
            Walk(NORTH, 0.7),
            Walk(Vec2::new(-0.6, 0.8), 0.6),
            Walk(Vec2::new(0.6, -0.8), 0.6),
            Wait(0.6),
        ],
    },
    Clip {
        name: "still-at-a-boundary",
        actions: &[
            Place("street/terrace", 23.5, 0.5),
            Wait(1.2),
            Walk(EAST, 0.07),
            Wait(0.8),
            Walk(WEST, 0.07),
            Wait(1.2),
        ],
    },
    Clip {
        // Taps toward the wall at the back, as a person does.
        name: "toward-a-rear-wall",
        actions: &[
            Place("foundry/rebuilt-recess", -29.0, -2.0),
            Walk(WEST, 0.4),
            Wait(0.7),
            Walk(EAST, 0.35),
            Walk(WEST, 0.9),
            Wait(0.7),
            Walk(AWAY, 0.5),
            Wait(0.5),
        ],
    },
    Clip {
        name: "beside-a-cornice",
        actions: &[
            Place("foundry-street/terrace", -26.2, -2.7),
            Walk(LEFT, 0.35),
            Wait(0.8),
            Walk(RIGHT, 0.2),
            Walk(WEST, 0.7),
            Wait(0.8),
        ],
    },
    Clip {
        name: "foundry-street",
        actions: &[
            Place("foundry-street/upper-flight", -22.0, -5.0),
            Follow(&["foundry-street/upper-flight", "upper-nave"]),
            Wait(0.4),
        ],
    },
    Clip {
        name: "toll-house",
        actions: &[
            Place("lower-plaza", 24.0, 20.0),
            Follow(&[
                "lower-plaza",
                "house/hall",
                "house/stair-lobby",
                "house/upper-landing",
                "house/courtyard",
                "house/rear-arcade",
            ]),
            Wait(0.4),
        ],
    },
    Clip {
        name: "hesitating-at-a-door",
        actions: &[
            Place("house/hall", 36.0, 18.0),
            Wait(0.6),
            Walk(NORTH, 0.9),
            Walk(SOUTH, 0.3),
            Walk(NORTH, 0.3),
            Walk(SOUTH, 0.9),
            Wait(1.2),
        ],
    },
];

#[derive(Resource)]
struct Recording {
    directory: PathBuf,
    launched: Instant,
    clip: usize,
    action: usize,
    /// Seconds spent in the current action.
    clock: f32,
    route: Option<Route>,
    image: usize,
    /// Sequence and image of the frame being drawn, until it is traced.
    due: Option<(usize, usize)>,
    trace: String,
    pending: Arc<AtomicUsize>,
}

pub fn plugin(directory: PathBuf) -> impl Fn(&mut App) {
    move |app| {
        app.insert_resource(Autopilot)
            .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::ZERO))
            .insert_resource(Recording {
                directory: directory.clone(),
                launched: Instant::now(),
                clip: 0,
                action: 0,
                clock: 0.0,
                route: None,
                image: 0,
                due: None,
                trace: HEADER.into(),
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
    mut tracking: ResMut<Tracking>,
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
    let Some(clip) = CLIPS.get(recording.clip) else {
        if pending == 0 {
            exit.write(AppExit::Success);
        }
        return;
    };
    recording.clock += time.delta_secs();
    intent.direction = Vec2::ZERO;
    // A placement takes no time, so the next action starts on the same frame.
    while let Some(Place(name, x, z)) = clip.actions.get(recording.action) {
        let surface = world.0.map.surface_named(name).expect("clips name real surfaces");
        explorer.footing = Footing { surface: surface.id, position: surface.at(Vec2::new(*x, *z)) };
        tracking.snap();
        recording.action += 1;
    }
    let done = match clip.actions.get(recording.action) {
        Some(Walk(direction, seconds)) => {
            intent.direction = *direction;
            recording.clock >= *seconds
        }
        Some(Follow(surfaces)) => {
            let route = recording.route.get_or_insert_with(|| Route::through(&world, surfaces));
            intent.direction = route.direction(explorer.footing.position);
            route.is_done()
        }
        Some(Wait(seconds)) => recording.clock >= *seconds,
        Some(Place(..)) | None => true,
    };
    let path = recording.directory.join(clip.name).join(format!("{:04}.png", recording.image));
    recording.due = Some((recording.clip, recording.image));
    recording.image += 1;
    recording.pending.fetch_add(1, Ordering::AcqRel);
    commands.spawn(Screenshot::primary_window()).observe(save(path, recording.pending.clone()));
    if done {
        (recording.action, recording.clock, recording.route) = (recording.action + 1, 0.0, None);
        if recording.action >= clip.actions.len() {
            info!("{}: {} images", clip.name, recording.image);
            (recording.clip, recording.action, recording.image) = (recording.clip + 1, 0, 0);
        }
    }
}

/// Adds the frame to the trace, which is saved with the last image of its sequence.
fn trace(
    world: Res<LogicalWorld>,
    explorer: Single<&Explorer>,
    seen: Seen,
    mut recording: ResMut<Recording>,
) {
    let Some((clip, image)) = recording.due.take() else {
        return;
    };
    let line = seen.line(&world, &explorer, image, image as f32 * STEP.as_secs_f32());
    recording.trace.push_str(&line);
    if recording.clip == clip {
        return;
    }
    let text = std::mem::replace(&mut recording.trace, HEADER.into());
    let directory = recording.directory.join(CLIPS[clip].name);
    let written = std::fs::create_dir_all(&directory)
        .and_then(|()| std::fs::write(directory.join("trace.csv"), text));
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

#[cfg(test)]
mod tests {
    use super::*;
    use district_demo::District;

    #[test]
    fn every_clip_starts_on_a_real_floor_and_follows_an_existing_route() {
        let world = LogicalWorld(District::reference());
        for clip in CLIPS {
            for action in clip.actions {
                match action {
                    Place(name, x, z) => {
                        let surface = world.0.map.surface_named(name).expect(name);
                        let at = Vec2::new(*x, *z);
                        assert!(
                            surface.boundary.contains(at, 0.0),
                            "{}: {name} at {at}",
                            clip.name
                        );
                    }
                    Follow(surfaces) => {
                        for leg in surfaces.windows(2) {
                            assert!(!Route::through(&world, leg).is_done(), "{leg:?}");
                        }
                    }
                    Walk(..) | Wait(_) => {}
                }
            }
        }
    }
}
