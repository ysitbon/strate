//! The measured scenarios from section 8 of ADR-0001, printed as Markdown.
//!
//! Each scenario runs three times in the same process, without VSync.

use std::collections::{BTreeMap, VecDeque};
use std::time::{Duration, Instant};

use bevy::diagnostic::{DiagnosticsStore, SystemInformationDiagnosticsPlugin};
use bevy::prelude::*;
use bevy::render::diagnostic::RenderDiagnosticsPlugin;
use bevy::window::PrimaryWindow;
use district_demo::Stage;
use strate_core::id::SurfaceId;

use crate::LogicalWorld;
use crate::azimuth::{Azimuth, swept};
use crate::camera::{Framing, Orbit, Tracking, ViewMode};
use crate::dissolve::SectionMaterial;
use crate::draws::{self, Draws};
use crate::edits::{show_stage, toggle_passage};
use crate::explorer::{Autopilot, Explorer, Intent};
use crate::measure::Costs;
use crate::projection::Section;
use crate::reveal::Reveal;
use crate::route::Route;
use crate::scenes::Scene;
use crate::schedule::Phase;
use crate::study::Study;
use crate::veil::Candidates;
use crate::zoom::{Curve, Zoom, ZoomSettings};

const PASSES: usize = 3;
/// Seconds given to pipelines and shadows before anything is recorded.
const WARM_UP: f32 = 2.5;
const STILL: f32 = 2.0;
const ORBIT: f32 = 3.0;
/// Seconds of a full turn of the player camera.
const TURN: f32 = 4.0;
/// Seconds to go all the way in, all the way out, and back.
const ZOOM: f32 = 6.0;
/// Seconds between two edits, long enough for the frame time to settle.
const PAUSE: f32 = 0.25;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Scenario {
    Still,
    Turn,
    /// All the way in, then out, then back.
    Zoom,
    /// At rest as close as it gets.
    Close,
    /// The walk, while the camera turns and zooms.
    Everything,
    Orbit,
    Walk,
    Closure,
    Stages,
}

impl Scenario {
    const ALL: [Self; 9] = [
        Self::Still,
        Self::Walk,
        Self::Turn,
        Self::Zoom,
        Self::Close,
        Self::Everything,
        Self::Orbit,
        Self::Closure,
        Self::Stages,
    ];

    /// Edits in one pass. Both sequences end in the state they started from.
    fn edits(self) -> usize {
        match self {
            Self::Closure => 4,
            Self::Stages => 8,
            _ => 0,
        }
    }
}

struct Sample {
    frame: Duration,
    gpu: Option<f64>,
    costs: Costs,
    draws: u32,
    opened: usize,
    /// Parts removed or cut.
    given_way: usize,
    surface: SurfaceId,
}

/// What one pass of a scenario leaves behind.
struct Pass {
    scenario: Scenario,
    samples: Vec<Sample>,
    visible: usize,
    sections: usize,
    meshes: usize,
    materials: usize,
    memory: Option<f64>,
}

#[derive(Resource)]
struct Bench {
    launched: Instant,
    district_ready: Duration,
    first_frame: Option<Duration>,
    warm: bool,
    queue: VecDeque<Scenario>,
    current: Option<Scenario>,
    clock: f32,
    route: Route,
    edits: usize,
    samples: Vec<Sample>,
    passes: Vec<Pass>,
    /// GPU milliseconds of each render pass during the walks.
    gpu_passes: BTreeMap<String, Vec<f64>>,
}

/// `short` leaves out what the masking technique cannot change.
pub fn plugin(launched: Instant, district_ready: Duration, short: bool) -> impl Fn(&mut App) {
    move |app| {
        let scenarios = if short { &Scenario::ALL[..2] } else { &Scenario::ALL[..] };
        let queue = std::iter::repeat_n(scenarios, PASSES).flatten().copied().collect();
        app.add_plugins((RenderDiagnosticsPlugin, SystemInformationDiagnosticsPlugin))
            .add_plugins(draws::plugin)
            .insert_resource(Autopilot)
            .insert_resource(Bench {
                launched,
                district_ready,
                first_frame: None,
                warm: false,
                queue,
                current: None,
                clock: 0.0,
                route: Route::default(),
                edits: 0,
                samples: Vec::new(),
                passes: Vec::new(),
                gpu_passes: BTreeMap::new(),
            })
            .add_systems(Update, drive.in_set(Phase::Edit))
            .add_systems(Last, (record, finish).chain());
    }
}

