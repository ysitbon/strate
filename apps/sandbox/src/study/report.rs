//! Says what a treatment did and why, for the label and for the recordings.

use bevy::prelude::default;

use crate::occlusion::Masking;
use crate::study::blockers::Kept;
use crate::study::blocks::{BlockId, Blocks, Obstacle};
use crate::study::system::{Study, StudySettings};
use crate::study::watch::{Stuck, Treatment};
use crate::verdict::Masses;

/// Parts named on screen in each list.
const LISTED: usize = 6;

/// Columns of `reasons.csv`, which a recording saves next to its images.
pub const HEADER: &str = "frame,time,treatment,inner,outer,severe,figure_hidden,\
    ground_hidden,figure_left_hidden,ground_left_hidden,neighbors_figure,neighbors_ground,\
    blockers,far,room,cut,stuck,steps_hidden,steps_left_hidden,opened,kept\n";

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

fn why(kept: Kept) -> &'static str {
    match kept {
        Kept::Footing => "floor in use or its rail",
        Kept::Route => "part of the route",
        Kept::Beyond => "beyond the cone",
        Kept::Little => "hides little",
    }
}

/// What the cone goes through, then what it leaves in front of the figure or its next steps.
fn decisions(study: &Study, masses: &Masses) -> [String; 2] {
    let ids = masses.assembly.parts();
    let name = |i: usize| masses.structure.part(ids[i]).map_or("", |p| p.name.as_str());
    let [mut opened, mut kept]: [Vec<String>; 2] = default();
    for found in study.findings(masses) {
        let [figure, steps] = study.shares(found.left).map(|s| (s * 100.0).round());
        match found.state {
            Ok(width) => opened.push(format!("{} ({width:?})", name(found.part))),
            Err(reason) if figure + steps > 0.0 => {
                let why = why(reason);
                kept.push(format!("{} ({why}; figure {figure}% steps {steps}%)", name(found.part)));
            }
            Err(_) => {}
        }
    }
    [opened.join("|"), kept.join("|")]
}

/// Two short lines: the state of the exception, then what it concerns.
pub fn summary(study: &Study, blocks: &Blocks, masses: &Masses) -> String {
    let percent = |share: f32| (share * 100.0).round();
    let [figure, ground] = study.watch().loss.map(percent);
    let cone = study.treatment() == Some(Treatment::Cone);
    let mut out = match study.room() {
        Some(room) => format!("indoors, cut at {:+.2} m", room.ceiling),
        None if cone => "only what is in the way opens".into(),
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
             \nstill hidden: {figure_left}% of the figure, {ground_left}% of the ground, \
             {}% of the next steps",
            percent(study.outcome().steps[1])
        ));
        let [opened, kept] = decisions(study, masses);
        for (title, list) in [("open", opened), ("kept", kept)] {
            if !list.is_empty() {
                let lines = list.split('|').take(LISTED).collect::<Vec<_>>().join("\n  ");
                out.push_str(&format!("\n{title}:\n  {lines}"));
            }
        }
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
    (blocks, masses): (&Blocks, &Masses),
    settings: &StudySettings,
    masking: Masking,
    frame: usize,
    time: f32,
) -> String {
    let treatment = match masking.treatment() {
        Some(Treatment::Removal) => "A",
        Some(Treatment::Cone) => "B",
        None => return format!("{frame},{time:.3},{masking:?}{}\n", ",".repeat(18)),
    };
    let outcome = study.outcome();
    let [inner, outer] = settings.radii;
    let shares = [outcome.before, outcome.after, study.watch().loss];
    let shares: Vec<String> = shares.iter().flatten().map(|s| format!("{s:.3}")).collect();
    let room = study.room();
    let [opened, kept] = decisions(study, masses);
    format!(
        "{frame},{time:.3},{treatment},{inner},{outer},{},{},{},{},{},{},{},{:.3},{:.3},{opened},{kept}\n",
        study.watch().is_severe(),
        shares.join(","),
        names(blocks, study.watch().blockers()),
        names(blocks, study.watch().far()),
        room.map_or(String::new(), |r| blocks.get(r.wing).name.clone()),
        room.map_or(String::new(), |r| format!("{:.2}", r.ceiling)),
        stuck(study, blocks),
        outcome.steps[0],
        outcome.steps[1],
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
        let masses = Masses::of(&strate_core::structure::Structure::default(), &[]);
        for masking in [Masking::Hybrid, Masking::Removal, Masking::Cone] {
            let line = line(&study, (&blocks, &masses), &settings, masking, 3, 0.1);
            assert_eq!(commas(&line), commas(HEADER), "{line}");
        }
    }
}
