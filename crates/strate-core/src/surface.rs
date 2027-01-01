//! Walkable surfaces, the portals between them, and access state.
//!
//! Two surfaces may cover the same plan position at different elevations. They only
//! communicate through a declared portal lying on a shared edge.

use std::fmt;

use glam::{Vec2, Vec3, Vec3Swizzles};

use crate::convex::Plane;
use crate::geometry::{ConvexPolygon, closest_on_segment, perp};
use crate::id::{PassageId, PortalId, SurfaceId};
use crate::tolerance::JOINT_TOLERANCE;

/// Narrowest shared edge accepted as a portal. A single shared vertex is never enough.
pub const MIN_PORTAL_WIDTH: f32 = 0.8;

/// Corners of a floor further than this from one plane are a mistake, in meters. Well below the
/// tolerance of a joint, so that two such floors still meet.
const COPLANAR: f32 = 2e-3;

/// A convex floor whose elevation is an affine function of the plan position.
#[derive(Clone, Debug, PartialEq)]
pub struct Surface {
    pub id: SurfaceId,
    pub name: String,
    pub boundary: ConvexPolygon,
    level: f32,
    gradient: Vec2,
}

impl Surface {
    #[must_use]
    pub fn flat(name: impl Into<String>, boundary: ConvexPolygon, level: f32) -> Self {
        let name = name.into();
        Self { id: SurfaceId::from_name(&name), name, boundary, level, gradient: Vec2::ZERO }
    }

    /// A strip rising linearly from `a` to `b`, the centers of its two ends.
    #[must_use]
    pub fn ramp(name: impl Into<String>, a: Vec3, b: Vec3, width: f32) -> Self {
        let run = b.xz() - a.xz();
        let side = perp(run.normalize()) * width * 0.5;
        let outline = vec![a.xz() - side, b.xz() - side, b.xz() + side, a.xz() + side];
        let boundary = ConvexPolygon::new(outline).expect("a ramp needs a positive run and width");
        let gradient = run * (b.y - a.y) / run.length_squared();
        Self { level: a.y - gradient.dot(a.xz()), gradient, ..Self::flat(name, boundary, 0.0) }
    }

    /// A floor given by its corners, sloping in any direction. Streets need it where they bend,
    /// narrow, or change grade around a corner.
    ///
    /// Returns `None` unless the corners lie in one plane and draw a convex outline in plan. Four
    /// corners rarely do: a warped stretch has to be split along a diagonal.
    #[must_use]
    pub fn sloped(name: impl Into<String>, corners: &[Vec3]) -> Option<Self> {
        let boundary = ConvexPolygon::new(corners.iter().map(|c| c.xz()).collect())?;
        let first = *corners.first()?;
        if corners.iter().all(|c| c.y == first.y) {
            return Some(Self::flat(name, boundary, first.y));
        }
        // The widest triangle from the first corner suffers least from rounding.
        let pairs = (1..corners.len()).flat_map(|i| (i + 1..corners.len()).map(move |j| (i, j)));
        let arms = pairs.map(|(i, j)| (corners[i] - first, corners[j] - first));
        let area = |(a, b): &(Vec3, Vec3)| a.xz().perp_dot(b.xz()).abs();
        let (a, b) = arms.max_by(|p, q| area(p).total_cmp(&area(q)))?;
        let twice = a.xz().perp_dot(b.xz());
        let gradient = Vec2::new(a.y * b.z - b.y * a.z, a.x * b.y - b.x * a.y) / twice;
        let level = first.y - gradient.dot(first.xz());
        let floor = Self { level, gradient, ..Self::flat(name, boundary, 0.0) };
        corners.iter().all(|c| (floor.height_at(c.xz()) - c.y).abs() <= COPLANAR).then_some(floor)
    }

    #[must_use]
    pub fn height_at(&self, p: Vec2) -> f32 {
        self.level + self.gradient.dot(p)
    }

