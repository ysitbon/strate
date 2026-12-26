//! The authored scenes, and what a host needs to know to open one.

/// A scene built from the same engine, controller, and renderer.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Layout {
    /// The playable district of P1, kept as a regression fixture.
    #[default]
    Reference,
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
    pub const ALL: [Self; 1] = [Self::Reference];

    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Reference => "reference",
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
}
