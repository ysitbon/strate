//! The assembled district and the local rules that apply everywhere in it.

use glam::Vec3Swizzles;
use strate_core::building::apply;
use strate_core::space::Spaces;
use strate_core::structure::{Clearance, Structure};
use strate_core::surface::{Footing, WalkMap, WalkPlan};
use strate_core::walk::Body;

use crate::foundry::Works;
use crate::site::Site;
use crate::ways::Ways;
use crate::{docks, foundry, massing, spaces, three_thresholds};

/// The explorer: 1.80 m tall with a 0.35 m movement radius.
pub const BODY: Body = Body { radius: 0.35, height: 1.8, step: 0.35 };

/// Space reserved above every walkable surface before any building is placed.
pub const CLEARANCE: Clearance = Clearance { step: BODY.step, headroom: 2.6 };

/// Elevation of the ground far below the docks.
pub const GROUND: f32 = -48.0;

/// The passage between the middle street terrace and the head of the street.
pub const UPPER_ASCENT: &str = "gate/upper-ascent";

/// Places that can be addressed directly by diagnostics.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Landmark {
    LowerPlaza,
    WestDock,
    UpperNave,
    EastDock,
}

impl Landmark {
    pub const ALL: [Self; 4] = [Self::LowerPlaza, Self::WestDock, Self::UpperNave, Self::EastDock];

    #[must_use]
    pub fn surface_name(self) -> &'static str {
        match self {
            Self::LowerPlaza => "lower-plaza",
            Self::WestDock => "west-dock",
            Self::UpperNave => "upper-nave",
            Self::EastDock => "east-dock",
        }
    }
}

/// Dated states of the foundry. Each one derives from the state before it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Stage {
    Origins,
    Merger,
    Demolition,
    Rebuilding,
}

impl Stage {
    pub const ALL: [Self; 4] = [Self::Origins, Self::Merger, Self::Demolition, Self::Rebuilding];
    /// The district as the explorer finds it.
    pub const PRESENT: Self = Self::Rebuilding;
}

/// Logical state of the district: where one can walk, what is built, and what it encloses.
#[derive(Clone, Debug)]
pub struct District {
    pub map: WalkMap,
    pub structure: Structure,
    /// Rooms and covered places. Everything else is open ground.
    pub spaces: Spaces,
    stage: Stage,
    origins: Origins,
}

/// The shared initial state that every stage starts from.
#[derive(Clone, Debug)]
struct Origins {
    plan: WalkPlan,
    structure: Structure,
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
        docks::lay_out(&mut ways);
        three_thresholds::lay_out(&mut ways);
        foundry::lay_out(&mut ways);
        let mut site = Site::reserving(&ways);
        docks::build(&mut site);
        three_thresholds::build(&mut site);
        foundry::origins(&mut site);
        massing::build(&mut site);
        let (map, structure) = site.assemble(&ways, massing::owns);
        let origins = Origins { plan: ways.plan, structure: structure.clone() };
        let spaces = spaces::of(&map);
        let mut district = Self { map, structure, spaces, stage: Stage::Origins, origins };
        district.set_stage(Stage::PRESENT);
        district
    }

    #[must_use]
    pub fn stage(&self) -> Stage {
        self.stage
    }

    /// Moves the foundry to another date by replaying its interventions from the origins.
    /// Closed passages stay closed.
    ///
    /// # Panics
    ///
    /// Panics when an authored intervention is rejected. The tests of this crate rule that out.
    pub fn set_stage(&mut self, stage: Stage) {
        if stage == self.stage {
            return;
        }
        let Origins { mut plan, mut structure } = self.origins.clone();
        for works in foundry::interventions().iter().take(stage as usize) {
            carry_out(works, &mut plan, &mut structure);
        }
        let mut map = build(&plan);
        map.adopt_access(&self.map);
        self.spaces = spaces::of(&map);
        (self.map, self.structure, self.stage) = (map, structure, stage);
    }

    /// The same footing if its floor still exists, otherwise the West Dock.
    #[must_use]
    pub fn footing_or_dock(&self, footing: Footing) -> Footing {
        match self.map.surface(footing.surface) {
            Some(surface) if surface.boundary.contains(footing.position.xz(), 0.0) => footing,
            _ => self.landmark(Landmark::WestDock),
        }
    }

    #[must_use]
    pub fn landmark(&self, landmark: Landmark) -> Footing {
        let surface = self
            .map
            .surface_named(landmark.surface_name())
            .expect("landmarks are part of every layout");
        Footing { surface: surface.id, position: surface.center() }
    }

    #[must_use]
    pub fn spawn(&self) -> Footing {
        self.landmark(Landmark::LowerPlaza)
    }
}

fn build(plan: &WalkPlan) -> WalkMap {
    plan.clone().build().unwrap_or_else(|e| panic!("walkways: {e}"))
}

/// Applies one intervention together with the walkways it closes and opens.
fn carry_out(works: &Works, plan: &mut WalkPlan, structure: &mut Structure) {
    for name in &works.closes {
        assert!(plan.remove(name), "`{name}` is not a walkway");
    }
    for (surface, neighbor) in &works.opens {
        plan.add(surface.clone());
        plan.link(neighbor, &surface.name);
    }
    let map = build(plan);
    let name = &works.intervention.name;
    if let Err(rejection) = apply(structure, &works.intervention, map.surfaces(), CLEARANCE) {
        let parts = rejection.parts();
        let names: Vec<_> = works
            .intervention
            .added()
            .chain(structure.parts())
            .filter(|p| parts.contains(&p.id))
            .map(|p| p.name.as_str())
            .collect();
        panic!("{name}: {rejection}: {names:#?}");
    }
}
