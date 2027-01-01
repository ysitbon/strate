//! The assembled district and the local rules that apply everywhere in it.

use glam::Vec3Swizzles;
use strate_core::building::apply;
use strate_core::space::Spaces;
use strate_core::structure::{Clearance, Structure};
use strate_core::surface::{Footing, WalkMap, WalkPlan};
use strate_core::walk::Body;

use crate::foundry::Works;
use crate::layout::{Layout, Place};
use crate::program::Program;
use crate::site::Site;
use crate::ways::Ways;
use crate::{docks, foundry, massing, relief, scale, spaces, three_thresholds};

/// The explorer: 1.80 m tall with a 0.35 m movement radius.
pub const BODY: Body = Body { radius: 0.35, height: 1.8, step: 0.35 };

/// Space reserved above every walkable surface before any building is placed.
pub const CLEARANCE: Clearance = Clearance { step: BODY.step, headroom: 2.6 };

/// Elevation of the ground far below the docks.
pub const GROUND: f32 = -48.0;

/// The passage between the middle street terrace and the head of the street.
pub const UPPER_ASCENT: &str = "gate/upper-ascent";

/// Places of the reference layout that can be addressed directly by diagnostics.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Landmark {
    LowerPlaza,
    WestDock,
    UpperNave,
    EastDock,
}

impl Landmark {
    pub const ALL: [Self; 4] = [Self::LowerPlaza, Self::WestDock, Self::UpperNave, Self::EastDock];

    /// The same places, for a host that does not know this layout.
    const PLACES: [Place; 4] = [
        Self::LowerPlaza.place("Lower Plaza"),
        Self::WestDock.place("West Dock"),
        Self::UpperNave.place("Upper Nave"),
        Self::EastDock.place("East Dock"),
    ];

    const fn place(self, label: &'static str) -> Place {
        Place { label, surface: self.surface_name(), at: None }
    }

    #[must_use]
    pub const fn surface_name(self) -> &'static str {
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
    /// What its buildings claim. Empty for a layout older than these contracts.
    pub program: Program,
    layout: Layout,
    history: Option<History>,
}

/// The dated states of a layout, and the one shown.
#[derive(Clone, Debug)]
struct History {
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
    #[must_use]
    pub fn of(layout: Layout) -> Self {
        match layout {
            Layout::Reference => Self::reference(),
            Layout::Scale => {
                let (map, structure, spaces, program) = scale::build();
                Self { map, structure, spaces, program, layout, history: None }
            }
            Layout::Relief => {
                let (map, structure, spaces, program) = relief::build();
                Self { map, structure, spaces, program, layout, history: None }
            }
        }
    }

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
        let history = Some(History { stage: Stage::Origins, origins });
        let program = Program::default();
        let mut district =
            Self { map, structure, spaces, program, layout: Layout::Reference, history };
        district.set_stage(Stage::PRESENT);
        district
    }

    #[must_use]
    pub fn layout(&self) -> Layout {
        self.layout
    }

    /// The date being shown, for a layout that has several.
    #[must_use]
    pub fn stage(&self) -> Option<Stage> {
        self.history.as_ref().map(|h| h.stage)
    }

    /// Moves the foundry to another date by replaying its interventions from the origins.
    /// Closed passages stay closed. A layout with a single date is left as it is.
    ///
    /// # Panics
    ///
    /// Panics when an authored intervention is rejected. The tests of this crate rule that out.
    pub fn set_stage(&mut self, stage: Stage) {
        let Some(history) = self.history.as_mut().filter(|h| h.stage != stage) else {
            return;
        };
        history.stage = stage;
        let Origins { mut plan, mut structure } = history.origins.clone();
        for works in foundry::interventions().iter().take(stage as usize) {
            carry_out(works, &mut plan, &mut structure);
        }
        let mut map = build(&plan);
        map.adopt_access(&self.map);
        self.spaces = spaces::of(&map);
        (self.map, self.structure) = (map, structure);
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

    /// Places to jump to. The first one is where the explorer starts.
    #[must_use]
    pub fn places(&self) -> &'static [Place] {
        match self.layout {
            Layout::Reference => &Landmark::PLACES,
            Layout::Scale => &scale::PLACES,
            Layout::Relief => &relief::PLACES,
        }
    }

    /// # Panics
    ///
    /// Panics when the place belongs to another layout.
    #[must_use]
    pub fn footing(&self, place: &Place) -> Footing {
        let surface = self.map.surface_named(place.surface).expect("places name real surfaces");
        let position = place.at.map_or(surface.center(), |at| surface.at(at.into()));
        Footing { surface: surface.id, position }
    }

    #[must_use]
    pub fn spawn(&self) -> Footing {
        self.footing(&self.places()[0])
    }

    /// The passage that diagnostics close and reopen, with the name shown to a person.
    #[must_use]
    pub fn closable(&self) -> (&'static str, &'static str) {
        match self.layout {
            Layout::Reference => (UPPER_ASCENT, "upper stairs"),
            Layout::Scale => scale::CLOSABLE,
            Layout::Relief => relief::CLOSABLE,
        }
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
