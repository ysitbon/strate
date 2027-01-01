//! Puts the section together, and names what a host needs from it.

use strate_core::space::Spaces;
use strate_core::structure::Structure;
use strate_core::surface::WalkMap;

use super::draft::Draft;
use super::{court, houses, infill, residence, skyline, spaces, streets, works};
use crate::layout::Place;
use crate::program::Program;
use crate::ways::Ways;

/// Buildings that a cutaway opens.
pub const OWNERS: [&str; 3] = [residence::NAME, works::NAME, "infill"];

/// The door between the residence and the upper street, and how to call it.
pub const CLOSABLE: (&str, &str) = ("gate/upper-door", "upper door");

pub const PLACES: [Place; 6] = [
    at("Lower street", "low/east", [38.0, 3.5]),
    at("Residence door", "low/street", [4.5, 2.6]),
    at("Works hall", "works/floor", [-29.0, 6.0]),
    at("Courtyard", "court/floor", [-3.5, -35.0]),
    at("Upper street", "high/forecourt", [-18.0, -18.0]),
    at("Belvedere", "high/belvedere", [13.0, 9.6]),
];

const fn at(label: &'static str, surface: &'static str, at: [f32; 2]) -> Place {
    Place { label, surface, at: Some(at) }
}

/// Every walkway of the section. Another layout may go on from them.
pub fn lay_out(ways: &mut Ways) {
    streets::lay_out(ways);
    residence::lay_out(ways);
    infill::lay_out(ways);
    works::lay_out(ways);
    court::lay_out(ways);
}

/// Everything that stands around them.
pub fn raise(draft: &mut Draft) {
    skyline::build(draft);
    streets::build(draft);
    residence::build(draft);
    infill::build(draft);
    works::build(draft);
    court::build(draft);
    houses::build(draft);
}

pub fn build() -> (WalkMap, Structure, Spaces, Program) {
    let mut ways = Ways::default();
    lay_out(&mut ways);
    let mut draft = Draft::reserving(&ways);
    raise(&mut draft);
    let Draft { site, program, .. } = draft;
    let (map, structure) = site.assemble(&ways, |_| false);
    let spaces = spaces::of(&map);
    (map, structure, spaces, program)
}
