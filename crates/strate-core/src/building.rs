//! Explicit transformations of a structure: additions, removals, cuts, and mergers.

use std::collections::BTreeSet;
use std::fmt;

use crate::geometry::Bounds;
use crate::id::PartId;
use crate::structure::{Clearance, Era, Part, Role, Structure, obstructions};
use crate::surface::Surface;
use crate::tolerance::JOINT_TOLERANCE;

#[derive(Clone, Debug, PartialEq)]
pub enum Change {
    Add(Part),
    Remove(PartId),
    /// Removes the material inside an axis-aligned region. Fragments keep the original
    /// owner and derive their identity from the part and the side they come from.
    Cut {
        part: PartId,
        region: Bounds,
    },
}

/// Conditions under which two buildings count as one.
#[derive(Clone, Debug, PartialEq)]
pub struct Merger {
    /// One core in each building.
    pub cores: [PartId; 2],
    /// Beams that must reach both cores, directly or through one abutment each.
    pub carriers: Vec<PartId>,
    /// Floors shared by both sides.
    pub floors: Vec<PartId>,
    /// Former exterior walls opened by this intervention.
    pub opened: Vec<PartId>,
}

/// One dated operation on a site.
#[derive(Clone, Debug, PartialEq)]
pub struct Intervention {
    pub name: String,
    pub era: Era,
    pub changes: Vec<Change>,
    pub merger: Option<Merger>,
}

impl Intervention {
    pub fn added(&self) -> impl Iterator<Item = &Part> + '_ {
        self.changes.iter().filter_map(|change| match change {
            Change::Add(part) => Some(part),
            _ => None,
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Rejection {
    UnknownPart(PartId),
    DuplicatePart(PartId),
    /// The region misses the part, or the part is not aligned with the cut axes.
    InvalidCut(PartId),
    /// Parts left without a chain of contacts to a foundation.
    Unsupported(Vec<PartId>),
    /// Added parts that intrude into reserved walking space.
    Obstructs(Vec<PartId>),
    IncompleteMerger(&'static str),
}

impl Rejection {
    /// Parts that caused the rejection.
    #[must_use]
    pub fn parts(&self) -> &[PartId] {
        match self {
            Self::UnknownPart(id) | Self::DuplicatePart(id) | Self::InvalidCut(id) => {
                std::slice::from_ref(id)
            }
            Self::Unsupported(ids) | Self::Obstructs(ids) => ids,
            Self::IncompleteMerger(_) => &[],
        }
    }
}

impl fmt::Display for Rejection {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownPart(id) => write!(f, "{id:?} does not exist"),
            Self::DuplicatePart(id) => write!(f, "{id:?} already exists"),
            Self::InvalidCut(id) => write!(f, "the cut does not apply to {id:?}"),
            Self::Unsupported(ids) => write!(f, "{} parts would lose their support", ids.len()),
            Self::Obstructs(ids) => write!(f, "{} parts would block a passage", ids.len()),
            Self::IncompleteMerger(reason) => write!(f, "incomplete merger: {reason}"),
        }
    }
}

impl std::error::Error for Rejection {}

/// Applies one intervention, or leaves the structure untouched and explains why not.
///
/// `reserved` lists the surfaces whose walking space must stay clear.
pub fn apply(
    structure: &mut Structure,
    intervention: &Intervention,
    reserved: &[Surface],
    clearance: Clearance,
) -> Result<(), Rejection> {
    // Validate on a private copy. Readers only ever see the previous or the accepted state.
    let mut staged = structure.clone();
    let mut affected = BTreeSet::new();
    let mut added = BTreeSet::new();
    for change in &intervention.changes {
        match change {
            Change::Add(part) => {
                if staged.part(part.id).is_some() {
                    return Err(Rejection::DuplicatePart(part.id));
                }
                added.insert(part.id);
                staged.insert(part.clone());
                affected.extend(staged.touching(&part.shape.bounds()));
            }
            Change::Remove(id) => {
                let part = staged.remove(*id).ok_or(Rejection::UnknownPart(*id))?;
                added.remove(id);
                affected.extend(staged.touching(&part.shape.bounds()));
            }
            Change::Cut { part: id, region } => {
                let part = staged.part(*id).ok_or(Rejection::UnknownPart(*id))?;
                if !part.shape.is_axis_aligned() {
                    return Err(Rejection::InvalidCut(*id));
                }
                let fragments = part.shape.subtract(region).ok_or(Rejection::InvalidCut(*id))?;
                let part = part.clone();
                staged.remove(*id);
                for (side, shape) in fragments {
                    let name = format!("{}/{side}", part.name);
                    let fragment = Part {
                        id: PartId::from_name(&name),
                        name,
                        shape,
                        supports: Vec::new(),
                        ..part.clone()
                    };
                    if staged.part(fragment.id).is_some() {
                        return Err(Rejection::DuplicatePart(fragment.id));
                    }
                    staged.insert(fragment);
                }
                affected.extend(staged.touching(&part.shape.bounds()));
            }
        }
    }
    let affected: Vec<_> = affected.into_iter().collect();
    staged.resolve_supports(&affected);

    // The most specific reason comes first.
    if let Some(merger) = &intervention.merger {
        check_merger(structure, &staged, merger)?;
    }
    let unsupported = staged.unsupported();
    if !unsupported.is_empty() {
        return Err(Rejection::Unsupported(unsupported));
    }
    let blocking: BTreeSet<_> = reserved
        .iter()
        .flat_map(|s| obstructions(&staged, s, clearance))
        .filter(|id| added.contains(id))
        .collect();
    if !blocking.is_empty() {
        return Err(Rejection::Obstructs(blocking.into_iter().collect()));
    }
    *structure = staged;
    Ok(())
}

fn check_merger(before: &Structure, after: &Structure, merger: &Merger) -> Result<(), Rejection> {
    let part = |id: &PartId| after.part(*id).ok_or(Rejection::UnknownPart(*id));
    let [left, right] = [part(&merger.cores[0])?, part(&merger.cores[1])?];
    if left.group == right.group {
        return Err(Rejection::IncompleteMerger("both cores have the same owner"));
    }
    if merger.floors.is_empty() {
        return Err(Rejection::IncompleteMerger("no shared floor"));
    }
    if merger.opened.is_empty() {
        return Err(Rejection::IncompleteMerger("no wall was opened"));
    }
    for id in &merger.opened {
        // A cut replaces the wall with fragments, so the original identity must be gone.
        if before.part(*id).is_none() || after.part(*id).is_some() {
            return Err(Rejection::IncompleteMerger("a wall is still closed"));
        }
    }
    let touches = |a: &Part, b: &Part| a.shape.separation(&b.shape) <= JOINT_TOLERANCE;
    let anchored = |carrier: &Part, core: &Part| {
        touches(carrier, core)
            || carrier
                .supports
                .iter()
                .filter_map(|s| after.part(*s))
                .any(|abutment| abutment.id != carrier.id && touches(abutment, core))
    };
    if merger.carriers.is_empty() {
        return Err(Rejection::IncompleteMerger("no carrier"));
    }
    for id in &merger.carriers {
        let carrier = part(id)?;
        if !anchored(carrier, left) || !anchored(carrier, right) {
            return Err(Rejection::IncompleteMerger("a carrier misses one anchor"));
        }
    }
    for id in &merger.floors {
        if !matches!(part(id)?.role, Role::Slab | Role::Deck) {
            return Err(Rejection::IncompleteMerger("a shared floor is not a slab"));
        }
    }
    Ok(())
}
