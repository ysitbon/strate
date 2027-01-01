//! A scripted mode that measures how steady the picture is while nothing moves.
//!
//! For each place it takes consecutive images with one part of the renderer switched off at a
//! time, compares them pixel by pixel, and names the parts under the pixels that change. It
//! visits the places of a layout, or the single view of a defect report.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use bevy::prelude::*;
use bevy::time::TimeUpdateStrategy;

use crate::LogicalWorld;
use crate::camera::Tracking;
use crate::diagnostics::Readout;
use crate::explorer::{Autopilot, Explorer};
use crate::occlusion::Masking;
use crate::region::Region;
use crate::replay::{self, Replay};
use crate::schedule::Phase;
use crate::series::{Series, Shots, save};
use crate::spots::{Spot, Tour};
use crate::suspects::Suspects;
use crate::variants::{Clock, Renderer, Variant};

const STEP: Duration = Duration::from_nanos(1_000_000_000 / 60);
/// Largest difference between an uneven frame and an even one, in microseconds. A display that
/// waits for its refresh varies by about this much.
const UNEVEN: u64 = 400;
/// Real time given to pipelines before the first image.
const WARM_UP: Duration = Duration::from_millis(2500);
/// Updates before the first image of a series. Every transition is shorter than this.
const SETTLE: u32 = 150;
/// The first use of a variant compiles its pipelines, which takes real time.
const FIRST_SETTLE: Duration = Duration::from_millis(1500);
/// Consecutive images compared with one another.
const IMAGES: usize = 24;

const HYBRID: Variant = Variant::new("hybrid", Masking::Hybrid);
const OFF: Variant = Variant::new("off", Masking::Off);

const VARIANTS: [Variant; 16] = [
    HYBRID,
    Variant::new("hybrid-uneven", Masking::Hybrid).clock(Clock::Uneven),
    Variant::new("hybrid-no-shadows", Masking::Hybrid).without_shadows(),
    Variant::new("hybrid-no-ssao", Masking::Hybrid).without_ambient_occlusion(),
    Variant::new("dissolve", Masking::Dissolve),
    Variant::new("legacy", Masking::Legacy),
    OFF,
    Variant::new("off-uneven", Masking::Off).clock(Clock::Uneven),
    Variant::new("frozen", Masking::Off).clock(Clock::Frozen),
    Variant::new("no-shadows", Masking::Off).without_shadows(),
    Variant::new("no-ssao", Masking::Off).without_ambient_occlusion(),
    Variant::new("no-prepass", Masking::Off).without_prepass(),
    Variant::new("unlit", Masking::Off).unlit(),
    Variant::new("removal", Masking::Removal),
    Variant::new("sphere", Masking::Sphere),
    Variant::new("projection", Masking::Projection),
];

/// Enough to find a place that changes. The other variants then tell why.
const SURVEY: [Variant; 6] = [HYBRID, VARIANTS[1], OFF, VARIANTS[13], VARIANTS[14], VARIANTS[15]];
/// A jump settles every opening at once. Only the figure still turns for a moment.
const SURVEY_SETTLE: u32 = 75;

#[derive(Resource)]
struct Study {
    directory: PathBuf,
    launched: Instant,
    tour: Tour,
    spots: Vec<Spot>,
    place: usize,
    variant: usize,
    updates: u32,
    since: Instant,
    requested: usize,
    compared: usize,
    shots: Shots,
    series: Series,
}

pub fn plugin(directory: PathBuf, tour: Tour) -> impl Fn(&mut App) {
    move |app| {
        let spots = tour.spots(&app.world().resource::<LogicalWorld>().0);
        app.insert_resource(Autopilot)
            .insert_resource(TimeUpdateStrategy::ManualDuration(STEP))
            .insert_resource(Study {
                directory: directory.clone(),
                launched: Instant::now(),
                tour,
                spots,
                place: 0,
                variant: 0,
                updates: 0,
                since: Instant::now(),
                requested: 0,
                compared: 0,
                shots: Shots::default(),
                series: Series::default(),
            })
            .add_systems(Update, play.in_set(Phase::Edit).after(replay::drive));
        println!(
            "| Place | Variant | Changing pixels | Largest change | Clusters | Largest | Images |"
        );
        println!("|---|---|---|---|---|---|---|");
    }
}

