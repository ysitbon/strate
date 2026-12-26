//! Decides which masses give way to the camera, and how.
//!
//! Pure functions of the logical world, the camera position, and the ground to show. Every
//! mass gets at most one verdict. When several rules apply, the first in [`Reason`] wins.
//! Protected floors and the local opening are composed later, for each section.

use std::collections::{BTreeMap, BTreeSet};

use bevy::math::Vec3Swizzles;
use bevy::prelude::*;
use strate_core::assembly::Assembly;
use strate_core::contract::Envelope;
use strate_core::geometry::{Bounds, ConvexPolygon, OrientedBox};
use strate_core::id::{GroupId, PartId, SurfaceId};
use strate_core::structure::{Role, Structure};
use strate_core::surface::{Footing, Surface, WalkMap};

use crate::focus::{Focus, Patch};

/// Why a mass gives way, by decreasing priority.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Reason {
    /// Roof or upper floor of a space being shown.
    Overhead,
    /// Stands along the ground being shown, on the side of the camera.
    Boundary,
    /// Stands further in front and hides that ground.
    Foreground,
    /// Would float without the masses above.
    Unsupported,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Treatment {
    /// Leaves the view entirely.
    Hidden,
    /// Keeps what lies below the cut height, measured from the nearest floor being shown.
    CutAlongFloors,
    /// Keeps what lies below one elevation.
    CutAt(f32),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Verdict {
    pub treatment: Treatment,
    pub reason: Reason,
}

/// Verdicts by part. Details follow the masses they are fixed to.
pub type Verdicts = BTreeMap<PartId, Verdict>;

#[derive(Resource, Clone, Copy, Debug, PartialEq)]
pub struct VerdictSettings {
    /// Height of the walls left standing along the ground being shown, in meters.
    pub cut_height: f32,
    /// Share of an area that one building must hide before it gives way.
    pub obstruction: f32,
}

impl Default for VerdictSettings {
    fn default() -> Self {
        Self { cut_height: 0.8, obstruction: 0.06 }
    }
}

/// A single part next to a room gives way from this share on: a pillar hides little.
const BOUNDARY_SHARE: f32 = 0.015;
/// A mass that already gave way comes back below this fraction of the threshold.
const RELEASE: f32 = 0.5;
/// Margin that keeps such a mass counted while it barely obstructs, in meters.
const RELEASE_MARGIN: f32 = 0.5;
/// Masses closer than this to the ground being shown form its boundary.
const BESIDE: f32 = 1.0;
/// A foreground mass whose foot lies deeper than this below the ground is cut at that ground
/// instead of leaving a pit.
const DEEP: f32 = 12.0;
/// Two parts closer than this in elevation rest on one another.
const BEARING: f32 = 0.3;
/// Smallest half width of a part that gives way in the open, and beside a room. Anything
/// thinner is left to the local opening.
const BROAD: f32 = 0.3;
const BROAD_INDOORS: f32 = 0.15;

struct Mass {
    solid: OrientedBox,
    bounds: Bounds,
    owner: GroupId,
    role: Role,
    surface: Option<SurfaceId>,
    /// Declared building that it is a part of, or a floor of.
    building: Option<usize>,
    /// Second smallest half extent. A wall is as thin as a beam in one direction only.
    girth: f32,
    /// Members of the same truss share this number.
    truss: Option<usize>,
}

/// What the decision needs to know about each part, in the order of the assembly.
/// Derived from the structure and rebuilt with it.
#[derive(Resource)]
pub struct Masses {
    pub assembly: Assembly,
    masses: Vec<Mass>,
    trusses: Vec<Vec<usize>>,
    buildings: Vec<Envelope>,
}

impl Masses {
    pub fn of(structure: &Structure, buildings: &[Envelope]) -> Self {
        // A walkway has no owner. It belongs to the building it runs through or tops.
        let building = |part: &strate_core::structure::Part| {
            let center = part.shape.center;
            let holds = |b: &Envelope| match part.surface {
                Some(_) => b.holds(center.xz(), center.y, 0.0),
                None => b.owner() == part.group,
            };
            buildings.iter().position(holds)
        };
        let mass = |part: &strate_core::structure::Part| {
            let mut half = part.shape.half.to_array();
            half.sort_by(f32::total_cmp);
            Mass {
                solid: part.shape,
                bounds: part.shape.bounds(),
                owner: part.group,
                role: part.role,
                surface: part.surface,
                building: building(part),
                girth: half[1],
                truss: None,
            }
        };
        let assembly = Assembly::of(structure);
        let mut masses: Vec<Mass> = structure.parts().map(mass).collect();
        let trusses = trusses(&assembly, &masses);
        for (number, members) in trusses.iter().enumerate() {
            for &i in members {
                masses[i].truss = Some(number);
            }
        }
        Self { assembly, masses, trusses, buildings: buildings.to_vec() }
    }

    /// Declared building that a part belongs to.
    pub fn building(&self, part: PartId) -> Option<usize> {
        self.masses[self.assembly.index(part)?].building
    }

    /// Whether this still matches the structure. Closing a gate changes the world, not what
    /// stands in it.
    pub fn describes(&self, structure: &Structure) -> bool {
        let known = self.assembly.parts().iter().zip(self.masses.iter().map(|m| &m.solid));
        structure.parts().map(|p| (&p.id, &p.shape)).eq(known)
    }
}

/// Beams of one owner held together by leaning ones. Losing a member would leave the others
/// hanging in the air.
fn trusses(assembly: &Assembly, masses: &[Mass]) -> Vec<Vec<usize>> {
    let leans = |i: usize| {
        let rise = masses[i].solid.axes().map(|axis| axis.y.abs());
        masses[i].role == Role::Beam && rise.into_iter().all(|y| y < 0.999)
    };
    let mut seen = vec![false; masses.len()];
    let mut out = Vec::new();
    for start in 0..masses.len() {
        if seen[start] || !leans(start) {
            continue;
        }
        seen[start] = true;
        let mut members = vec![start];
        let mut next = 0;
        while let Some(&i) = members.get(next) {
            next += 1;
            for j in assembly.supports(i).chain(assembly.carried(i)) {
                let same = masses[j].owner == masses[i].owner && masses[j].role == Role::Beam;
                if same && !seen[j] && (leans(i) || leans(j)) {
                    seen[j] = true;
                    members.push(j);
                }
            }
        }
        out.push(members);
    }
    out
}

/// Everything a decision reads.
pub struct Scene<'a> {
    pub map: &'a WalkMap,
    pub structure: &'a Structure,
    pub spaces: &'a strate_core::space::Spaces,
    pub masses: &'a Masses,
    pub focus: &'a Focus,
    pub footing: Footing,
    pub eye: Vec3,
    pub settings: VerdictSettings,
}

