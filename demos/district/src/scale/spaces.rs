//! Rooms, halls, and covered ways. Everything else is open ground.
//!
//! Heights go from the finished floor to the lowest beam or lintel above any of its floors.

use strate_core::space::{SpacePlan, Spaces};
use strate_core::surface::WalkMap;

const SKY: f32 = f32::INFINITY;

const SPACES: &[(&str, &[&str], f32)] = &[
    ("low/under", &["low/under"], 4.7),
    ("low/turn", &["low/turn"], 14.0),
    ("low/passage", &["low/passage"], 2.65),
    ("residence/entrance", &["residence/porch", "residence/door"], 2.65),
    ("residence/hall", &["residence/hall"], 6.15),
    ("residence/corridor", &["residence/arch", "residence/corridor", "residence/first/foot"], 2.65),
    ("residence/rear", &["residence/rear", "residence/rear-door"], 2.65),
    ("residence/gallery", &["residence/gallery-arch", "residence/gallery"], 2.65),
    (
        "residence/flat/hall",
        &["residence/flat/door", "residence/flat/hall", "residence/flat/inner-door"],
        2.15,
    ),
    ("residence/flat/living", &["residence/flat/living"], 2.95),
    (
        "residence/wash-house",
        &["residence/wash-door", "residence/wash-house", "residence/wash-exit"],
        2.65,
    ),
    ("residence/first/top", &["residence/first/3"], 2.65),
    ("residence/second/top", &["residence/second/5", "residence/exit"], 2.65),
    ("infill/door", &["infill/door"], 2.15),
    ("infill/shop", &["infill/shop"], 3.45),
    ("works/door", &["works/door"], 4.1),
    ("works/nave", &["works/floor", "works/arcade", "works/aisle"], 6.9),
    ("works/gantry", &["works/gantry"], 7.5),
    ("works/catwalk", &["works/head", "works/catwalk", "works/high-door"], 2.65),
    ("court/terrace", &["court/terrace"], SKY),
    ("court", &["court/steps", "court/floor"], SKY),
    ("court/arch", &["court/arch"], 3.3),
    ("high/passage", &["high/passage"], 3.3),
];

/// Stairs repeat from storey to storey: a landing, two flights, and the turn between them.
const STOREYS: [(&str, u8); 5] =
    [("first", 0), ("first", 1), ("first", 2), ("second", 3), ("second", 4)];

pub fn of(map: &WalkMap) -> Spaces {
    Spaces::new(map, plans()).unwrap_or_else(|e| panic!("spaces: {e}"))
}

pub fn plans() -> Vec<SpacePlan> {
    let plan = |name: String, floors: Vec<String>, height: f32| SpacePlan {
        name,
        floors,
        height,
        outline: None,
    };
    let named = SPACES.iter().map(|&(name, floors, height)| {
        plan(name.into(), floors.iter().map(|f| (*f).into()).collect(), height)
    });
    let storeys = STOREYS.iter().map(|(stair, storey)| {
        let base = format!("residence/{stair}/{storey}");
        let floors = ["", "/up", "/half", "/on"].map(|part| format!("{base}{part}"));
        plan(base, floors.into(), 2.65)
    });
    let flights = (0..2).map(|i| {
        let base = format!("works/stairs/{i}");
        let floors = ["up", "half", "on"].map(|part| format!("{base}/{part}"));
        plan(base, floors.into(), if i == 0 { 7.5 } else { 4.0 })
    });
    named.chain(storeys).chain(flights).collect()
}
