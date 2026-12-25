//! The assembled district and the local rules that apply everywhere in it.

use strate_core::structure::{Clearance, Structure};
use strate_core::surface::{Footing, WalkMap};
use strate_core::walk::Body;

use crate::docks;
use crate::site::Site;
use crate::ways::Ways;

/// The explorer: 1.80 m tall with a 0.35 m movement radius.
pub const BODY: Body = Body {
    radius: 0.35,
    height: 1.8,
    step: 0.35,
};

/// Space reserved above every walkable surface before any building is placed.
pub const CLEARANCE: Clearance = Clearance {
    step: BODY.step,
    headroom: 2.6,
};

/// Elevation of the ground far below the docks.
pub const GROUND: f32 = -48.0;

/// Places that can be addressed directly by diagnostics.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Landmark {
    LowerPlaza,
    WestDock,
    EastDock,
}

impl Landmark {
    pub const ALL: [Self; 3] = [Self::LowerPlaza, Self::WestDock, Self::EastDock];

    #[must_use]
    pub fn surface_name(self) -> &'static str {
        match self {
            Self::LowerPlaza => "lower-plaza",
            Self::WestDock => "west-dock",
            Self::EastDock => "east-dock",
        }
    }
}

/// Logical state of the district: where one can walk, and what is built.
#[derive(Clone, Debug)]
pub struct District {
    pub map: WalkMap,
    pub structure: Structure,
}

impl District {
    /// Builds the reference layout.
    ///
    /// # Panics
    ///
    /// Panics when the authored layout is inconsistent. The tests of this crate rule that out.
    #[must_use]
    pub fn reference() -> Self {
        let mut ways = Ways::default();
        let mut site = Site::default();
        docks::lay_out(&mut ways);
        docks::build(&mut site);
        let (map, structure) = site.assemble(ways);
        Self { map, structure }
    }

    #[must_use]
    pub fn landmark(&self, landmark: Landmark) -> Footing {
        let surface = self
            .map
            .surface_named(landmark.surface_name())
            .expect("landmarks are part of every layout");
        Footing {
            surface: surface.id,
            position: surface.center(),
        }
    }

    #[must_use]
    pub fn spawn(&self) -> Footing {
        self.landmark(Landmark::LowerPlaza)
    }
}