    #[must_use]
    pub fn at(&self, p: Vec2) -> Vec3 {
        Vec3::new(p.x, self.height_at(p), p.y)
    }

    #[must_use]
    pub fn center(&self) -> Vec3 {
        self.at(self.boundary.center())
    }

    /// The plane of the floor, facing up. Heights are vertical, also above a slope.
    #[must_use]
    pub fn plane(&self) -> Plane {
        let normal = Vec3::new(-self.gradient.x, 1.0, -self.gradient.y);
        Plane { normal, offset: self.level }
    }

    /// Rise per meter in plan, pointing uphill.
    #[must_use]
    pub fn gradient(&self) -> Vec2 {
        self.gradient
    }

    #[must_use]
    pub fn is_flat(&self) -> bool {
        self.gradient == Vec2::ZERO
    }

    /// Lowest and highest elevations on the surface.
    #[must_use]
    pub fn elevation_range(&self) -> (f32, f32) {
        self.boundary
            .points()
            .iter()
            .map(|&p| self.height_at(p))
            .fold((f32::MAX, f32::MIN), |(lo, hi), y| (lo.min(y), hi.max(y)))
    }
}

/// A two-way opening on the shared edge of two surfaces.
#[derive(Clone, Debug, PartialEq)]
pub struct Portal {
    pub id: PortalId,
    pub a: SurfaceId,
    pub b: SurfaceId,
    /// Endpoints of the shared interval. The elevation is the mean of both surfaces.
    pub ends: [Vec3; 2],
}

impl Portal {
    #[must_use]
    pub fn width(&self) -> f32 {
        self.ends[0].xz().distance(self.ends[1].xz())
    }

    #[must_use]
    pub fn middle(&self) -> Vec3 {
        (self.ends[0] + self.ends[1]) * 0.5
    }

    #[must_use]
    pub fn other(&self, from: SurfaceId) -> SurfaceId {
        if self.a == from { self.b } else { self.a }
    }
}

/// Longest interval shared by an edge of each surface at the same elevation.
#[must_use]
pub fn shared_edge(a: &Surface, b: &Surface) -> Option<[Vec3; 2]> {
    let mut best: Option<[Vec3; 2]> = None;
    let mut best_width = MIN_PORTAL_WIDTH;
    for (a0, a1) in a.boundary.edges() {
        let along = (a1 - a0).normalize();
        let normal = perp(along);
        for (b0, b1) in b.boundary.edges() {
            let on_line = |p: Vec2| normal.dot(p - a0).abs() <= JOINT_TOLERANCE;
            if along.dot(b1 - b0) >= 0.0 || !on_line(b0) || !on_line(b1) {
                continue;
            }
            let start = along.dot(b1 - a0).max(0.0);
            let end = along.dot(b0 - a0).min(a0.distance(a1));
            let ends = [a0 + along * start, a0 + along * end];
            let level =
                ends.iter().all(|&p| (a.height_at(p) - b.height_at(p)).abs() <= JOINT_TOLERANCE);
            if level && end - start >= best_width - 1e-4 {
                best_width = end - start;
                best = Some(ends.map(|p| (a.at(p) + b.at(p)) * 0.5));
            }
        }
    }
    best
}

/// Portals that open and close as one, together with the floor enclosed between them.
#[derive(Clone, Debug, PartialEq)]
pub struct Passage {
    pub id: PassageId,
    pub name: String,
    pub portals: Vec<PortalId>,
    pub interior: Vec<SurfaceId>,
}

/// A body standing on a known surface.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Footing {
    pub surface: SurfaceId,
    pub position: Vec3,
}

/// Authoring description of a walk map. Order does not affect the result.
#[derive(Clone, Debug, Default)]
pub struct WalkPlan {
    pub surfaces: Vec<Surface>,
    links: Vec<Link>,
    passages: Vec<PassagePlan>,
}

#[derive(Clone, Debug)]
struct PassagePlan {
    name: String,
    links: Vec<(String, String)>,
    interior: Vec<String>,
}

