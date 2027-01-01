//! Says what a treatment did and why, for the label and for the recordings.

use crate::occlusion::Masking;
use crate::study::blocks::{BlockId, Blocks, Obstacle};
use crate::study::radial::Variant;
use crate::study::system::{Study, StudySettings};
use crate::study::watch::{Stuck, Treatment};

/// Columns of `reasons.csv`, which a recording saves next to its images.
pub const HEADER: &str = "frame,time,treatment,variant,inner,outer,opening,severe,figure_hidden,\
    ground_hidden,figure_left_hidden,ground_left_hidden,neighbors_figure,neighbors_ground,\
    blockers,far,room,cut,stuck,missed\n";

fn names(blocks: &Blocks, ids: impl Iterator<Item = BlockId>) -> String {
    ids.map(|id| blocks.get(id).name.as_str()).collect::<Vec<_>>().join("|")
}

fn stuck(study: &Study, blocks: &Blocks) -> String {
    let describe = |(stuck, why): (Stuck, Option<Obstacle>)| match (stuck, why) {
        (Stuck::Kept(id), Some(why)) => {
            format!("{} ({})", blocks.get(id).name, reason(why))
        }
        (Stuck::Kept(id), None) => blocks.get(id).name.clone(),
        (Stuck::Ground, _) => "ground".into(),
        (Stuck::Walls, _) => "walls of the room".into(),
        (Stuck::Remains, _) => "supports or small pieces".into(),
    };
    study.stuck().map(describe).collect::<Vec<_>>().join("|")
}

fn reason(why: Obstacle) -> &'static str {
    match why {
        Obstacle::Floor => "holds the floor in use",
        Obstacle::Support => "carries the floor in use",
        Obstacle::Building => "carries a building",
    }
}

/// Two short lines: the state of the exception, then what it concerns.
pub fn summary(study: &Study, blocks: &Blocks) -> String {
    let percent = |share: f32| (share * 100.0).round();
    let outcome = study.outcome();
    let [figure, ground] = study.watch().loss.map(percent);
    let mut out = match study.room() {
        Some(room) => format!("indoors, cut at {:+.2} m", room.ceiling),
        None if study.watch().is_severe() => {
            format!("severe: neighbors hide {figure}% of the figure, {ground}% of the ground")
        }
        None => {
            format!("ordinary: neighbors hide {figure}% of the figure, {ground}% of the ground")
        }
    };
    let blockers = names(blocks, study.watch().blockers());
    if !blockers.is_empty() {
        out.push_str(&format!("\nblockers: {blockers}"));
    }
    let far = names(blocks, study.watch().far());
    if !far.is_empty() {
        out.push_str(&format!("\nremoved further away: {far}"));
    }
    let stuck = stuck(study, blocks);
    if !stuck.is_empty() {
        out.push_str(&format!("\nunresolved: {stuck}"));
    }
    if outcome.missed {
        out.push_str("\nunresolved: the opening misses the blocker");
    }
    out
}

/// One line of `reasons.csv`.
pub fn line(
    study: &Study,
    blocks: &Blocks,
    settings: &StudySettings,
    masking: Masking,
    frame: usize,
    time: f32,
) -> String {
    let (treatment, variant) = match masking.treatment() {
        Some(Treatment::Removal) => ("A", ""),
        Some(Treatment::Reveal(Variant::Sphere)) => ("B", "sphere"),
        Some(Treatment::Reveal(Variant::Projected)) => ("B", "projected"),
        None => return format!("{frame},{time:.3},{masking:?}{}\n", ",".repeat(17)),
    };
    let outcome = study.outcome();
    let [inner, outer] = settings.radii;
    let opening = study.radial().map_or(0.0, |r| r.weight);
    let shares = [outcome.before, outcome.after, study.watch().loss];
    let shares: Vec<String> = shares.iter().flatten().map(|s| format!("{s:.3}")).collect();
    let room = study.room();
    format!(
        "{frame},{time:.3},{treatment},{variant},{inner},{outer},{opening:.3},{},{},{},{},{},{},{},{}\n",
        study.watch().is_severe(),
        shares.join(","),
        names(blocks, study.watch().blockers()),
        names(blocks, study.watch().far()),
        room.map_or(String::new(), |r| blocks.get(r.wing).name.clone()),
        room.map_or(String::new(), |r| format!("{:.2}", r.ceiling)),
        stuck(study, blocks),
        outcome.missed,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_line_has_the_columns_of_the_header() {
        let commas = |line: &str| line.matches(',').count();
        let (study, blocks, settings) =
            (Study::default(), Blocks::default(), StudySettings::default());
        for masking in [Masking::Hybrid, Masking::Removal, Masking::Sphere, Masking::Projection] {
            let line = line(&study, &blocks, &settings, masking, 3, 0.1);
            assert_eq!(commas(&line), commas(HEADER), "{line}");
        }
    }
}
