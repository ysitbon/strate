//! The authored scenes, and what a host needs to know to open one.

use crate::program::STAIRS;
use crate::ways::Steps;

/// A scene built from the same engine, controller, and renderer.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Layout {
    /// The playable district of P1, kept as a regression fixture.
    #[default]
    Reference,
    /// A denser section at human scale, from one street up to another through a building.
    Scale,
    /// The same section, and a loop of sloping streets behind its courtyard.
    Relief,
}

/// A spot that diagnostics can jump to.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    pub label: &'static str,
    pub surface: &'static str,
    /// Plan position. The middle of the surface when absent.
    pub at: Option<[f32; 2]>,
}

impl Layout {
    pub const ALL: [Self; 3] = [Self::Reference, Self::Scale, Self::Relief];

    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Reference => "reference",
            Self::Scale => "scale",
            Self::Relief => "relief",
        }
    }

    /// Steps drawn on a flight that rises this much.
    #[must_use]
    pub fn steps(self, rise: f32) -> Steps {
        match self {
            Self::Reference => Steps::centered(rise),
            Self::Scale | Self::Relief => Steps::built(rise, STAIRS.riser),
        }
    }

    #[must_use]
    pub fn named(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|layout| layout.name() == name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_lead_back_to_their_layout() {
        for layout in Layout::ALL {
            assert_eq!(Layout::named(layout.name()), Some(layout));
        }
        assert_eq!(Layout::named("dense"), None);
        assert_eq!(Layout::default(), Layout::Reference, "P1 stays the default launch");
    }

    #[test]
    fn a_reference_flight_has_ten_risers_and_nine_treads() {
        let steps = Layout::Scale.steps(1.7);
        assert_eq!(steps, Steps { risers: 10, treads: 9 });
        assert!((steps.level(0) - 0.1).abs() < 1e-6 && (steps.level(8) - 0.9).abs() < 1e-6);
        assert_eq!(Layout::Reference.steps(1.7), Steps { risers: 10, treads: 10 });
    }
}