/// Plays the current scenario, using the same edits and intents as live input.
fn drive(
    time: Res<Time<Real>>,
    mut bench: ResMut<Bench>,
    mut world: ResMut<LogicalWorld>,
    mut mode: ResMut<ViewMode>,
    mut orbit: ResMut<Orbit>,
    (mut tracking, mut azimuth): (ResMut<Tracking>, ResMut<Azimuth>),
    (mut zoom, framing, reach): (ResMut<Zoom>, Res<Framing>, Res<ZoomSettings>),
    mut intent: ResMut<Intent>,
    mut costs: ResMut<Costs>,
    mut explorer: Single<&mut Explorer>,
) {
    let scene = Scene::of(world.0.layout());
    let range = Curve::around(framing.lens(), &reach).range();
    bench.clock += time.delta_secs();
    if !bench.warm {
        bench.warm = bench.clock > WARM_UP;
        return;
    }
    let Some(scenario) = bench.current else {
        let Some(next) = bench.queue.pop_front() else { return };
        bench.current = Some(next);
        (bench.clock, bench.edits) = (0.0, 0);
        mode.set_if_neq(match next {
            Scenario::Orbit | Scenario::Stages => ViewMode::Inspect,
            _ => ViewMode::Player,
        });
        (*orbit, *azimuth) = (scene.overview, Azimuth::default());
        *zoom = Zoom::default().at(if next == Scenario::Close { range[0] } else { 0.0 });
        tracking.snap();
        explorer.footing = world.0.spawn();
        if matches!(next, Scenario::Walk | Scenario::Everything) {
            bench.route = Route::through(&world, scene.walk);
            if let Some(start) = world.0.map.surface_named(scene.walk[0]) {
                explorer.footing.surface = start.id;
                explorer.footing.position = start.center();
            }
        }
        return;
    };
    let due = bench.edits < scenario.edits() && bench.clock > PAUSE * (bench.edits + 1) as f32;
    match scenario {
        Scenario::Still | Scenario::Close => {}
        Scenario::Zoom => *zoom = zoom.at(wave(range, bench.clock / ZOOM)),
        Scenario::Everything => {
            intent.direction = bench.route.direction(explorer.footing.position);
            let start = Azimuth::default().degrees();
            *azimuth = azimuth.at(swept(start, 360.0, (bench.clock / TURN).fract()));
            *zoom = zoom.at(wave(range, bench.clock / ZOOM));
        }
        // From where the figure stands still in the first scenario.
        Scenario::Turn => {
            let start = Azimuth::default().degrees();
            *azimuth = azimuth.at(swept(start, 360.0, bench.clock / TURN));
        }
        Scenario::Orbit => orbit.yaw = scene.overview.yaw + 120.0 * bench.clock / ORBIT,
        Scenario::Walk => {
            intent.direction = bench.route.direction(explorer.footing.position);
        }
        Scenario::Closure if due => {
            bench.edits += 1;
            toggle_passage(&mut world, &explorer, &mut costs)
                .expect("nobody stands in the passage");
        }
        Scenario::Stages if due => {
            let stage = Stage::ALL[bench.edits % Stage::ALL.len()];
            bench.edits += 1;
            show_stage(&mut world, &mut explorer, stage, &mut costs);
        }
        Scenario::Closure | Scenario::Stages => {}
    }
}

/// Offset after a number of cycles: from the framing to the nearest view, to the farthest one, and
/// back.
fn wave([nearest, farthest]: [f32; 2], cycles: f32) -> f32 {
    let height = (cycles * std::f32::consts::TAU).sin();
    if height > 0.0 { nearest * height } else { -farthest * height }
}

