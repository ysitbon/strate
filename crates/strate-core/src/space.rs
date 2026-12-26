//! Volumes that people occupy: rooms, halls, courtyards, covered passages.
//!
//! A space says which floors belong together, how far they extend in plan, and how high they
//! are clear. Its elevation is that of its floors, so stairs and split levels need nothing
//! more. Openings are derived from the portals of the walk map. Large or bent places are
//! described as several spaces side by side.

use std::collections::BTreeMap;
use std::fmt;

use glam::{Vec2, Vec3};

use crate::geometry::ConvexPolygon;
use crate::id::{SpaceId, SurfaceId};
use crate::surface::{Portal, Surface, WalkMap};

#[derive(Clone, Debug, PartialEq)]
pub struct Space {
    pub id: SpaceId,
    pub name: String,
    pub floors: Vec<SurfaceId>,
    /// Interior extent in plan, up to the face of the walls.
    pub outline: ConvexPolygon,
    /// Clear height above the local floor. Infinite when open to the sky.
    pub height: f32,
}

impl Space {
    /// The floor at a plan position, or the nearest one, and its elevation there.
    #[must_use]
    pub fn floor_at<'a>(&self, map: &'a WalkMap, p: Vec2) -> Option<(&'a Surface, f32)> {
        let floors = self.floors.iter().filter_map(|id| map.surface(*id));
        let nearest = floors.max_by(|a, b| {
            let inside = |s: &Surface| s.boundary.inside_distance(p).min(0.0);
            inside(a).total_cmp(&inside(b)).then(b.id.cmp(&a.id))
        })?;
        let (low, high) = nearest.elevation_range();
        Some((nearest, nearest.height_at(p).clamp(low, high)))
    }

    /// Points of a square grid over the outline, at floor level. The grid is anchored to the
    /// world, so two overlapping spaces share their points.
    #[must_use]
    pub fn floor_grid(&self, map: &WalkMap, spacing: f32) -> Vec<Vec3> {
        let at = |p: Vec2| self.floor_at(map, p).map(|(_, y)| Vec3::new(p.x, y, p.y));
        self.outline.grid(spacing).into_iter().filter_map(at).collect()
    }
}

/// What a world declares. Floors are given by name.
#[derive(Clone, Debug, PartialEq)]
pub struct SpacePlan {
    pub name: String,
    pub floors: Vec<String>,
    pub height: f32,
    /// Needed when the interior is wider than its floors. Defaults to their convex hull.
    pub outline: Option<ConvexPolygon>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SpaceError {
    UnknownFloor { space: String, floor: String },
    SharedFloor { floor: String },
    Duplicate(String),
    Degenerate(String),
}

impl fmt::Display for SpaceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownFloor { space, floor } => write!(f, "`{space}` has no floor `{floor}`"),
            Self::SharedFloor { floor } => write!(f, "`{floor}` belongs to two spaces"),
            Self::Duplicate(name) => write!(f, "`{name}` is declared twice"),
            Self::Degenerate(name) => write!(f, "`{name}` has no usable extent"),
        }
    }
}

impl std::error::Error for SpaceError {}

/// The spaces of a map. A floor belongs to one space at most.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Spaces {
    spaces: BTreeMap<SpaceId, Space>,
    by_floor: BTreeMap<SurfaceId, SpaceId>,
}

impl Spaces {
    pub fn new(
        map: &WalkMap,
        plans: impl IntoIterator<Item = SpacePlan>,
    ) -> Result<Self, SpaceError> {
        let mut out = Self::default();
        for plan in plans {
            let id = SpaceId::from_name(&plan.name);
            let mut floors = Vec::with_capacity(plan.floors.len());
            let mut corners = Vec::new();
            for floor in plan.floors {
                let Some(surface) = map.surface_named(&floor) else {
                    return Err(SpaceError::UnknownFloor { space: plan.name, floor });
                };
                if out.by_floor.insert(surface.id, id).is_some() {
                    return Err(SpaceError::SharedFloor { floor });
                }
                floors.push(surface.id);
                corners.extend_from_slice(surface.boundary.points());
            }
            let outline = plan.outline.or_else(|| ConvexPolygon::hull(corners));
            let Some(outline) = outline.filter(|_| !floors.is_empty() && plan.height > 0.0) else {
                return Err(SpaceError::Degenerate(plan.name));
            };
            let space = Space { id, name: plan.name, floors, outline, height: plan.height };
            if let Some(previous) = out.spaces.insert(id, space) {
                return Err(SpaceError::Duplicate(previous.name));
            }
        }
        Ok(out)
    }

