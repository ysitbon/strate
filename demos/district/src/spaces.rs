//! Rooms, halls, and covered passages of the district.
//!
//! Streets, docks, and bridges stay open ground. Heights are measured from the finished floor
//! to the lowest beam above it.

use strate_core::geometry::ConvexPolygon;
use strate_core::space::{SpacePlan, Spaces};
use strate_core::surface::WalkMap;

use crate::ways::rect;

/// Open to the sky.
const SKY: f32 = f32::INFINITY;

/// Name, floors, and clear height.
const SPACES: &[(&str, &[&str], f32)] = &[
    ("nave", &["upper-nave"], 7.4),
    ("pump-room", &["lane/pump-room", "lane/pump-alcove"], 3.4),
    ("porch", &["porch"], 3.2),
    ("gallery", &["gallery"], 2.65),
    ("toll-house/entrance", &["house/recess"], SKY),
    ("toll-house/hall", &["house/hall"], 3.7),
    ("toll-house/lobby", &["house/arch", "house/stair-lobby"], 3.2),
    ("toll-house/lower-stairs", &["house/lower-stairs"], 3.2),
    (
        "toll-house/balcony",
        &["house/upper-landing", "house/balcony", "house/crossing", "house/court-door"],
        2.65,
    ),
    ("toll-house/courtyard", &["house/courtyard"], SKY),
    ("toll-house/arcade", &["house/arcade-door", "house/rear-arcade"], 2.65),
    ("toll-house/upper-stairs", &["house/upper-stairs"], 2.9),
    ("toll-house/loggia", &["house/upper-lobby", "house/loggia"], 2.7),
    ("foundry/loading-bay", &["foundry/loading-bay"], 3.2),
    ("foundry/recess", &["foundry/rebuilt-recess"], 3.2),
];

/// Interiors wider than their floors.
fn outline(name: &str) -> Option<ConvexPolygon> {
    // Pumps stand behind the curb of the alcove.
    (name == "pump-room").then(|| rect(7.25, -12.75, 5.5, 8.5))
}

/// The spaces whose floors exist at the current date.
pub fn of(map: &WalkMap) -> Spaces {
    let built = |floors: &&str| map.surface_named(floors).is_some();
    let plans = SPACES.iter().filter(|(_, floors, _)| floors.iter().all(built));
    let plans = plans.map(|&(name, floors, height)| SpacePlan {
        name: name.into(),
        floors: floors.iter().map(|f| (*f).into()).collect(),
        height,
        outline: outline(name),
    });
    Spaces::new(map, plans).unwrap_or_else(|e| panic!("spaces: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::district::{District, Stage};

    #[test]
    fn every_declared_space_exists_at_some_date() {
        let mut district = District::reference();
        let mut seen = Vec::new();
        for stage in Stage::ALL {
            district.set_stage(stage);
            seen.extend(district.spaces.iter().map(|s| s.name.clone()));
        }
        for (name, ..) in SPACES {
            assert!(seen.iter().any(|s| s == name), "{name} is misspelled or never built");
        }
    }

    /// A clear height is a promise: nothing solid hangs lower over the middle of a room.
    #[test]
    fn nothing_hangs_below_the_declared_height() {
        let mut district = District::reference();
        for stage in Stage::ALL {
            district.set_stage(stage);
            for space in district.spaces.iter() {
                for id in &space.floors {
                    let floor = district.map.surface(*id).unwrap();
                    let at = floor.boundary.center();
                    let level = floor.height_at(at);
                    let (low, high) = (level + 0.4, level + space.height.min(30.0) - 0.05);
                    assert!(
                        !district.structure.solids().blocks_body(at, 0.1, low, high),
                        "{} at {at}, {stage:?}",
                        space.name
                    );
                }
            }
        }
    }
}