fn record(
    mut bench: ResMut<Bench>,
    time: Res<Time<Real>>,
    costs: Res<Costs>,
    (draws, opened, reveal, study): (Res<Draws>, Res<Candidates>, Res<Reveal>, Res<Study>),
    diagnostics: Res<DiagnosticsStore>,
    explorer: Single<&Explorer>,
    sections: Query<&ViewVisibility, With<Section>>,
    meshes: Res<Assets<Mesh>>,
    materials: Res<Assets<StandardMaterial>>,
    painted: Res<Assets<SectionMaterial>>,
) {
    if bench.first_frame.is_none() {
        bench.first_frame = Some(bench.launched.elapsed());
    }
    let Some(scenario) = bench.current else { return };
    if bench.clock == 0.0 {
        return;
    }
    // Top-level spans only, such as `render/ssao/elapsed_gpu`: parents include nested ones.
    let spans = diagnostics.iter().filter(|d| {
        let path = d.path().as_str();
        path.ends_with("/elapsed_gpu") && path.split('/').count() == 3
    });
    let gpu: Vec<(String, f64)> = spans
        .filter_map(|d| Some((d.path().as_str().split('/').nth(1)?.into(), d.measurement()?.value)))
        .collect();
    if scenario == Scenario::Walk {
        for (pass, ms) in &gpu {
            bench.gpu_passes.entry(pass.clone()).or_default().push(*ms);
        }
    }
    bench.samples.push(Sample {
        frame: time.delta(),
        gpu: (!gpu.is_empty()).then(|| gpu.iter().map(|(_, ms)| ms).sum()),
        costs: *costs,
        draws: draws.count(),
        opened: opened.0,
        given_way: reveal.verdicts().len() + study.given_way(),
        surface: explorer.footing.surface,
    });
    let done = match scenario {
        Scenario::Still | Scenario::Close => bench.clock > STILL,
        Scenario::Zoom => bench.clock > ZOOM,
        Scenario::Turn => bench.clock > TURN,
        Scenario::Orbit => bench.clock > ORBIT,
        Scenario::Walk | Scenario::Everything => bench.route.is_done(),
        Scenario::Closure | Scenario::Stages => bench.clock > PAUSE * (scenario.edits() + 1) as f32,
    };
    if done {
        let pass = Pass {
            scenario,
            samples: std::mem::take(&mut bench.samples),
            visible: sections.iter().filter(|v| v.get()).count(),
            sections: sections.iter().count(),
            meshes: meshes.len(),
            materials: materials.len() + painted.len(),
            memory: diagnostics
                .get(&SystemInformationDiagnosticsPlugin::PROCESS_MEM_USAGE)
                .and_then(|d| d.value()),
        };
        info!("{scenario:?}: {:.1} s, {} frames", bench.clock, pass.samples.len());
        bench.passes.push(pass);
        bench.current = None;
    }
}

fn finish(
    bench: Res<Bench>,
    world: Res<LogicalWorld>,
    window: Single<&Window, With<PrimaryWindow>>,
    mut exit: MessageWriter<AppExit>,
) {
    if bench.current.is_some() || !bench.queue.is_empty() || !bench.warm {
        return;
    }
    print(&bench, &world, &window);
    exit.write(AppExit::Success);
}

fn ms(duration: Duration) -> f64 {
    duration.as_secs_f64() * 1000.0
}

/// Value below which the given share of the samples falls.
fn percentile(values: &mut [f64], share: f64) -> f64 {
    values.sort_by(f64::total_cmp);
    values.get(((values.len() - 1) as f64 * share).round() as usize).copied().unwrap_or(f64::NAN)
}

