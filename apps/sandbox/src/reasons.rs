//! Why every part of a view stands, ends lower, or is gone, as a table for a defect report.

use std::collections::BTreeMap;
use std::fmt::Write;

use strate_core::structure::Structure;

use crate::verdict::{Masses, Proposal, Treatment, Verdict, Verdicts};

const COLUMNS: &str = "part,role,building,host,touches,base,top,asked,decision,reason";

fn manner(verdict: Verdict) -> String {
    match verdict.treatment {
        Treatment::Hidden => "gone".into(),
        Treatment::CutAt(level) => format!("cut at {level:.2}"),
        Treatment::CutAlongFloors => "cut along the floors".into(),
    }
}

/// One line for each part that a rule named, with everything that was asked for it in order.
/// The last word may come from a part it touches, so those are listed too.
pub fn table(
    structure: &Structure,
    masses: &Masses,
    verdicts: &Verdicts,
    log: &[Proposal],
) -> String {
    let assembly = &masses.assembly;
    let part = |i: usize| structure.part(assembly.parts()[i]);
    let name = |i: usize| part(i).map_or("?", |p| p.name.as_str());
    let mut asked: BTreeMap<usize, Vec<String>> = BTreeMap::new();
    for proposal in log {
        let what = proposal.verdict.map_or("whole".into(), manner);
        let line = format!("{}: {what}", proposal.rule);
        let lines = asked.entry(proposal.part).or_default();
        if !lines.contains(&line) {
            lines.push(line);
        }
    }
    let mut out = format!("{COLUMNS}\n");
    for (i, asked) in asked {
        let Some(own) = part(i) else { continue };
        let bounds = own.shape.bounds();
        let building = masses.building(own.id).map_or("", |b| masses.name_of(b));
        let host = if assembly.host(i) == i { "" } else { name(assembly.host(i)) };
        let touches: Vec<&str> = assembly.supports(i).map(name).collect();
        let verdict = verdicts.get(&own.id);
        let _ = writeln!(
            out,
            "{},{:?},{building},{host},{},{:.2},{:.2},{},{},{}",
            own.name,
            own.role,
            touches.join(" "),
            bounds.min.y,
            bounds.max.y,
            asked.join("; "),
            verdict.map_or("whole".into(), |v| manner(*v)),
            verdict.map_or(String::new(), |v| format!("{:?}", v.reason)),
        );
    }
    out
}
