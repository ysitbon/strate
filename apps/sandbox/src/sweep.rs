//! A scripted mode that measures how steady the picture is while the figure moves.
//!
//! Moving changes most pixels for good reasons, so two questions replace "did it change?".
//!
//! - **Does the same walk give the same images?** Each walk is played twice and compared image
//!   by image. Any difference comes from the renderer, not from the movement.
//! - **Do pixels go back and forth?** While the camera creeps by a tenth of a pixel, an edge
//!   crosses a pixel once. A pixel that returns to its former color right away shimmers.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use bevy::prelude::*;
use bevy::time::TimeUpdateStrategy;

use crate::LogicalWorld;
use crate::camera::Tracking;
use crate::diagnostics::Readout;
use crate::explorer::{Autopilot, Explorer, Intent};
use crate::occlusion::Masking;
use crate::region::Region;
use crate::replay::{self, Replay};
use crate::schedule::Phase;
use crate::series::{Frame, Series, Shots, save};
use crate::spots::{Spot, Tour};
use crate::suspects::Suspects;
use crate::variants::{Renderer, Variant};

const STEP: Duration = Duration::from_nanos(1_000_000_000 / 60);
const WARM_UP: Duration = Duration::from_millis(2500);
const FIRST_SETTLE: Duration = Duration::from_millis(1500);
/// Updates before a walk starts. Every transition is shorter than this.
const SETTLE: u32 = 120;
/// Share of the slow speed that moves the picture by about a tenth of a pixel each frame.
const CREEP: f32 = 0.05;
/// Last steps compared when a report is replayed.
const REPLAYED: usize = 180;
/// Images taken after each stop. The camera needs about half a second to settle.
const REST: usize = 40;

const VARIANTS: [Variant; 9] = [
    Variant::new("sightlines", Masking::Sightlines),
    Variant::new("sightlines-no-ssao", Masking::Sightlines).without_ambient_occlusion(),
    Variant::new("sightlines-no-smoothing", Masking::Sightlines).without_smoothing(),
    Variant::new("hybrid", Masking::Hybrid),
    Variant::new("hybrid-no-ssao", Masking::Hybrid).without_ambient_occlusion(),
    Variant::new("hybrid-no-shadows", Masking::Hybrid).without_shadows(),
    Variant::new("hybrid-no-smoothing", Masking::Hybrid).without_smoothing(),
    Variant::new("off", Masking::Off),
    Variant::new("off-no-ssao", Masking::Off).without_ambient_occlusion(),
];

/// A stretch of the walk judged on its own.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Leg {
    name: &'static str,
    /// Along the heading of the place. Negative goes back.
    pace: f32,
    slow: bool,
    images: usize,
}

const LEGS: [Leg; 5] = [
    Leg { name: "creep", pace: CREEP, slow: true, images: 40 },
    Leg { name: "walk", pace: 1.0, slow: false, images: 24 },
    Leg { name: "stop", pace: 0.0, slow: false, images: REST },
    Leg { name: "reverse", pace: -1.0, slow: false, images: 24 },
    Leg { name: "stop again", pace: 0.0, slow: false, images: REST },
];

/// The leg an image belongs to.
fn leg_of(legs: &[Leg], image: usize) -> Option<usize> {
    let mut end = 0;
    legs.iter().position(|leg| {
        end += leg.images;
        image < end
    })
}

#[derive(Resource)]
struct Study {
    directory: PathBuf,
    launched: Instant,
    tour: Tour,
    spots: Vec<Spot>,
    place: usize,
    variant: usize,
    pass: usize,
    updates: u32,
    since: Instant,
    /// Images asked for, then compared, in this pass.
    asked: usize,
    compared: usize,
    legs: Vec<Leg>,
    shots: Shots,
    first_pass: Vec<Frame>,
    /// Consecutive images of each leg in the first pass.
    walks: Vec<Series>,
    /// Both passes against one another.
    twins: Vec<Series>,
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
                pass: 0,
                updates: 0,
                since: Instant::now(),
                asked: 0,
                compared: 0,
                legs: Vec::new(),
                shots: Shots::default(),
                first_pass: Vec::new(),
                walks: Vec::new(),
                twins: Vec::new(),
            })
            .add_systems(Update, play.in_set(Phase::Edit).after(replay::drive));
        println!(
            "| Place | Variant | Leg | Differ between passes | Largest | Shimmer | Largest | Largest change |"
        );
        println!("|---|---|---|---|---|---|---|---|");
    }
}