fn print(bench: &Bench, world: &LogicalWorld, window: &Window) {
    let size = window.physical_size();
    println!("resolution {}x{}, present mode {:?}", size.x, size.y, window.present_mode);
    println!("district built in {:.1} ms", ms(bench.district_ready));
    if let Some(first) = bench.first_frame {
        println!("first frame after {:.0} ms", ms(first));
    }
    println!(
        "\n| Scenario | Pass | Frames | Median ms | p95 | p99 | Max | GPU median ms | Draw calls | Visible / all sections | Meshes | Materials | Memory GiB |"
    );
    println!("|---|---|---|---|---|---|---|---|---|---|---|---|---|");
    for (i, pass) in bench.passes.iter().enumerate() {
        let mut frames: Vec<f64> = pass.samples.iter().map(|s| ms(s.frame)).collect();
        let mut gpu: Vec<f64> = pass.samples.iter().filter_map(|s| s.gpu).collect();
        let mut draws: Vec<f64> = pass.samples.iter().map(|s| f64::from(s.draws)).collect();
        let gpu =
            if gpu.is_empty() { "n/a".into() } else { format!("{:.2}", percentile(&mut gpu, 0.5)) };
        let [median, p95, p99, max] = [0.5, 0.95, 0.99, 1.0].map(|s| percentile(&mut frames, s));
        println!(
            "| {:?} | {} | {} | {median:.2} | {p95:.2} | {p99:.2} | {max:.2} | {gpu} | {:.0} | {} / {} | {} | {} | {} |",
            pass.scenario,
            i / (bench.passes.len() / PASSES) + 1,
            frames.len(),
            percentile(&mut draws, 0.5),
            pass.visible,
            pass.sections,
            pass.meshes,
            pass.materials,
            pass.memory.map_or("n/a".into(), |m| format!("{m:.3}")),
        );
    }

    let of = |scenario: Scenario| bench.passes.iter().filter(move |p| p.scenario == scenario);
    println!("\nWalk, all passes:");
    let samples: Vec<&Sample> = of(Scenario::Walk).flat_map(|p| &p.samples).collect();
    let row = |label: &str, read: fn(&Sample) -> f64| {
        let mut values: Vec<f64> = samples.iter().map(|s| read(s)).collect();
        let [median, p95, p99] = [0.5, 0.95, 0.99].map(|s| percentile(&mut values, s));
        println!("- {label}: median {median:.1}, p95 {p95:.1}, p99 {p99:.1}");
    };
    row("movement µs", |s| s.costs.movement.as_secs_f64() * 1e6);
    row("occlusion µs", |s| s.costs.occlusion.as_secs_f64() * 1e6);
    row("preview µs", |s| s.costs.preview.as_secs_f64() * 1e6);
    row("verdicts µs", |s| s.costs.verdicts.as_secs_f64() * 1e6);
    row("parts that give way", |s| s.given_way as f64);
    row("sections given to the shader", |s| s.opened as f64);
    row("draw calls", |s| f64::from(s.draws));
    row("movement candidates", |s| f64::from(s.costs.candidates));
    let moving = [Scenario::Turn, Scenario::Zoom, Scenario::Close, Scenario::Everything];
    for scenario in [Scenario::Still, Scenario::Walk].into_iter().chain(moving) {
        let samples: Vec<&Sample> = of(scenario).flat_map(|p| &p.samples).collect();
        for (name, i) in ["verdicts", "clearance", "occlusion"].into_iter().zip(0..) {
            if samples.is_empty() {
                continue;
            }
            let read = |costs: &Costs| [costs.verdicts, costs.clearance, costs.occlusion][i];
            let mut values: Vec<f64> =
                samples.iter().map(|s| read(&s.costs).as_secs_f64() * 1e6).collect();
            let [median, p95, p99] = [0.5, 0.95, 0.99].map(|s| percentile(&mut values, s));
            println!("- {scenario:?}, {name} µs: median {median:.1}, p95 {p95:.1}, p99 {p99:.1}");
        }
    }
    for (pass, times) in &bench.gpu_passes {
        println!("- GPU {pass}: median {:.3} ms", percentile(&mut times.clone(), 0.5));
    }
    let mut worst = samples;
    worst.sort_by_key(|s| std::cmp::Reverse(s.frame));
    for sample in worst.iter().take(5) {
        let name = world.0.map.surface(sample.surface).map_or("?", |s| &s.name);
        println!("- slow frame: {:.2} ms on {name}", ms(sample.frame));
    }

    for scenario in [Scenario::Closure, Scenario::Stages] {
        println!(
            "\n{scenario:?}, one line per edit: logical ms, projection ms, assembly ms, parts rebuilt"
        );
        for sample in of(scenario).flat_map(|p| &p.samples).filter(|s| !s.costs.edit.is_zero()) {
            let Costs { edit, projection, index, rebuilt, .. } = sample.costs;
            println!("- {:.3}, {:.3}, {:.3}, {rebuilt}", ms(edit), ms(projection), ms(index));
        }
    }
}
