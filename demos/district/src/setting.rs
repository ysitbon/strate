//! What the places of a layout are to a person: inside a building or out in the street, and built
//! or ground.
//!
//! A covered lane and a corridor have the same shape. Only their use tells them apart, so it is
//! declared here. These facts change nothing in the geometry.

use strate_core::id::{GroupId, SurfaceId};
use strate_core::space::Space;

use crate::district::District;
use crate::layout::Layout;

/// Spaces that one enters. Every other covered place is a public way under a building. A name
/// that ends with a slash stands for all the spaces that begin with it.
const ENTERED: &[&str] = &[
    "residence/",
    "infill/",
    "works/",
    "nave",
    "pump-room",
    "toll-house/hall",
    "toll-house/lobby",
    "toll-house/lower-stairs",
    "toll-house/balcony",
    "toll-house/arcade",
    "toll-house/upper-stairs",
    "toll-house/loggia",
];

/// Owners of the ground: streets, docks, retaining walls and hillsides. None of them is a
/// building that could be taken away.
const SCALE_GROUND: &[&str] = &["ground", "court"];
const RELIEF_GROUND: &[&str] =
    &["ground", "court", "hill", "sink", "embankment", "rim-wall", "flume"];
const REFERENCE_GROUND: &[&str] = &[
    "ground",
    "lower-plaza",
    "west-dock",
    "east-dock",
    "upper-nave",
    "lane-works",
    "street-works",
    "quay-works",
    "step-street",
    "nave-ramp",
    "city/south-wall",
    "city/east-wall",
    "city/shaft-wall",
];

impl District {
    /// The room that a floor belongs to, or nothing out in the streets, covered or not.
    #[must_use]
    pub fn room(&self, floor: SurfaceId) -> Option<&Space> {
        let entered = |space: &&Space| {
            ENTERED.iter().any(|name| match name.ends_with('/') {
                true => space.name.starts_with(name),
                false => space.name == *name,
            })
        };
        self.spaces.of_floor(floor).filter(entered)
    }

    /// Owners whose parts are ground.
    pub fn ground(&self) -> impl Iterator<Item = GroupId> + use<> {
        let owners = match self.layout() {
            Layout::Reference => REFERENCE_GROUND,
            Layout::Scale => SCALE_GROUND,
            Layout::Relief => RELIEF_GROUND,
        };
        owners.iter().map(|name| GroupId::from_name(name))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rooms_have_a_ceiling_and_covered_lanes_are_outside() {
        for layout in Layout::ALL {
            let district = District::of(layout);
            for surface in district.map.surfaces() {
                let Some(room) = district.room(surface.id) else { continue };
                assert!(room.height.is_finite(), "{} is open to the sky", room.name);
            }
        }
        let relief = District::of(Layout::Relief);
        let room = |floor: &str| relief.room(relief.map.surface_named(floor).unwrap().id).is_some();
        for lane in ["street/arch", "passage/south", "conduit/long", "service/alley", "mill/gate"] {
            assert!(!room(lane), "{lane} is a public way");
        }
        for lane in ["low/under", "low/passage", "high/passage", "court/arch", "roof/crossing"] {
            assert!(!room(lane), "{lane} is a public way");
        }
        for floor in ["residence/hall", "infill/shop", "works/floor", "residence/flat/living"] {
            assert!(room(floor), "{floor} is a room");
        }
    }

    #[test]
    fn every_name_is_used() {
        let districts = Layout::ALL.map(District::of);
        for name in ENTERED {
            let used = |d: &District| {
                let own = |s: &Space| s.name == *name || s.name.starts_with(name);
                d.spaces.iter().any(own)
            };
            assert!(districts.iter().any(used), "{name}");
        }
        for district in &districts {
            for (n, owner) in district.ground().enumerate() {
                let own = district.structure.parts().any(|p| p.group == owner);
                assert!(own, "{:?}, owner {n}", district.layout());
                let declared = |e: &strate_core::contract::Envelope| e.owner() == owner;
                assert!(
                    !district.program.envelopes.iter().any(declared),
                    "a building is no ground"
                );
            }
        }
    }
}
