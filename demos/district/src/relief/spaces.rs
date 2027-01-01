//! Covered ways and the court. Heights are those of the lowest thing overhead.

use strate_core::space::{SpacePlan, Spaces};
use strate_core::surface::WalkMap;

use crate::scale::spaces::plans;

const SKY: f32 = f32::INFINITY;

const SPACES: &[(&str, &[&str], f32)] = &[
    ("street/arch", &["street/arch"], 3.3),
    ("passage/mouth", &["passage/mouth"], 3.0),
    ("passage", &["passage/south", "passage/jog", "passage/niche"], 2.6),
    ("passage/steps", &["passage/steps"], 2.6),
    ("conduit/foot", &["conduit/foot"], 2.9),
    ("conduit/first", &["conduit/first", "conduit/long"], 2.6),
    ("conduit/upper", &["conduit/second", "conduit/short", "conduit/third"], 2.6),
    ("service/alley", &["service/alley"], 2.6),
    ("mill/gate", &["mill/gate"], 2.9),
    ("court/lower", &["court/ascent", "court/lower"], SKY),
    ("court/upper", &["court/middle", "court/upper", "court/lookout"], SKY),
];

pub fn of(map: &WalkMap) -> Spaces {
    let own = SPACES.iter().map(|&(name, floors, height)| SpacePlan {
        name: name.into(),
        floors: floors.iter().map(|f| (*f).into()).collect(),
        height,
        outline: None,
    });
    Spaces::new(map, plans().into_iter().chain(own)).unwrap_or_else(|e| panic!("spaces: {e}"))
}