/// Duration of an update. Uneven ones repeat from one run to the next.
fn step(clock: Clock, update: u32) -> Duration {
    match clock {
        Clock::Even => STEP,
        Clock::Frozen if update >= SETTLE / 2 => Duration::ZERO,
        Clock::Frozen => STEP,
        Clock::Uneven => {
            let scattered = u64::from(update.wrapping_mul(2_654_435_769) >> 16);
            STEP - Duration::from_micros(UNEVEN) + Duration::from_micros(scattered % (2 * UNEVEN))
        }
    }
}

fn play(
    mut commands: Commands,
    mut study: ResMut<Study>,
    mut replay: Option<ResMut<Replay>>,
    mut strategy: ResMut<TimeUpdateStrategy>,
    mut renderer: Renderer,
    (mut tracking, mut region): (ResMut<Tracking>, ResMut<Region>),
    mut explorer: Single<&mut Explorer>,
    mut readout: Single<&mut Visibility, With<Readout>>,
    suspects: Suspects,
    mut exit: MessageWriter<AppExit>,
) {
    let study = &mut *study;
    if study.launched.elapsed() < WARM_UP {
        return;
    }
    let survey = study.tour.everywhere && replay.is_none();
    let variants = if survey { &SURVEY[..] } else { &VARIANTS[..] };
    let variant = variants[study.variant];
    let spot = study.spots.get(study.place).filter(|_| replay.is_none());
    let name = match spot {
        Some(spot) => spot.name.as_str(),
        None if replay.is_some() && study.place == 0 => "replay",
        None => {
            exit.write(AppExit::Success);
            return;
        }
    };
    if study.updates == 0 {
        study.since = Instant::now();
        **readout = Visibility::Hidden;
        renderer.show(&variant);
        if let Some(replay) = &mut replay {
            if let Some(outcome) = replay.outcome().filter(|_| study.variant == 0) {
                eprintln!("replay: {outcome}");
            }
            // What gives way may depend on the approach, so each variant walks it again.
            replay.rewind();
        } else if let Some(spot) = spot.filter(|_| study.variant == 0) {
            (explorer.footing, explorer.heading) = (spot.footing, spot.heading);
            tracking.snap();
            region.forget();
        }
        study.updates = 1;
        return;
    }
    if replay.is_some_and(|replay| !replay.is_done()) {
        return;
    }
    study.updates += 1;
    *strategy = TimeUpdateStrategy::ManualDuration(step(variant.clock, study.updates));
    let compiled = study.place > 0 || study.since.elapsed() > FIRST_SETTLE;
    let settle = if survey { SURVEY_SETTLE } else { SETTLE };
    if study.updates > settle && compiled && study.requested < IMAGES {
        study.shots.take(&mut commands, study.requested);
        study.requested += 1;
    }
    while let Some(frame) = study.shots.collect(study.compared) {
        study.series.add(frame);
        study.compared += 1;
    }
    if study.compared < IMAGES {
        return;
    }
    let (series, label) = (std::mem::take(&mut study.series), variant.name);
    let seen = series.changing();
    println!(
        "| {name} | {label} | {} | {} | {} | {} | {} |",
        seen.pixels,
        seen.most,
        seen.clusters,
        seen.largest,
        series.stirred()
    );
    for cluster in series.clusters().iter().take(4) {
        let pixel = cluster[cluster.len() / 2];
        println!("    {} px at {pixel}: {}", cluster.len(), suspects.under(pixel));
    }
    // A survey only keeps what is worth a look.
    if !survey || seen.pixels > 0 {
        save(study.directory.join(format!("{name}-{label}.png")), &series.first);
        save(study.directory.join(format!("{name}-{label}-heat.png")), &series.heat());
    }
    (study.updates, study.requested, study.compared) = (0, 0, 0);
    study.variant += 1;
    if study.variant == variants.len() {
        (study.variant, study.place) = (0, study.place + 1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uneven_frames_vary_around_the_even_one() {
        let steps: Vec<Duration> = (0..500).map(|i| step(Clock::Uneven, i)).collect();
        let mean = steps.iter().sum::<Duration>() / 500;
        assert!(mean.abs_diff(STEP) < Duration::from_micros(40), "{mean:?}");
        let (least, most) = (steps.iter().min().unwrap(), steps.iter().max().unwrap());
        assert!(*most - *least > Duration::from_micros(700));
        assert!(least.abs_diff(STEP) <= Duration::from_micros(UNEVEN));
        assert_eq!(step(Clock::Even, 7), STEP);
        assert_eq!(step(Clock::Frozen, SETTLE), Duration::ZERO);
    }
}