/// The floor nearest to a plan position, among those being shown. Its plane is what a wall
/// beside it is cut along.
pub fn nearest_floor(
    map: &WalkMap,
    floors: impl Iterator<Item = SurfaceId>,
    p: Vec2,
) -> Option<&Surface> {
    let floors = floors.filter_map(|id| map.surface(id));
    floors.map(|s| (s.boundary.distance(p), s)).min_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, s)| s)
}

fn level_at(surface: &Surface, p: Vec2) -> f32 {
    let (low, high) = surface.elevation_range();
    surface.height_at(p).clamp(low, high)
}

impl Scene<'_> {
    pub fn decide(&self, previous: &Verdicts) -> Verdicts {
        // Proposals of all rules and areas, reduced to one per mass.
        let mut chosen: BTreeMap<usize, Verdict> = BTreeMap::new();
        let mut propose = |i: usize, verdict: Verdict| {
            let kept = chosen.entry(i).or_insert(verdict);
            if verdict.reason < kept.reason {
                *kept = verdict;
            }
        };
        let storeys = self.storeys();
        for (&building, &level) in &storeys {
            for i in self.above(building, level) {
                propose(i, Verdict { treatment: Treatment::Hidden, reason: Reason::Overhead });
            }
        }
        for patch in &self.focus.patches {
            for i in self.overhead(patch) {
                propose(i, Verdict { treatment: Treatment::Hidden, reason: Reason::Overhead });
            }
            for (i, verdict) in self.in_front(patch, &storeys, previous) {
                propose(i, verdict);
            }
        }
        self.keep_walkways_carried(&mut chosen);
        self.drop_what_would_float(&mut chosen);
        self.fix_details(&mut chosen);
        chosen.into_iter().map(|(i, v)| (self.masses.assembly.parts()[i], v)).collect()
    }

    fn mass(&self, i: usize) -> &Mass {
        &self.masses.masses[i]
    }

    /// The floors being shown never give way.
    fn is_shown(&self, mass: &Mass) -> bool {
        mass.surface.is_some_and(|id| self.focus.floors().any(|f| f == id))
    }

    /// A floor inside a declared building comes and goes with it. Any other walkway is a bridge,
    /// a dock, or a street, and stays in view unless it covers a room.
    fn is_kept(&self, mass: &Mass) -> bool {
        mass.surface.is_some() && (mass.building.is_none() || self.is_shown(mass))
    }

    /// Buildings with a room in view, and the elevation of its ceiling. The room under the
    /// feet decides for its own building.
    fn storeys(&self) -> BTreeMap<usize, f32> {
        let feet = self.footing.position.xz();
        let mut out = BTreeMap::new();
        for patch in &self.focus.patches {
            let space = patch.space.and_then(|id| self.spaces.get(id));
            let Some(space) = space.filter(|s| s.height.is_finite()) else {
                continue;
            };
            let occupied = patch.floors.contains(&self.footing.surface);
            let (at, floor) = if occupied {
                // The lowest floor of a stair, so that nothing changes until its next landing.
                let floors = space.floors.iter().filter_map(|id| self.map.surface(*id));
                (feet, floors.map(|s| s.elevation_range().0).reduce(f32::min))
            } else {
                (space.outline.center(), space.floor_at(self.map, feet).map(|(_, y)| y))
            };
            let Some(floor) = floor else { continue };
            let inside = |b: &Envelope| b.holds(at, floor + 0.5 * space.height, 0.0);
            for (building, _) in self.masses.buildings.iter().enumerate().filter(|(_, b)| inside(b))
            {
                out.entry(building).or_insert(floor + space.height - 0.1);
            }
        }
        out
    }

    /// Everything of a building from an elevation up. A mass that starts lower stays, and may
    /// still give way for what it hides.
    fn above(&self, building: usize, level: f32) -> impl Iterator<Item = usize> + '_ {
        let masses = self.masses.masses.iter().enumerate();
        let concerned = move |(i, mass): &(usize, &Mass)| {
            mass.building == Some(building)
                && mass.bounds.min.y >= level
                && self.masses.assembly.host(*i) == *i
                && !self.is_shown(mass)
        };
        masses.filter(concerned).map(|(i, _)| i)
    }

    /// Masses near a volume. Details are left out, they follow their host.
    fn hosts_near(&self, bounds: &Bounds) -> impl Iterator<Item = usize> + '_ {
        let assembly = &self.masses.assembly;
        let near = self.structure.solids().parts_near(bounds, 0.0);
        near.into_iter()
            .filter_map(|id| assembly.index(id))
            .filter(|&i| assembly.host(i) == i && self.mass(i).role != Role::Foundation)
    }

    /// Roofs and upper floors of a space, down to its clear height.
    fn overhead(&self, patch: &Patch) -> Vec<usize> {
        let space = patch.space.and_then(|id| self.spaces.get(id));
        let Some(space) = space.filter(|s| s.height.is_finite()) else {
            return Vec::new();
        };
        let (min, max) = space.outline.bounds();
        let levels = patch.samples.iter().map(|s| s.at.y);
        let lowest = levels.fold(f32::MAX, f32::min) + space.height - 0.1;
        let above = Bounds {
            min: Vec3::new(min.x, lowest, min.y),
            max: Vec3::new(max.x, lowest.max(self.eye.y), max.y),
        };
        let covers = |i: &usize| {
            let mass = self.mass(*i);
            let center = mass.bounds.min.midpoint(mass.bounds.max).xz();
            if self.is_shown(mass) {
                return false;
            }
            let Some((_, floor)) = space.floor_at(self.map, center) else {
                return false;
            };
            if mass.bounds.min.y < floor + space.height - 0.1 {
                return false;
            }
            let shared = mass.solid.footprint().and_then(|own| {
                let area = own.area();
                Some(own.intersection(&space.outline)?.area() / area)
            });
            space.outline.contains(center, 0.0) || shared.is_some_and(|s| s > 0.25)
        };
        self.hosts_near(&above).filter(covers).collect()
    }

    /// Masses that hide a good part of an area from the camera.
    fn in_front(
        &self,
        patch: &Patch,
        storeys: &BTreeMap<usize, f32>,
        previous: &Verdicts,
    ) -> Vec<(usize, Verdict)> {
        let total = patch.total();
        let indoors = patch.space.is_some();
        let points = || patch.samples.iter().map(|s| s.at);
        let low = points().fold(self.eye, Vec3::min);
        let high = points().fold(self.eye, Vec3::max);
        let ground = points().map(|p| p.y).fold(f32::MAX, f32::min);
        let center = points().sum::<Vec3>() / patch.samples.len() as f32;
        let spread = points().map(|p| p.distance(center)).fold(0.0, f32::max);
        let toward = center - self.eye;
        let broad = if indoors { BROAD_INDOORS } else { BROAD };

        let share = |mask: u64| {
            let samples = patch.samples.iter().enumerate();
            samples.filter(|(k, _)| mask >> k & 1 == 1).map(|(_, s)| s.weight).sum::<f32>() / total
        };
        let passes = |share: f32, threshold: f32, gone: bool| {
            share >= threshold * if gone { RELEASE } else { 1.0 }
        };
        let mut out = Vec::new();
        let mut hits: Vec<(usize, u64, bool)> = Vec::new();
        let mut owners: BTreeMap<GroupId, (u64, bool)> = BTreeMap::new();
        for i in self.hosts_near(&Bounds { min: low, max: high }) {
            let mass = self.mass(i);
            let eligible = match mass.role {
                Role::Volume | Role::Wall | Role::Slab | Role::Column => true,
                // A truss in the street stays. A beam over a room belongs to its ceiling.
                Role::Beam => indoors || mass.building.is_some(),
                // Docks and bridges open locally. What they rest on usually carries others.
                Role::Deck => mass.building.is_some() && !self.is_shown(mass),
                Role::Foundation | Role::Bracket | Role::Trim => false,
            };
            if !eligible || mass.girth < broad || mass.bounds.max.y < ground + 0.1 {
                continue;
            }
            // Cheap rejection around the cone from the eye to the area.
            let offset = mass.solid.center - self.eye;
            let along = (offset.dot(toward) / toward.length_squared()).clamp(0.0, 1.0);
            let limit = mass.solid.half.length() + spread * along + RELEASE_MARGIN;
            if offset.distance_squared(toward * along) > limit * limit {
                continue;
            }
            let gone = previous.contains_key(&self.masses.assembly.parts()[i]);
            let margin = if gone { RELEASE_MARGIN } else { 0.0 };
            let hidden = |at: Vec3| mass.solid.meets_segment(at, self.eye, margin);
            let mask = points().enumerate().filter(|(_, p)| hidden(*p));
            let mask = mask.fold(0_u64, |mask, (k, _)| mask | 1 << k);
            if mask != 0 {
                hits.push((i, mask, gone));
                let owner = owners.entry(mass.owner).or_default();
                *owner = (owner.0 | mask, owner.1 | gone);
            }
        }
        let blocking: BTreeMap<GroupId, bool> = owners
            .into_iter()
            .map(|(id, (mask, gone))| (id, passes(share(mask), self.settings.obstruction, gone)))
            .collect();
        // A declared building in front leaves with all it has on that side. Otherwise its posts
        // and lintels would stay behind, for hiding nothing by themselves. The building around
        // the figure keeps what stands on its floor.
        let hit: BTreeSet<usize> = hits.iter().map(|h| h.0).collect();
        let leaving: BTreeSet<usize> = hit
            .iter()
            .filter(|&&i| blocking[&self.mass(i).owner])
            .filter_map(|&i| self.mass(i).building)
            .collect();
        let whole = |i: usize| {
            let mass = self.mass(i);
            let Some(building) = mass.building.filter(|b| leaving.contains(b)) else {
                return false;
            };
            let ahead = (mass.solid.center - center).xz().dot(-toward.xz()) > 0.0;
            let raised = mass.bounds.min.y > ground + self.settings.cut_height;
            ahead
                && (raised || !storeys.contains_key(&building))
                && self.masses.assembly.host(i) == i
                && mass.role != Role::Foundation
                && !self.is_shown(mass)
                && mass.bounds.max.y >= ground + 0.1
        };
        let others = (0..self.masses.masses.len()).filter(|i| !hit.contains(i) && whole(*i));
        hits.extend(others.map(|i| (i, 0, false)));
        for (i, mask, gone) in hits {
            let beside = self.is_beside(patch, i);
            if !whole(i)
                && !blocking.get(&self.mass(i).owner).copied().unwrap_or(false)
                && !(indoors && beside && passes(share(mask), BOUNDARY_SHARE, gone))
            {
                continue;
            }
            let verdict = if beside {
                Verdict { treatment: Treatment::CutAlongFloors, reason: Reason::Boundary }
            } else {
                let deep = self.mass(i).bounds.min.y < ground - DEEP;
                let treatment = if deep { Treatment::CutAt(ground) } else { Treatment::Hidden };
                Verdict { treatment, reason: Reason::Foreground }
            };
            out.push((i, verdict));
        }
        out
    }

    fn is_beside(&self, patch: &Patch, i: usize) -> bool {
        let Some(own) = self.mass(i).solid.footprint() else {
            return false;
        };
        let close = |ground: &ConvexPolygon| ground.gap(&own) < BESIDE;
        match patch.space.and_then(|id| self.spaces.get(id)) {
            Some(space) => close(&space.outline),
            None => {
                let mut floors = patch.floors.iter().filter_map(|id| self.map.surface(*id));
                floors.any(|s| close(&s.boundary))
            }
        }
    }

    /// Elevation kept of a mass at a plan position.
    fn kept(&self, verdict: Verdict, p: Vec2) -> f32 {
        match verdict.treatment {
            Treatment::Hidden => f32::NEG_INFINITY,
            Treatment::CutAt(level) => level,
            Treatment::CutAlongFloors => nearest_floor(self.map, self.focus.floors(), p)
                .map_or(f32::INFINITY, |s| level_at(s, p) + self.settings.cut_height),
        }
    }

    /// Whether `support` holds up `part` rather than touching its side.
    fn bears(&self, support: usize, part: usize) -> bool {
        // A deck may hang halfway up a truss. Elsewhere, only what is below carries. Two
        // attached buildings touch at every storey, and neither holds the other up.
        let (support, part) = (self.mass(support), self.mass(part));
        let apart = support.building.zip(part.building).is_some_and(|(a, b)| a != b);
        (support.role == Role::Beam && !apart) || support.bounds.max.y < part.bounds.min.y + BEARING
    }

    /// Chosen parts that hold up a walkway still in view, directly or through others. Only
    /// follows what rests on them, however large the city is. A building in cutaway shows its
    /// floors without the walls below, so those claim nothing.
    fn carrying(&self, chosen: &BTreeMap<usize, Verdict>) -> Vec<bool> {
        let assembly = &self.masses.assembly;
        let mut concerned = vec![false; self.masses.masses.len()];
        let mut stack: Vec<usize> = chosen.keys().copied().collect();
        let mut above = Vec::new();
        while let Some(i) = stack.pop() {
            if std::mem::replace(&mut concerned[i], true) {
                continue;
            }
            let mass = self.mass(i);
            if mass.surface.is_some() && mass.building.is_none() && !chosen.contains_key(&i) {
                above.push(i);
            }
            stack.extend(assembly.carried(i).filter(|&c| self.bears(i, c)));
        }
        let mut carrying = vec![false; concerned.len()];
        while let Some(i) = above.pop() {
            for s in assembly.supports(i) {
                if concerned[s] && !carrying[s] && self.bears(s, i) {
                    carrying[s] = true;
                    above.push(s);
                }
            }
        }
        carrying
    }

    /// Restores what a visible walkway needs. A truss stays or goes as one piece.
    fn keep_walkways_carried(&self, chosen: &mut BTreeMap<usize, Verdict>) {
        let carrying = self.carrying(chosen);
        let trusses: BTreeSet<usize> = chosen.keys().filter_map(|&i| self.mass(i).truss).collect();
        chosen.retain(|&i, verdict| {
            let mass = self.mass(i);
            let at = mass.bounds.min.midpoint(mass.bounds.max).xz();
            let loses_top = self.kept(*verdict, at) < mass.bounds.max.y - BEARING;
            !(carrying[i] && (loses_top || mass.role == Role::Beam))
        });
        for members in trusses.into_iter().map(|t| &self.masses.trusses[t]) {
            let first = members.iter().filter_map(|i| chosen.get(i)).min_by_key(|v| v.reason);
            let Some(reason) = first.map(|v| v.reason) else {
                continue;
            };
            for &i in members {
                if members.iter().any(|&m| carrying[m]) {
                    chosen.remove(&i);
                } else {
                    chosen.insert(i, Verdict { treatment: Treatment::Hidden, reason });
                }
            }
        }
    }

    /// Gives details the verdict of what they are fixed to. A pilaster often runs along several
    /// masses. It ends where the lowest of those that give way ends.
    fn fix_details(&self, chosen: &mut BTreeMap<usize, Verdict>) {
        let assembly = &self.masses.assembly;
        let mut details: Vec<usize> = chosen
            .keys()
            .flat_map(|&i| assembly.details(i).chain(assembly.carried(i)))
            .filter(|&d| assembly.host(d) != d)
            .collect();
        details.sort_unstable();
        details.dedup();
        for d in details {
            let own = self.mass(d);
            let host = assembly.host(d);
            let at = own.bounds.min.midpoint(own.bounds.max).xz();
            let main = chosen.get(&host).copied();
            // A rail belongs to its floor, whatever wall it touches. A detail that starts no
            // lower than a mass on its way out goes with it, in the same manner.
            let starts_there = own.bounds.min.y > self.mass(host).bounds.min.y - BEARING;
            let alone = self.mass(host).surface.is_some()
                || (starts_there && main.is_some_and(|v| v.treatment == Treatment::Hidden));
            let beside = assembly.supports(d).filter(|&s| {
                !alone && s != host && assembly.host(s) == s && self.mass(s).owner == own.owner
            });
            let lowest = std::iter::once(host)
                .chain(beside)
                .filter_map(|m| {
                    let verdict = *chosen.get(&m)?;
                    if verdict.treatment != Treatment::Hidden {
                        return Some((self.kept(verdict, at), verdict));
                    }
                    let base = self.mass(m).bounds.min.y;
                    let runs_below = own.bounds.min.y < base - BEARING;
                    let treatment =
                        if runs_below { Treatment::CutAt(base) } else { Treatment::Hidden };
                    Some((base, Verdict { treatment, ..verdict }))
                })
                .min_by(|a, b| a.0.total_cmp(&b.0));
            if let Some((_, verdict)) = lowest {
                chosen.insert(d, verdict);
            }
        }
    }

    fn drop_what_would_float(&self, chosen: &mut BTreeMap<usize, Verdict>) {
        let assembly = &self.masses.assembly;
        let with_details: Vec<usize> =
            chosen.keys().flat_map(|&i| std::iter::once(i).chain(assembly.details(i))).collect();
        let holds = |support: usize, part: usize| {
            let carried = self.mass(part).bounds;
            let at = carried.min.midpoint(carried.max).xz();
            let verdict = chosen.get(&assembly.host(support));
            verdict.is_none_or(|v| self.kept(*v, at) > carried.min.y + 0.02)
        };
        let floating = assembly.left_floating(&with_details, holds);
        for i in floating {
            // Details follow their host. Bridges and floors in use are never dropped for this.
            if assembly.host(i) == i && !self.is_kept(self.mass(i)) {
                let hidden = Treatment::Hidden;
                chosen.insert(i, Verdict { treatment: hidden, reason: Reason::Unsupported });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::camera::{Lens, player_view};
    use crate::focus::{Reach, Site};
    use crate::scenes::Scene as Views;
    use district_demo::{District, Layout, Stage};
    use strate_core::space::{SpacePlan, Spaces};
    use strate_core::structure::{Era, Part};
    use strate_core::surface::{Footing, WalkPlan};

    const REACH: Reach = Reach { ground: 8.0, doorway: 3.5 };

    fn part(name: &str, role: Role, min: [f32; 3], max: [f32; 3]) -> Part {
        let shape = OrientedBox::from_bounds(Bounds { min: min.into(), max: max.into() });
        let owner = name.split('/').next().unwrap_or(name);
        Part::new(name, owner, Era(0), role, shape)
    }

    /// A small house with a doorway to a street, a tower in front of it, another behind, and a
    /// footbridge that rests on a pier in the line of sight.
    fn town() -> (WalkMap, Spaces, Structure) {
        let floor = |min: [f32; 2], max: [f32; 2]| ConvexPolygon::rect(min.into(), max.into());
        let mut plan = WalkPlan::default();
        plan.add(Surface::flat("hall", floor([0.0, 0.0], [10.0, 10.0]), 0.0));
        plan.add(Surface::flat("street", floor([-20.0, 0.0], [0.0, 10.0]), 0.0));
        plan.add(Surface::flat("bridge", floor([12.0, 10.0], [16.0, 30.0]), 12.5));
        plan.add(Surface::flat("attic", floor([2.0, 2.0], [8.0, 8.0]), 8.4));
        plan.link("hall", "street");
        let map = plan.build().unwrap();
        let hall = SpacePlan {
            name: "hall".into(),
            floors: vec!["hall".into()],
            height: 4.0,
            outline: None,
        };
        let spaces = Spaces::new(&map, [hall]).unwrap();
        let mut deck = part("deck/bridge", Role::Deck, [12.0, 12.0, 10.0], [16.0, 12.5, 30.0]);
        deck.surface = map.surface_named("bridge").map(|s| s.id);
        let mut attic = part("deck/attic", Role::Deck, [2.0, 8.0, 2.0], [8.0, 8.4, 8.0]);
        attic.surface = map.surface_named("attic").map(|s| s.id);
        let structure = Structure::new([
            part("bed", Role::Foundation, [-60.0, -3.0, -60.0], [60.0, -0.5, 60.0]),
            part("house/roof", Role::Slab, [-0.3, 4.0, -0.3], [10.3, 4.4, 10.3]),
            part("house/loft", Role::Volume, [2.0, 4.4, 2.0], [8.0, 8.0, 8.0]),
            part("house/south", Role::Wall, [0.0, -0.5, 10.0], [10.0, 4.0, 10.3]),
            part("house/east", Role::Wall, [10.0, -0.5, 0.0], [10.3, 4.0, 10.0]),
            part("house/north", Role::Wall, [0.0, -0.5, -0.3], [10.0, 4.0, 0.0]),
            part("house/pilaster", Role::Trim, [4.0, -0.5, 10.3], [4.4, 7.0, 10.5]),
            part("tower/body", Role::Volume, [17.0, -0.5, 17.0], [22.0, 21.0, 22.0]),
            part("mast/pole", Role::Column, [19.0, 21.0, 19.0], [19.2, 26.0, 19.2]),
            part("kiosk/body", Role::Volume, [12.0, -0.5, 5.0], [15.0, 12.0, 9.0]),
            part("rear/body", Role::Volume, [-20.0, -0.5, -20.0], [-12.0, 21.0, -12.0]),
            part("pier/body", Role::Volume, [12.5, -0.5, 11.0], [15.5, 12.0, 15.0]),
            deck,
            attic,
        ])
        .unwrap();
        (map, spaces, structure)
    }

    struct Seen {
        focus: Focus,
        verdicts: Verdicts,
    }

    fn look(
        (map, spaces, structure): (&WalkMap, &Spaces, &Structure),
        masses: &Masses,
        footing: Footing,
        previous: &Seen,
    ) -> Seen {
        look_through(Lens::P1, (map, spaces, structure), masses, footing, previous)
    }

    fn look_through(
        lens: Lens,
        (map, spaces, structure): (&WalkMap, &Spaces, &Structure),
        masses: &Masses,
        footing: Footing,
        previous: &Seen,
    ) -> Seen {
        let site = Site { map, spaces, structure };
        let focus = Focus::around(site, footing, REACH, &previous.focus);
        let eye = player_view(footing.position, lens).translation;
        let settings = VerdictSettings::default();
        let scene = Scene { map, structure, spaces, masses, focus: &focus, footing, eye, settings };
        let verdicts = scene.decide(&previous.verdicts);
        Seen { focus, verdicts }
    }

    fn nothing() -> Seen {
        Seen { focus: Focus::default(), verdicts: Verdicts::new() }
    }

    fn in_town(surface: &str, x: f32, z: f32) -> BTreeMap<String, Verdict> {
        let (map, spaces, structure) = town();
        let floor = map.surface_named(surface).unwrap();
        let footing = Footing { surface: floor.id, position: floor.at(Vec2::new(x, z)) };
        let masses = Masses::of(&structure, &[]);
        let seen = look((&map, &spaces, &structure), &masses, footing, &nothing());
        let name = |id: PartId| structure.part(id).unwrap().name.clone();
        seen.verdicts.into_iter().map(|(id, v)| (name(id), v)).collect()
    }

    #[test]
    fn a_room_loses_its_roof_and_keeps_the_foot_of_its_near_walls() {
        let seen = in_town("hall", 5.0, 5.0);
        let verdict = |name: &str| seen.get(name).map(|v| (v.treatment, v.reason));
        let overhead = Some((Treatment::Hidden, Reason::Overhead));
        assert_eq!(verdict("house/roof"), overhead);
        assert_eq!(verdict("house/loft"), overhead);
        let cut = Some((Treatment::CutAlongFloors, Reason::Boundary));
        assert_eq!(verdict("house/south"), cut);
        assert_eq!(verdict("house/east"), cut);
        assert_eq!(verdict("house/north"), None, "the far wall bounds the room");
    }

    #[test]
    fn a_mass_in_front_leaves_with_what_stands_on_it() {
        let seen = in_town("hall", 5.0, 5.0);
        let foreground = Verdict { treatment: Treatment::Hidden, reason: Reason::Foreground };
        assert_eq!(seen["tower/body"], foreground);
        assert_eq!(seen["mast/pole"].reason, Reason::Unsupported);
        assert!(!seen.contains_key("rear/body"), "nothing behind the room is concerned");
    }

    #[test]
    fn a_detail_ends_where_its_wall_is_cut() {
        // It also runs past the edge of the roof, which goes entirely.
        let seen = in_town("hall", 5.0, 5.0);
        assert_eq!(seen["house/pilaster"].treatment, Treatment::CutAlongFloors);
    }

    #[test]
    fn a_visible_walkway_keeps_what_it_rests_on() {
        let seen = in_town("hall", 5.0, 5.0);
        assert!(!seen.contains_key("pier/body") && !seen.contains_key("deck/bridge"));
    }

    #[test]
    fn an_upper_floor_leaves_unless_it_is_shown_as_well() {
        assert_eq!(in_town("hall", 5.0, 5.0)["deck/attic"].reason, Reason::Overhead);
        let (map, spaces, structure) = town();
        let site = Site { map: &map, spaces: &spaces, structure: &structure };
        let floor = |name: &str, p: Vec2| {
            let floor = map.surface_named(name).unwrap();
            Footing { surface: floor.id, position: floor.at(p) }
        };
        let around = |footing| Focus::around(site, footing, REACH, &Focus::default());
        let mut focus = around(floor("hall", Vec2::splat(5.0)));
        focus.patches.extend(around(floor("attic", Vec2::splat(5.0))).patches);
        let scene = Scene {
            map: &map,
            structure: &structure,
            spaces: &spaces,
            masses: &Masses::of(&structure, &[]),
            focus: &focus,
            footing: floor("hall", Vec2::splat(5.0)),
            eye: player_view(Vec3::new(5.0, 0.0, 5.0), Lens::P1).translation,
            settings: VerdictSettings::default(),
        };
        let verdicts = scene.decide(&Verdicts::new());
        let gives_way = |name: &str| verdicts.contains_key(&PartId::from_name(name));
        assert!(!gives_way("deck/attic") && !gives_way("house/loft"), "one floor on another");
        assert!(gives_way("tower/body"));
    }

    #[test]
    fn a_mass_returns_only_once_it_hides_much_less() {
        let (map, spaces, structure) = town();
        let masses = Masses::of(&structure, &[]);
        let hall = map.surface_named("hall").unwrap();
        let footing = Footing { surface: hall.id, position: hall.center() };
        let site = Site { map: &map, spaces: &spaces, structure: &structure };
        let focus = Focus::around(site, footing, REACH, &Focus::default());
        let kiosk = PartId::from_name("kiosk/body");
        let gives_way = |obstruction: f32, previous: &Verdicts| {
            let scene = Scene {
                map: &map,
                structure: &structure,
                spaces: &spaces,
                masses: &masses,
                focus: &focus,
                footing,
                eye: player_view(footing.position, Lens::P1).translation,
                settings: VerdictSettings { obstruction, ..default() },
            };
            scene.decide(previous).contains_key(&kiosk)
        };
        let gone = Verdict { treatment: Treatment::Hidden, reason: Reason::Foreground };
        let (fresh, gone) = (Verdicts::new(), Verdicts::from([(kiosk, gone)]));
        // The share it hides, found from outside.
        let share = (1..100).map(|i| i as f32 * 0.01).take_while(|t| gives_way(*t, &fresh)).last();
        let share = share.expect("it hides something");
        assert!(share * 1.8 < 1.0, "{share}");
        assert!(!gives_way(share * 1.8, &fresh) && gives_way(share * 1.8, &gone));
        assert!(!gives_way(1.0 / RELEASE + 0.1, &gone));
    }

    #[test]
    fn a_house_beside_the_street_stays_whole_until_it_hides_it() {
        assert!(in_town("street", -14.0, 5.0).is_empty());
    }

    /// Every floor of the district, a few places on each.
    fn places(district: &District) -> Vec<Footing> {
        let floors = district.map.surfaces().iter();
        let spots = floors.flat_map(|s| {
            let grid = s.boundary.grid(6.0);
            let points = if grid.is_empty() { vec![s.boundary.center()] } else { grid };
            points.into_iter().map(|p| Footing { surface: s.id, position: s.at(p) })
        });
        spots.collect()
    }

    /// Every state of every layout, with the framing it opens in.
    fn scenes() -> Vec<(District, Lens)> {
        let mut out = Vec::new();
        for layout in Layout::ALL {
            let lens = Views::of(layout).framings[0].lens();
            let mut district = District::of(layout);
            if district.stage().is_none() {
                out.push((district, lens));
                continue;
            }
            for stage in Stage::ALL {
                district.set_stage(stage);
                out.push((district.clone(), lens));
            }
        }
        out
    }

    fn world(district: &District) -> (&WalkMap, &Spaces, &Structure) {
        (&district.map, &district.spaces, &district.structure)
    }

    /// Parts held by the ground when only what stays in view can carry them.
    fn held(district: &District, seen: &Seen, masses: &Masses) -> Vec<bool> {
        let District { map, spaces, structure, .. } = district;
        let (eye, focus, settings) = (Vec3::ZERO, &seen.focus, VerdictSettings::default());
        let footing = district.spawn();
        let scene = Scene { map, structure, spaces, masses, focus, footing, eye, settings };
        let assembly = &masses.assembly;
        let verdict = |i: usize| seen.verdicts.get(&assembly.parts()[i]).copied();
        let mut held: Vec<bool> =
            masses.masses.iter().map(|m| m.role == Role::Foundation).collect();
        let mut next: Vec<usize> = (0..held.len()).filter(|&i| held[i]).collect();
        while let Some(support) = next.pop() {
            for i in assembly.carried(support) {
                let bounds = masses.masses[i].bounds;
                let at = bounds.min.midpoint(bounds.max).xz();
                let top = verdict(support).map_or(f32::MAX, |v| scene.kept(v, at));
                if !held[i] && top > bounds.min.y + 0.02 {
                    held[i] = true;
                    next.push(i);
                }
            }
        }
        held
    }

    #[test]
    fn no_floor_in_use_gives_way_and_nothing_is_left_in_the_air() {
        for (district, lens) in scenes() {
            let masses = Masses::of(&district.structure, &district.program.envelopes);
            let whole = held(&district, &nothing(), &masses);
            for footing in places(&district) {
                let seen = look_through(lens, world(&district), &masses, footing, &nothing());
                let shown: Vec<_> = seen.focus.floors().collect();
                assert!(shown.contains(&footing.surface));
                let still = held(&district, &seen, &masses);
                for (i, id) in masses.assembly.parts().iter().enumerate() {
                    let part = district.structure.part(*id).unwrap();
                    let gone = seen.verdicts.contains_key(id);
                    let floor = part.surface.is_some_and(|s| shown.contains(&s));
                    assert!(!(gone && floor), "{} from {:?}", part.name, footing);
                    // Walkways are drawn whatever happens to the terrain around them.
                    let walkway = part.surface.is_some()
                        || masses.masses[masses.assembly.host(i)].surface.is_some();
                    let floating = whole[i] && !still[i] && !gone && !walkway;
                    assert!(!floating, "{} floats from {:?}", part.name, footing);
                }
            }
        }
    }

    #[test]
    fn decisions_settle_while_hesitating_anywhere() {
        for layout in Layout::ALL {
            let district = District::of(layout);
            let lens = Views::of(layout).framings[0].lens();
            let masses = Masses::of(&district.structure, &district.program.envelopes);
            let mut restless = Vec::new();
            for footing in places(&district) {
                let near = |dx: f32| {
                    let floor = district.map.surface(footing.surface).unwrap();
                    let p = footing.position.xz() + Vec2::splat(dx);
                    Footing { position: floor.at(p), ..footing }
                };
                let mut seen = look_through(lens, world(&district), &masses, footing, &nothing());
                seen = look_through(lens, world(&district), &masses, near(0.1), &seen);
                seen = look_through(lens, world(&district), &masses, footing, &seen);
                let there = look_through(lens, world(&district), &masses, near(0.1), &seen);
                let back = look_through(lens, world(&district), &masses, footing, &there);
                if back.verdicts != seen.verdicts {
                    restless.push(footing);
                }
            }
            assert!(restless.is_empty(), "{layout:?}: {restless:?}");
        }
    }

    #[test]
    fn a_decision_never_depends_on_the_order_of_the_parts() {
        let district = District::reference();
        let mut parts: Vec<Part> = district.structure.parts().cloned().collect();
        parts.reverse();
        let shuffled = Structure::new(parts).unwrap();
        let (a, b) = (
            Masses::of(&district.structure, &district.program.envelopes),
            Masses::of(&shuffled, &district.program.envelopes),
        );
        for footing in places(&district).into_iter().step_by(5) {
            let one = look(world(&district), &a, footing, &nothing());
            let site = (&district.map, &district.spaces, &shuffled);
            assert_eq!(one.verdicts, look(site, &b, footing, &nothing()).verdicts);
        }
    }

    #[test]
    fn a_large_hall_keeps_its_far_side_and_loses_the_buildings_in_front() {
        let district = District::reference();
        let masses = Masses::of(&district.structure, &district.program.envelopes);
        let floor = district.map.surface_named("upper-nave").unwrap();
        let footing = Footing { surface: floor.id, position: floor.at(Vec2::new(-21.0, -21.0)) };
        let seen = look(world(&district), &masses, footing, &nothing());
        let gives_way = |name: &str| seen.verdicts.contains_key(&PartId::from_name(name));
        for name in ["nave/roof/crown/2", "nave/pillar/3", "east-workshop/tank/0"] {
            assert!(gives_way(name), "{name}");
        }
        for name in ["nave/pillar/0", "nave/pillar/1", "nave/pillar/2", "nave/wall/north"] {
            assert!(!gives_way(name), "{name}");
        }
        // No sample of the hall is left behind a mass that could have given way.
        let eye = player_view(footing.position, Lens::P1).translation;
        let clear = seen.focus.patches[0].samples.iter().filter(|s| {
            let blocks = |p: &Part| {
                !seen.verdicts.contains_key(&p.id) && p.shape.meets_segment(s.at, eye, 0.0)
            };
            !district.structure.parts().any(blocks)
        });
        let share = clear.count() as f32 / seen.focus.patches[0].samples.len() as f32;
        assert!(share > 0.9, "{share}");
    }

    /// Attached buildings lean on one another at every storey. The one around the figure still
    /// opens, even though a walkway starts from its neighbour.
    #[test]
    fn a_building_opens_whatever_it_is_attached_to() {
        let district = District::of(Layout::Scale);
        let masses = Masses::of(&district.structure, &district.program.envelopes);
        let floor = district.map.surface_named("high/passage").unwrap();
        let footing = Footing { surface: floor.id, position: floor.center() };
        let seen = look_through(Lens::DISTANT, world(&district), &masses, footing, &nothing());
        let building = masses.building(PartId::from_name("gatehouse/beam/0")).unwrap();
        let above = |p: &&Part| p.shape.bounds().min.y > footing.position.y + 3.3;
        let own = district.structure.parts().filter(|p| masses.building(p.id) == Some(building));
        let left: Vec<_> = own
            .filter(above)
            .filter(|p| !seen.verdicts.contains_key(&p.id))
            .map(|p| &p.name)
            .collect();
        assert!(left.is_empty(), "{left:?}");
    }

    /// Whatever belongs to a building leaves the line between the camera and the body, at every
    /// distance. The local opening deals with the rest.
    #[test]
    fn no_building_is_left_in_front_of_the_figure() {
        let district = District::of(Layout::Scale);
        let masses = Masses::of(&district.structure, &district.program.envelopes);
        let mut left = Vec::new();
        for lens in [Lens::P1, Lens::DISTANT, Lens::REMOTE] {
            for footing in places(&district) {
                let seen = look_through(lens, world(&district), &masses, footing, &nothing());
                let eye = player_view(footing.position, lens).translation;
                let chest = footing.position + Vec3::Y;
                for p in district.structure.parts().filter(|p| masses.building(p.id).is_some()) {
                    let broad = matches!(p.role, Role::Volume | Role::Wall | Role::Slab);
                    // The grid of places also runs along the walls, where nobody fits.
                    let touches = p.shape.meets_segment(chest, chest, 0.35);
                    let stays = !seen.verdicts.contains_key(&p.id);
                    if broad && stays && !touches && p.shape.meets_segment(chest, eye, 0.0) {
                        left.push(format!("{} m: {} from {}", lens.distance, p.name, chest));
                    }
                }
            }
        }
        assert!(left.is_empty(), "{} {left:#?}", left.len());
    }
    /// The end of the walk: the street it started from shows again, far below.
    #[test]
    fn the_belvedere_looks_down_on_the_lower_street() {
        let district = District::of(Layout::Scale);
        let masses = Masses::of(&district.structure, &district.program.envelopes);
        let (_, name, at, _) =
            Views::of(Layout::Scale).places().find(|p| p.0 == "belvedere").unwrap();
        let floor = district.map.surface_named(name).unwrap();
        let street = district.map.surface_named("low/street").unwrap();
        for lens in [Lens::P1, Lens::DISTANT, Lens::REMOTE] {
            let footing = Footing { surface: floor.id, position: floor.at(at) };
            let seen = look_through(lens, world(&district), &masses, footing, &nothing());
            let view = player_view(footing.position, lens);
            let edge = (lens.field_of_view.to_radians() * 0.5).tan();
            let framed = |p: Vec3| {
                let local = view.rotation.inverse() * (p - view.translation);
                local.y.abs() < -local.z * edge && local.x.abs() < -local.z * edge * 16.0 / 9.0
            };
            let clear = |p: Vec3| {
                !district.structure.parts().any(|part| {
                    !seen.verdicts.contains_key(&part.id)
                        && part.shape.meets_segment(p + Vec3::Y * 0.1, view.translation, 0.0)
                })
            };
            let spots = street.boundary.grid(1.0).into_iter().map(|p| street.at(p));
            let area = spots.filter(|p| framed(*p) && clear(*p)).count();
            assert!(area >= 10, "{} m: {area} m² of the street", lens.distance);
        }
    }
}
