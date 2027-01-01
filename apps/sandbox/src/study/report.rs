//! Says what a treatment did and why, for the label and for the recordings.

use crate::occlusion::Masking;
use crate::study::blocks::{BlockId, Blocks, Obstacle};
use crate::study::system::{Study, StudySettings};
use crate::study::watch::{Stuck, Treatment};

/// Columns of `reasons.csv`, which a recording saves next to its images.
pub const HEADER: &str = "frame,time,treatment,inner,outer,severe,figure_hidden,\
    ground_hidden,figure_left_hidden,ground_left_hidden,neighbors_figure,neighbors_ground,\
    blockers,far,room,cut,stuck\n";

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
    let [figure, ground] = study.watch().loss.map(percent);
    let cone = study.treatment() == Some(Treatment::Cone);
    let mut out = match study.room() {
        Some(room) => format!("indoors, cut at {:+.2} m", room.ceiling),
        None if cone => "everything between the camera and the figure is open".into(),
        None if study.watch().is_severe() => {
            format!("severe: neighbors hide {figure}% of the figure, {ground}% of the ground")
        }
        None => {
            format!("ordinary: neighbors hide {figure}% of the figure, {ground}% of the ground")
        }
    };
    if cone {
        let [[figure, ground], [figure_left, ground_left]] =
            [study.outcome().before, study.outcome().after].map(|shares| shares.map(percent));
        out.push_str(&format!(
            "\nhidden without it: {figure}% of the figure, {ground}% of the ground\
             \nstill hidden: {figure_left}% of the figure, {ground_left}% of the ground"
        ));
        return out;
    }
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
    let treatment = match masking.treatment() {
        Some(Treatment::Removal) => "A",
        Some(Treatment::Cone) => "B",
        None => return format!("{frame},{time:.3},{masking:?}{}\n", ",".repeat(14)),
    };
    let outcome = study.outcome();
    let [inner, outer] = settings.radii;
    let shares = [outcome.before, outcome.after, study.watch().loss];
    let shares: Vec<String> = shares.iter().flatten().map(|s| format!("{s:.3}")).collect();
    let room = study.room();
    format!(
        "{frame},{time:.3},{treatment},{inner},{outer},{},{},{},{},{},{},{}\n",
        study.watch().is_severe(),
        shares.join(","),
        names(blocks, study.watch().blockers()),
        names(blocks, study.watch().far()),
        room.map_or(String::new(), |r| blocks.get(r.wing).name.clone()),
        room.map_or(String::new(), |r| format!("{:.2}", r.ceiling)),
        stuck(study, blocks),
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
        for masking in [Masking::Hybrid, Masking::Removal, Masking::Cone] {
            let line = line(&study, &blocks, &settings, masking, 3, 0.1);
            assert_eq!(commas(&line), commas(HEADER), "{line}");
        }
    }
}
