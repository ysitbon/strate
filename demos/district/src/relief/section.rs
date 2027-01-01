//! Puts the streets behind the scale section, and names what a host needs from them.

use strate_core::space::Spaces;
use strate_core::structure::Structure;
use strate_core::surface::WalkMap;

use super::{north, sink, skyline, south, spaces, streets, viaduct, west};
use crate::layout::Place;
use crate::program::Program;
use crate::scale;
use crate::scale::draft::Draft;
use crate::ways::Ways;

/// Buildings that a cutaway opens.
pub const OWNERS: [&str; 3] = [west::NAME, north::NAME, south::NAME];

/// The gate at the upper end of the conduit, and how to call it.
pub const CLOSABLE: (&str, &str) = (streets::GATE, "conduit gate");

pub const PLACES: [Place; 6] = [
    at("Street bend", "street/bend", [-8.4, -78.6]),
    at("Lower lane", "lane/gully", [-28.2, -81.2]),
    at("Covered passage", "passage/south", [-38.9, -86.0]),
    at("Terraced court", "court/lower", [-29.6, -103.0]),
    at("Roof crossing", "roof/crossing", [-11.2, -86.0]),
    at("Service stair", "service/landing", [-19.2, -72.0]),
];

const fn at(label: &'static str, surface: &'static str, at: [f32; 2]) -> Place {
    Place { label, surface, at: Some(at) }
}

pub fn build() -> (WalkMap, Structure, Spaces, Program) {
    let mut ways = Ways::default();
    scale::lay_out(&mut ways);
    streets::lay_out(&mut ways);
    let mut draft = Draft::reserving(&ways);
    scale::raise(&mut draft);
    sink::clear_ground(&mut draft);
    sink::build(&mut draft);
    viaduct::build(&mut draft);
    south::build(&mut draft);
    west::build(&mut draft);
    north::build(&mut draft);
    skyline::build(&mut draft);
    let Draft { site, program, .. } = draft;
    let (map, structure) = site.assemble(&ways, |_| false);
    let spaces = spaces::of(&map);
    (map, structure, spaces, program)
}
