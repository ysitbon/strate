//! The floor that must stay drawn: what the figure stands on, and what it touches next.

use bevy::math::Vec3Swizzles;
use bevy::prelude::*;
use strate_core::geometry::closest_on_segment;
use strate_core::id::SurfaceId;
use strate_core::surface::{Footing, WalkMap};

use crate::projection::Section;

/// Reach of the contact patch around the feet, in meters. Slightly more than a body.
const CONTACT: f32 = 0.6;
/// Sections of a touched floor further than this from the feet are ordinary scenery.
const PATCH: f32 = 1.0;

/// Floors under the body. A deck that merely overlaps in plan is never one of them.
#[derive(Clone, Debug, PartialEq)]
pub struct Ground {
    active: SurfaceId,
    feet: Vec3,
    /// Floors across an open portal that the body is touching.
    touched: Vec<SurfaceId>,
}

impl Ground {
    pub fn under(map: &WalkMap, footing: Footing) -> Self {
        let feet = footing.position;
        let touches = |ends: [Vec3; 2]| {
            let (nearest, _) = closest_on_segment(feet.xz(), ends[0].xz(), ends[1].xz());
            nearest.distance(feet.xz()) < CONTACT
        };
        let touched = map
            .exits(footing.surface)
            .filter(|portal| touches(portal.ends))
            .map(|portal| portal.other(footing.surface))
            .collect();
        Self { active: footing.surface, feet, touched }
    }

    /// Whether a section must be drawn in full, whatever it hides.
    pub fn holds(&self, section: &Section) -> bool {
        section.surface.is_some_and(|surface| {
            surface == self.active
                || (self.touched.contains(&surface)
                    && section.bounds.meets_segment(self.feet, self.feet, PATCH))
        })
    }
}