#[derive(Clone, Debug)]
struct Link {
    a: String,
    b: String,
}

impl WalkPlan {
    pub fn add(&mut self, surface: Surface) -> &Surface {
        self.surfaces.push(surface);
        &self.surfaces[self.surfaces.len() - 1]
    }

    /// Links two surfaces across their whole shared edge.
    pub fn link(&mut self, a: &str, b: &str) {
        self.links.push(Link { a: a.into(), b: b.into() });
    }

    /// Declares a passage that can be closed. Each pair names an existing link.
    pub fn passage(&mut self, name: &str, links: &[(&str, &str)], interior: &[&str]) {
        let owned = |(a, b): &(&str, &str)| ((*a).to_owned(), (*b).to_owned());
        self.passages.push(PassagePlan {
            name: name.to_owned(),
            links: links.iter().map(owned).collect(),
            interior: interior.iter().map(|s| (*s).to_owned()).collect(),
        });
    }

    /// Withdraws a surface with every link and passage that depends on it.
    /// Returns whether the surface was part of the plan.
    pub fn remove(&mut self, name: &str) -> bool {
        let before = self.surfaces.len();
        self.surfaces.retain(|s| s.name != name);
        self.links.retain(|l| l.a != name && l.b != name);
        self.passages.retain(|p| {
            !p.interior.iter().any(|s| s == name)
                && !p.links.iter().any(|(a, b)| a == name || b == name)
        });
        self.surfaces.len() != before
    }

    pub fn build(self) -> Result<WalkMap, PlanError> {
        let mut surfaces = self.surfaces;
        surfaces.sort_by_key(|s| s.id);
        if let Some(pair) = surfaces.windows(2).find(|w| w[0].id == w[1].id) {
            return Err(PlanError::DuplicateSurface(pair[1].name.clone()));
        }
        let find = |name: &str| {
            surfaces
                .binary_search_by_key(&SurfaceId::from_name(name), |s| s.id)
                .map(|i| &surfaces[i])
                .map_err(|_| PlanError::UnknownSurface(name.into()))
        };
        let mut portals = Vec::with_capacity(self.links.len());
        for link in &self.links {
            let (a, b) = (find(&link.a)?, find(&link.b)?);
            let ends = shared_edge(a, b)
                .ok_or_else(|| PlanError::NoSharedEdge(link.a.clone(), link.b.clone()))?;
            portals.push(Portal { id: portal_id(&link.a, &link.b), a: a.id, b: b.id, ends });
        }
        portals.sort_by_key(|p| p.id);
        if portals.windows(2).any(|w| w[0].id == w[1].id) {
            return Err(PlanError::DuplicateLink);
        }
        let mut passages = Vec::with_capacity(self.passages.len());
        for plan in &self.passages {
            let ids: Vec<_> = plan.links.iter().map(|(a, b)| portal_id(a, b)).collect();
            let declared = |id| portals.binary_search_by_key(id, |p: &Portal| p.id).is_ok();
            if !ids.iter().all(declared) {
                return Err(PlanError::UnknownPassageLink(plan.name.clone()));
            }
            let interior = plan.interior.iter().map(|s| find(s).map(|s| s.id));
            passages.push(Passage {
                id: PassageId::from_name(&plan.name),
                name: plan.name.clone(),
                portals: ids,
                interior: interior.collect::<Result<_, _>>()?,
            });
        }
        passages.sort_by_key(|p| p.id);
        Ok(WalkMap::assemble(surfaces, portals, passages))
    }
}

/// The identity of a link does not depend on the order in which its sides are named.
fn portal_id(a: &str, b: &str) -> PortalId {
    let (a, b) = if a < b { (a, b) } else { (b, a) };
    PortalId::from_name(&format!("{a}|{b}"))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PlanError {
    DuplicateSurface(String),
    DuplicateLink,
    UnknownSurface(String),
    NoSharedEdge(String, String),
    UnknownPassageLink(String),
}

impl fmt::Display for PlanError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DuplicateSurface(name) => write!(f, "surface `{name}` is declared twice"),
            Self::DuplicateLink => write!(f, "two surfaces are linked twice"),
            Self::UnknownSurface(name) => write!(f, "unknown surface `{name}`"),
            Self::NoSharedEdge(a, b) => write!(f, "`{a}` and `{b}` share no level edge"),
            Self::UnknownPassageLink(name) => write!(f, "passage `{name}` uses an undeclared link"),
        }
    }
}