fn play(
    mut commands: Commands,
    mut study: ResMut<Study>,
    mut replay: Option<ResMut<Replay>>,
    mut strategy: ResMut<TimeUpdateStrategy>,
    mut renderer: Renderer,
    (mut tracking, mut region): (ResMut<Tracking>, ResMut<Region>),
    mut intent: ResMut<Intent>,
    mut explorer: Single<&mut Explorer>,
    mut readout: Single<&mut Visibility, With<Readout>>,
    suspects: Suspects,
    mut exit: MessageWriter<AppExit>,
) {
    let study = &mut *study;
    if study.launched.elapsed() < WARM_UP {
        return;
    }
    let spot = study.spots.get(study.place).filter(|_| replay.is_none());
    let name = match spot {
        Some(spot) => spot.name.as_str(),
        None if replay.is_some() && study.place == 0 => "replay",
        None => {
            exit.write(AppExit::Success);
            return;
        }
    };
    // Everywhere, the reference is enough to find a place.
    let variants =
        if study.tour.everywhere && spot.is_some() { &VARIANTS[..1] } else { &VARIANTS[..] };
    let variant = variants[study.variant];
    if study.updates == 0 {
        study.updates = 1;
        study.since = Instant::now();
        **readout = Visibility::Hidden;
        renderer.show(&variant);
        *strategy = TimeUpdateStrategy::ManualDuration(STEP);
        intent.direction = Vec2::ZERO;
        if let Some(replay) = &mut replay {
            let images = replay.len().min(REPLAYED);
            study.legs = vec![
                Leg { name: "approach", pace: 0.0, slow: false, images },
                Leg { name: "stop", pace: 0.0, slow: false, images: REST },
            ];
            replay.rewind();
        } else if let Some(spot) = spot {
            study.legs = LEGS.to_vec();
            (explorer.footing, explorer.heading) = (spot.footing, spot.heading);
            tracking.snap();
            region.forget();
        }
        if study.pass == 0 {
            let count = study.legs.len();
            study.walks = std::iter::repeat_with(Series::default).take(count).collect();
            study.twins = std::iter::repeat_with(Series::default).take(count).collect();
            study.first_pass.clear();
        }
        return;
    }
    study.updates += 1;
    let images: usize = study.legs.iter().map(|leg| leg.images).sum();
    let ready = match &replay {
        // The first steps lead to the view. Only the last ones are compared.
        Some(replay) if !replay.is_done() => {
            replay.playing().is_some_and(|step| step + REPLAYED >= replay.len())
        }
        Some(_) => {
            *strategy = TimeUpdateStrategy::ManualDuration(STEP);
            true
        }
        None => {
            let compiled = study.place > 0 || study.since.elapsed() > FIRST_SETTLE;
            study.updates > SETTLE && compiled
        }
    };
    if ready && study.asked < images {
        if replay.is_none()
            && let Some(leg) = leg_of(&study.legs, study.asked).map(|i| study.legs[i])
        {
            let heading = spot.map_or(Vec2::ZERO, |spot| spot.heading.normalize_or_zero());
            (intent.direction, intent.slow) = (heading * leg.pace, leg.slow);
        }
        study.shots.take(&mut commands, study.asked);
        study.asked += 1;
    } else if study.asked == images && replay.is_none() {
        intent.direction = Vec2::ZERO;
    }
    while let Some(frame) = study.shots.collect(study.compared) {
        let leg = leg_of(&study.legs, study.compared).expect("every image belongs to a leg");
        if study.pass == 0 {
            study.walks[leg].add(frame.clone());
            study.first_pass.push(frame);
        } else {
            study.twins[leg].compare(&frame, &study.first_pass[study.compared]);
        }
        study.compared += 1;
    }
    if study.compared < images {
        return;
    }
    (study.updates, study.asked, study.compared) = (0, 0, 0);
    study.pass += 1;
    if study.pass < 2 {
        return;
    }
    study.pass = 0;
    if let Some(outcome) = replay.as_ref().and_then(|r| r.outcome()).filter(|_| study.variant == 0)
    {
        eprintln!("replay: {outcome}");
    }
    for (leg, (walk, twin)) in study.legs.iter().zip(study.walks.iter().zip(&study.twins)) {
        let (apart, back) = (twin.changing(), walk.shimmering());
        println!(
            "| {name} | {} | {} | {} | {} | {} | {} | {} |",
            variant.name,
            leg.name,
            apart.pixels,
            apart.largest,
            back.pixels,
            back.largest,
            back.most
        );
        // The figure is back near its start, close enough to name what stands there.
        for (what, cluster) in twin.clusters().iter().take(2).map(|c| ("differ", c)).chain(
            walk.shimmers().iter().take(2).filter(|_| leg.pace.abs() < 1.0).map(|c| ("shimmer", c)),
        ) {
            let pixel = cluster[cluster.len() / 2];
            println!("    {} px {what} at {pixel}: {}", cluster.len(), suspects.under(pixel));
        }
        let path = |what: &str| {
            let leg = leg.name.replace(' ', "-");
            study.directory.join(format!("{name}-{}-{leg}-{what}.png", variant.name))
        };
        if apart.pixels > 0 {
            save(path("differ"), &twin.heat());
        }
        if back.pixels > 0 && leg.pace.abs() < 1.0 {
            save(path("shimmer"), &walk.shimmer_heat());
        }
    }
    study.variant += 1;
    if study.variant == variants.len() {
        (study.variant, study.place) = (0, study.place + 1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_image_belongs_to_one_leg() {
        let images: usize = LEGS.iter().map(|leg| leg.images).sum();
        let mut counts = [0; LEGS.len()];
        (0..images).for_each(|i| counts[leg_of(&LEGS, i).unwrap()] += 1);
        assert_eq!(counts, LEGS.map(|leg| leg.images));
        assert_eq!(leg_of(&LEGS, images), None);
    }
}
