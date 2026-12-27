//! What stands in a volume that has to stay clear.

use std::collections::BTreeSet;

use crate::assembly::is_detail;
use crate::contract::envelope::{Occupant, Reserve};
use crate::geometry::ConvexPolygon;
use crate::id::{PartId, SurfaceId};
use crate::structure::{Part, Structure};
use crate::surface::WalkMap;
use crate::tolerance::JOINT_TOLERANCE;

impl Reserve {
    #[must_use]
    pub fn admits_walkway(&self, surface: SurfaceId) -> bool {
        self.admits.iter().any(|o| match o {
            Occupant::Walkway(name) => SurfaceId::from_name(name) == surface,
            Occupant::Part(_) => false,
        })
    }

    /// Whether a part was admitted by name, or as the plate of an admitted walkway.
    #[must_use]
    pub fn admits_part(&self, part: &Part) -> bool {
        part.surface.is_some_and(|s| self.admits_walkway(s))
            || self.admits.iter().any(|o| match o {
                Occupant::Part(name) => PartId::from_name(name) == part.id,
                Occupant::Walkway(_) => false,
            })
    }

    /// Admitted occupants that do not exist, such as a flight that was renamed.
    pub(super) fn strangers<'a>(
        &'a self,
        structure: &'a Structure,
        map: &'a WalkMap,
    ) -> impl Iterator<Item = &'a str> + 'a {
        self.admits.iter().filter_map(|occupant| {
            let (name, known) = match occupant {
                Occupant::Walkway(name) => (name, map.surface_named(name).is_some()),
                Occupant::Part(name) => (name, structure.part(PartId::from_name(name)).is_some()),
            };
            (!known).then_some(name.as_str())
        })
    }
}

/// Parts that cross a shaft or a protected void without being admitted.
///
/// Neither the role of a part nor a floor on top of it is an excuse, and no part is too thin.
/// A rail or a bracket comes with the admitted part that it is fixed to, if both have the same
/// owner.
#[must_use]
pub fn shaft_blockers(structure: &Structure, reserve: &Reserve) -> BTreeSet<PartId> {
    let Some(clear) = reserve.outline.offset(-JOINT_TOLERANCE) else {
        return BTreeSet::new();
    };
    let levels = (reserve.base + JOINT_TOLERANCE, reserve.top() - JOINT_TOLERANCE);
    super::cover::parts_over(structure, &clear, levels)
        .filter(|part| crosses(part, &clear, levels))
        .filter(|part| !belongs(structure, reserve, part))
        .map(|part| part.id)
        .collect()
}

/// Follows the contacts of a detail through other details of its owner.
fn belongs(structure: &Structure, reserve: &Reserve, part: &Part) -> bool {
    let mut seen = BTreeSet::from([part.id]);
    let mut open = vec![part];
    while let Some(at) = open.pop() {
        if reserve.admits_part(at) {
            return true;
        }
        if is_detail(at) {
            let supports = at.supports.iter().filter_map(|id| structure.part(*id));
            open.extend(supports.filter(|s| s.group == part.group && seen.insert(s.id)));
        }
    }
    false
}

fn crosses(part: &Part, clear: &ConvexPolygon, (low, high): (f32, f32)) -> bool {
    let footprint = part.shape.footprint_between(low, high);
    footprint.is_some_and(|f| f.intersection(clear).is_some())
}