impl std::error::Error for PlanError {}

/// A stretch of boundary that a body cannot cross.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Barrier {
    pub ends: [Vec3; 2],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Access {
    Open,
    Closed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AccessRejection {
    UnknownPassage,
    Occupied,
}

/// Published walkable state. Dense indices stay private; callers use stable identities.
#[derive(Clone, Debug)]
pub struct WalkMap {
    surfaces: Vec<Surface>,
    portals: Vec<Portal>,
    passages: Vec<Passage>,
    /// Whether each portal is open, parallel to `portals`.
    open: Vec<bool>,
    /// Portal indices around each surface, parallel to `surfaces`.
    around: Vec<Vec<u32>>,
    /// Closed boundary of each surface, parallel to `surfaces`.
    barriers: Vec<Vec<Barrier>>,
    revision: u64,
}

impl WalkMap {
    /// Every list is sorted by identity.
    pub(crate) fn assemble(
        surfaces: Vec<Surface>,
        portals: Vec<Portal>,
        passages: Vec<Passage>,
    ) -> Self {
        let mut map = Self {
            around: vec![Vec::new(); surfaces.len()],
            barriers: vec![Vec::new(); surfaces.len()],
            open: vec![true; portals.len()],
            surfaces,
            portals,
            passages,
            revision: 0,
        };
        for i in 0..map.portals.len() {
            for id in [map.portals[i].a, map.portals[i].b] {
                let s = map.index_of(id).expect("portals reference known surfaces");
                map.around[s].push(i as u32);
            }
        }
        for s in 0..map.surfaces.len() {
            map.refresh_barriers(s);
        }
        map
    }

    fn refresh_barriers(&mut self, index: usize) {
        let surface = &self.surfaces[index];
        let mut out = Vec::new();
        for (a, b) in surface.boundary.edges() {
            let along = (b - a).normalize();
            let length = a.distance(b);
            let mut gaps: Vec<(f32, f32)> = self.around[index]
                .iter()
                .filter(|&&p| self.open[p as usize])
                .filter_map(|&p| {
                    let [s, e] = self.portals[p as usize].ends.map(|e| e.xz() - a);
                    let on_edge = |v: Vec2| perp(along).dot(v).abs() <= 2.0 * JOINT_TOLERANCE;
                    let (s, e) = (on_edge(s) && on_edge(e)).then(|| {
                        (along.dot(s).min(along.dot(e)), along.dot(s).max(along.dot(e)))
                    })?;
                    // A portal is only a gap in the edge it lies on, not in one it merely touches.
                    (e - s > MIN_PORTAL_WIDTH * 0.5).then_some((s, e))
                })
                .collect();
            gaps.sort_by(|x, y| x.0.total_cmp(&y.0));
            let mut cursor = 0.0_f32;
            for (start, end) in gaps.into_iter().chain([(length, length)]) {
                if start - cursor > JOINT_TOLERANCE {
                    out.push(Barrier {
                        ends: [surface.at(a + along * cursor), surface.at(a + along * start)],
                    });
                }
                cursor = cursor.max(end);
            }
        }
        self.barriers[index] = out;
    }

    #[must_use]
    pub fn surfaces(&self) -> &[Surface] {
        &self.surfaces
    }

    #[must_use]
    pub fn portals(&self) -> &[Portal] {
        &self.portals
    }

    #[must_use]
    pub fn passages(&self) -> &[Passage] {
        &self.passages
    }

    /// Increases with each accepted access change.
    #[must_use]
    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub(crate) fn index_of(&self, id: SurfaceId) -> Option<usize> {
        self.surfaces.binary_search_by_key(&id, |s| s.id).ok()
    }

    #[must_use]
    pub fn surface(&self, id: SurfaceId) -> Option<&Surface> {
        self.index_of(id).map(|i| &self.surfaces[i])
    }

    #[must_use]
    pub fn surface_named(&self, name: &str) -> Option<&Surface> {
        self.surface(SurfaceId::from_name(name))
    }

    #[must_use]
    pub fn portal(&self, id: PortalId) -> Option<&Portal> {
        self.portals.binary_search_by_key(&id, |p| p.id).ok().map(|i| &self.portals[i])
    }

    #[must_use]
    pub fn is_open(&self, id: PortalId) -> bool {
        self.portals.binary_search_by_key(&id, |p| p.id).is_ok_and(|i| self.open[i])
    }

    /// Open portals leading out of a surface.
    pub fn exits(&self, id: SurfaceId) -> impl Iterator<Item = &Portal> + '_ {
        self.index_of(id).into_iter().flat_map(|i| self.exits_at(i).map(|(portal, _)| portal))
    }

    /// Open portals around a dense surface index, with the index of the far side.
    pub(crate) fn exits_at(&self, index: usize) -> impl Iterator<Item = (&Portal, usize)> + '_ {
        let from = self.surfaces[index].id;
        self.around[index].iter().filter(|&&p| self.open[p as usize]).filter_map(move |&p| {
            let portal = &self.portals[p as usize];
            Some((portal, self.index_of(portal.other(from))?))
        })
    }

    pub(crate) fn barriers_at(&self, index: usize) -> &[Barrier] {
        &self.barriers[index]
    }

    /// Boundary stretches of a surface that currently block movement.
    #[must_use]
    pub fn barriers(&self, id: SurfaceId) -> &[Barrier] {
        self.index_of(id).map_or(&[], |i| &self.barriers[i])
    }

    #[must_use]
    pub fn passage_access(&self, id: PassageId) -> Option<Access> {
        let passage = self.passages.iter().find(|p| p.id == id)?;
        let open = passage.portals.iter().all(|&p| self.is_open(p));
        Some(if open { Access::Open } else { Access::Closed })
    }

    /// Opens or closes a passage. Route, collision, and revision change together or not at all.
    /// Returns whether anything changed.
    pub fn set_access(
        &mut self,
        id: PassageId,
        access: Access,
        occupants: &[Footing],
        radius: f32,
    ) -> Result<bool, AccessRejection> {
        let passage =
            self.passages.iter().find(|p| p.id == id).ok_or(AccessRejection::UnknownPassage)?;
        if self.passage_access(id) == Some(access) {
            return Ok(false);
        }
        let portals: Vec<usize> = passage
            .portals
            .iter()
            .filter_map(|p| self.portals.binary_search_by_key(p, |q| q.id).ok())
            .collect();
        let occupied = |footing: &Footing| {
            passage.interior.contains(&footing.surface)
                || portals.iter().any(|&p| {
                    let portal = &self.portals[p];
                    let [a, b] = portal.ends.map(|e| e.xz());
                    let (closest, _) = closest_on_segment(footing.position.xz(), a, b);
                    [portal.a, portal.b].contains(&footing.surface)
                        && closest.distance(footing.position.xz()) < radius
                })
        };
        if access == Access::Closed && occupants.iter().any(occupied) {
            return Err(AccessRejection::Occupied);
        }
        for &p in &portals {
            self.open[p] = access == Access::Open;
        }
        for p in portals {
            for side in [self.portals[p].a, self.portals[p].b] {
                let index = self.index_of(side).expect("portals reference known surfaces");
                self.refresh_barriers(index);
            }
        }
        self.revision += 1;
        Ok(true)
    }

    /// Carries closures over from a previous map. Used when an edit rebuilds the surfaces.
    pub fn adopt_access(&mut self, previous: &Self) {
        for passage in &previous.passages {
            if previous.passage_access(passage.id) == Some(Access::Closed) {
                // A passage that no longer exists has nothing left to close.
                let _ = self.set_access(passage.id, Access::Closed, &[], 0.0);
            }
        }
        self.revision = previous.revision + 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn floor(name: &str, x: (f32, f32), z: (f32, f32), level: f32) -> Surface {
        let boundary = ConvexPolygon::rect(Vec2::new(x.0, z.0), Vec2::new(x.1, z.1));
        Surface::flat(name, boundary, level)
    }

    fn two_rooms() -> WalkPlan {
        let mut plan = WalkPlan::default();
        plan.add(floor("west", (0.0, 4.0), (0.0, 4.0), 0.0));
        plan.add(floor("east", (4.0, 8.0), (1.0, 6.0), 0.0));
        plan.link("west", "east");
        plan.passage("door", &[("west", "east")], &[]);
        plan
    }

    fn standing(map: &WalkMap, name: &str, x: f32, z: f32) -> Footing {
        let surface = map.surface_named(name).unwrap();
        Footing { surface: surface.id, position: surface.at(Vec2::new(x, z)) }
    }

    #[test]
    fn a_portal_is_the_shared_interval_and_the_rest_stays_solid() {
        let map = two_rooms().build().unwrap();
        assert_eq!(map.portals()[0].width(), 3.0);
        let west = map.surface_named("west").unwrap().id;
        let solid: f32 = map.barriers(west).iter().map(|b| b.ends[0].distance(b.ends[1])).sum();
        assert_eq!(solid, 13.0);
    }

    #[test]
    fn corners_and_steps_are_not_portals() {
        let a = floor("a", (0.0, 4.0), (0.0, 4.0), 0.0);
        assert!(shared_edge(&a, &floor("corner", (4.0, 8.0), (4.0, 8.0), 0.0)).is_none());
        assert!(shared_edge(&a, &floor("step", (4.0, 8.0), (0.0, 4.0), 0.1)).is_none());
        assert!(shared_edge(&a, &floor("above", (0.0, 4.0), (0.0, 4.0), 8.0)).is_none());
    }

    #[test]
    fn a_ramp_joins_both_levels() {
        let ramp = Surface::ramp("ramp", Vec3::new(4.0, 0.0, 2.0), Vec3::new(10.0, 3.0, 2.0), 2.0);
        let low = floor("low", (0.0, 4.0), (0.0, 4.0), 0.0);
        let high = floor("high", (10.0, 14.0), (0.0, 4.0), 3.0);
        for side in [&low, &high] {
            let [a, b] = shared_edge(&ramp, side).expect("level joint");
            assert!((a.xz().distance(b.xz()) - 2.0).abs() < 1e-4);
        }
        assert!(shared_edge(&ramp, &floor("beside", (4.0, 10.0), (3.0, 5.0), 0.0)).is_none());
    }

    #[test]
    fn a_street_slopes_through_any_outline() {
        // Level at both ends, with sides that are not parallel.
        let corners = [(0.0, 0.0, 0.0), (4.0, 0.0, 0.0), (3.0, -1.0, 8.0), (0.5, -1.0, 8.0)];
        let corners = corners.map(|(x, y, z)| Vec3::new(x, y, z));
        for turn in 0..4 {
            let mut corners = corners;
            corners.rotate_left(turn);
            let street = Surface::sloped("street", &corners).expect("one plane");
            assert!((street.gradient() - Vec2::new(0.0, -0.125)).length() < 1e-5);
            assert!(corners.iter().all(|c| (street.at(c.xz()) - *c).length() < 1e-4));
        }
        let level = corners.map(|c| Vec3::new(c.x, 2.0, c.z));
        let level = Surface::sloped("level", &level).unwrap();
        assert!(level.is_flat() && level.height_at(Vec2::ONE) == 2.0);
    }

    #[test]
    fn a_warped_stretch_has_to_be_split() {
        let [a, b, c, d] = [
            Vec3::new(0.0, 0.0, 0.0),
            Vec3::new(4.0, 0.0, 0.0),
            Vec3::new(6.0, -1.0, 7.0),
            Vec3::new(1.0, -1.0, 9.0),
        ];
        assert!(Surface::sloped("whole", &[a, b, c, d]).is_none());
        let first = Surface::sloped("first", &[a, b, c]).unwrap();
        let second = Surface::sloped("second", &[a, c, d]).unwrap();
        let [from, to] = shared_edge(&first, &second).expect("the diagonal joins both halves");
        assert!((from.distance(to) - a.distance(c)).abs() < 1e-3);
        // Neither half meets a floor that lies a little too low.
        let beyond = |level: f32| {
            let end = [c, d, Vec3::new(3.0, 0.0, 14.0)].map(|p| Vec3::new(p.x, level, p.z));
            Surface::sloped("beyond", &end).unwrap()
        };
        assert!(shared_edge(&second, &beyond(-1.0)).is_some());
        assert!(shared_edge(&second, &beyond(-1.05)).is_none());
    }

    #[test]
    fn a_floor_needs_a_convex_outline_with_an_area() {
        let at = |x: f32, z: f32| Vec3::new(x, 0.1 * x, z);
        assert!(Surface::sloped("line", &[at(0.0, 0.0), at(1.0, 1.0), at(2.0, 2.0)]).is_none());
        let dart = [at(0.0, 0.0), at(4.0, 0.0), at(1.0, 1.0), at(0.0, 4.0)];
        assert!(Surface::sloped("dart", &dart).is_none());
        assert!(Surface::sloped("none", &[]).is_none());
    }

    #[test]
    fn closing_is_rejected_while_occupied_and_idempotent_afterwards() {
        let mut map = two_rooms().build().unwrap();
        let door = map.passages()[0].id;
        let before = map.clone();
        let blocked =
            map.set_access(door, Access::Closed, &[standing(&map, "west", 3.8, 2.0)], 0.35);
        assert_eq!(blocked, Err(AccessRejection::Occupied));
        assert_eq!(map.revision(), before.revision());
        assert_eq!(map.barriers, before.barriers);

        let clear = [standing(&map, "west", 1.0, 2.0)];
        assert_eq!(map.set_access(door, Access::Closed, &clear, 0.35), Ok(true));
        assert_eq!(map.set_access(door, Access::Closed, &clear, 0.35), Ok(false));
        assert_eq!(map.revision(), before.revision() + 1);
        assert!(!map.is_open(map.portals()[0].id));

        assert_eq!(map.set_access(door, Access::Open, &clear, 0.35), Ok(true));
        assert_eq!(map.barriers, before.barriers);
    }

    #[test]
    fn declaration_order_does_not_change_the_map() {
        let forward = two_rooms().build().unwrap();
        let mut plan = two_rooms();
        plan.surfaces.reverse();
        plan.links[0] = Link { a: "east".into(), b: "west".into() };
        let reversed = plan.build().unwrap();
        assert_eq!(forward.surfaces(), reversed.surfaces());
        assert_eq!(forward.portals()[0].id, reversed.portals()[0].id);
    }

    #[test]
    fn removing_a_surface_withdraws_its_links_and_passages() {
        let mut plan = two_rooms();
        assert!(plan.remove("east"));
        assert!(!plan.remove("east"));
        let map = plan.build().unwrap();
        assert_eq!((map.portals().len(), map.passages().len()), (0, 0));
    }

    #[test]
    fn invalid_plans_name_the_offending_surface() {
        let mut plan = two_rooms();
        plan.link("west", "attic");
        assert_eq!(plan.build().unwrap_err(), PlanError::UnknownSurface("attic".into()));
        let mut plan = two_rooms();
        plan.add(floor("island", (20.0, 24.0), (0.0, 4.0), 0.0));
        plan.link("west", "island");
        assert!(matches!(plan.build(), Err(PlanError::NoSharedEdge(..))));
    }
}