    /// Spaces in stable identity order.
    pub fn iter(&self) -> impl ExactSizeIterator<Item = &Space> + '_ {
        self.spaces.values()
    }

    #[must_use]
    pub fn get(&self, id: SpaceId) -> Option<&Space> {
        self.spaces.get(&id)
    }

    /// The space a floor belongs to. Floors outside any space are open ground.
    #[must_use]
    pub fn of_floor(&self, floor: SurfaceId) -> Option<&Space> {
        self.get(*self.by_floor.get(&floor)?)
    }

    /// Portals between a space and the rest, open or closed, with the floor beyond each.
    pub fn openings<'a>(
        &'a self,
        map: &'a WalkMap,
        space: &'a Space,
    ) -> impl Iterator<Item = (&'a Portal, SurfaceId)> + 'a {
        let own = |id: SurfaceId| self.by_floor.get(&id) == Some(&space.id);
        space.floors.iter().flat_map(move |&floor| {
            let exits = map.exits(floor).map(move |p| (p, p.other(floor)));
            exits.filter(move |(_, beyond)| !own(*beyond))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::surface::WalkPlan;

    fn rect(x: [f32; 2], z: [f32; 2]) -> ConvexPolygon {
        ConvexPolygon::rect(Vec2::new(x[0], z[0]), Vec2::new(x[1], z[1]))
    }

    /// A hall, a flight that climbs out of it, a landing, and a room right above the hall.
    fn map() -> WalkMap {
        let mut plan = WalkPlan::default();
        plan.add(Surface::flat("hall", rect([0.0, 8.0], [0.0, 8.0]), 0.0));
        plan.add(Surface::ramp("flight", Vec3::new(8.0, 0.0, 4.0), Vec3::new(14.0, 3.0, 4.0), 2.0));
        plan.add(Surface::flat("landing", rect([14.0, 17.0], [0.0, 8.0]), 3.0));
        plan.add(Surface::flat("above", rect([0.0, 8.0], [0.0, 8.0]), 4.0));
        plan.link("hall", "flight");
        plan.link("flight", "landing");
        plan.build().unwrap()
    }

    fn plan(name: &str, floors: &[&str]) -> SpacePlan {
        let floors = floors.iter().map(|f| f.to_string()).collect();
        SpacePlan { name: name.into(), floors, height: 3.0, outline: None }
    }

    #[test]
    fn stacked_floors_belong_to_different_spaces() {
        let map = map();
        let spaces =
            Spaces::new(&map, [plan("lower", &["hall", "flight"]), plan("upper", &["above"])])
                .unwrap();
        let name = |floor: &str| spaces.of_floor(SurfaceId::from_name(floor)).map(|s| &*s.name);
        assert_eq!(name("hall"), Some("lower"));
        assert_eq!(name("above"), Some("upper"));
        assert_eq!(name("landing"), None, "open ground");
    }

    #[test]
    fn the_elevation_follows_each_floor() {
        let map = map();
        let spaces = Spaces::new(&map, [plan("lower", &["hall", "flight"])]).unwrap();
        let space = spaces.iter().next().unwrap();
        let level = |x: f32, z: f32| space.floor_at(&map, Vec2::new(x, z)).unwrap().1;
        assert_eq!(level(2.0, 2.0), 0.0);
        assert!((level(11.0, 4.0) - 1.5).abs() < 1e-4, "halfway up the flight");
        assert!((level(14.5, 4.0) - 3.0).abs() < 1e-4, "never above its last step");
        let grid = space.floor_grid(&map, 1.0);
        assert!(grid.iter().any(|p| p.y == 0.0) && grid.iter().any(|p| p.y > 2.0));
    }

    #[test]
    fn openings_lead_out_of_the_space_only() {
        let map = map();
        let spaces = Spaces::new(&map, [plan("lower", &["hall", "flight"])]).unwrap();
        let space = spaces.iter().next().unwrap();
        let beyond: Vec<_> = spaces.openings(&map, space).map(|(_, floor)| floor).collect();
        assert_eq!(beyond, [SurfaceId::from_name("landing")]);
    }

    #[test]
    fn inconsistent_plans_are_rejected() {
        let map = map();
        let build = |plans: Vec<SpacePlan>| Spaces::new(&map, plans).unwrap_err();
        assert!(matches!(build(vec![plan("a", &["cellar"])]), SpaceError::UnknownFloor { .. }));
        assert!(matches!(
            build(vec![plan("a", &["hall"]), plan("b", &["hall"])]),
            SpaceError::SharedFloor { .. }
        ));
        assert!(matches!(
            build(vec![plan("a", &["hall"]), plan("a", &["landing"])]),
            SpaceError::Duplicate(_)
        ));
        assert!(matches!(build(vec![plan("a", &[])]), SpaceError::Degenerate(_)));
    }
}
