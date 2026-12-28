//! The ground a person needs to understand: the space they occupy, the ones they are about to
//! enter, and the open ground around them.
//!
//! This is what the masses in front of the camera are judged against, instead of the figure
//! alone.

use std::collections::VecDeque;

use bevy::math::Vec3Swizzles;
use bevy::prelude::*;
use strate_core::geometry::{Bounds, ConvexPolygon, closest_on_segment};
use strate_core::id::{SpaceId, SurfaceId};
use strate_core::space::{Space, Spaces};
use strate_core::structure::{Role, Structure};
use strate_core::surface::{Footing, Portal, WalkMap};
use strate_core::vicinity::{Entry, Vicinity};

/// The world a focus is taken from.
#[derive(Clone, Copy)]
pub struct Site<'a> {
    pub map: &'a WalkMap,
    pub spaces: &'a Spaces,
    pub structure: &'a Structure,
    /// Floors of a storey that is cut away. The one a stair arrives at shows all the same.
    pub away: &'a dyn Fn(SurfaceId) -> bool,
    /// Floors of a building that the figure has not entered.
    pub closed: &'a dyn Fn(SurfaceId) -> bool,
    /// Floors of the storey in use of a declared building.
    pub level: &'a dyn Fn(SurfaceId) -> bool,
}

/// Points in one patch, so that a set of them fits in a word.
const SAMPLES: usize = 64;
/// Height of the points above the ground, in meters.
const RAISED: f32 = 0.05;
/// Height between the feet and a doorway from which it belongs to another storey, in meters.
/// A declared building tells its storeys itself.
const STOREY: f32 = 2.5;
/// Distance added before a space that was shown is left out again. Its walls would otherwise rise
/// and sink around every doorway. Short, so that a place looks the same whichever way one came.
const LEAVE: f32 = 2.0;
/// The same from a stair, where every flight turns the figure around.
const LEAVE_CLIMBING: f32 = 5.5;
/// A space just left keeps its claim up to this walk from it, in meters. Hesitating on its
/// threshold would otherwise change what encloses it. Any longer, and the walls of the room one
/// enters would wait for the one behind.
const LINGER: f32 = 0.25;
/// Walk added before the floor of another storey leaves the view again, in meters.
const DEPART: f32 = 1.5;
/// Walk to a floor of another storey from which it shows, in meters. It is where a stair ends.
const ARRIVE: f32 = 2.5;
/// Height of the point that stands for a doorway or a gate.
const DOORWAY: f32 = 1.0;
/// Highest point of the walls of a space to keep in view, in meters. A share of its clear height
/// is enough when the space is lower.
const WALLS: f32 = 4.0;
/// Distance kept from those walls.
const INSET: f32 = 0.35;
/// A doorway or a gate counts as much as this many points of floor.
const DOORWAY_WEIGHT: f32 = 2.0;
/// The same for a point on a column that stands along a space.
const COLUMN_WEIGHT: f32 = 3.0;
/// Smallest half width of such a column. Thinner ones are part of a wall.
const STOUT: f32 = 0.4;

/// Height that a standing person still looks over, in meters.
pub const WAIST: f32 = 1.3;

/// A point that should stay in view.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sample {
    pub at: Vec3,
    pub weight: f32,
}

/// What an area may ask of the building around the figure.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Claim {
    /// The figure is in it, or left it a step ago. Walls that hide it are lowered.
    Place,
    /// One could walk there. It shows over the walls and through the doorways, and moves none of
    /// them: a wall between two rooms says more than the floor behind it.
    Surroundings,
}

/// One area judged on its own, so that a small room is not outweighed by a large street.
#[derive(Clone, Debug, PartialEq)]
pub struct Patch {
    /// `None` for open ground.
    pub space: Option<SpaceId>,
    pub floors: Vec<SurfaceId>,
    pub samples: Vec<Sample>,
    pub claim: Claim,
}

impl Patch {
    pub fn total(&self) -> f32 {
        self.samples.iter().map(|s| s.weight).sum()
    }

    /// Elevation of its lowest ground.
    pub fn lowest(&self) -> f32 {
        self.samples.iter().map(|s| s.at.y).fold(f32::MAX, f32::min) - RAISED
    }
}

/// Areas to show, the one under the feet first.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Focus {
    pub patches: Vec<Patch>,
    /// Connected floors around the feet, wherever they belong.
    pub vicinity: Vicinity,
}

/// How far around the feet to look, in meters.
#[derive(Clone, Copy, Debug)]
pub struct Reach {
    /// Radius of the open ground to show.
    pub ground: f32,
    /// Distance at which the space behind an open doorway starts to show.
    pub doorway: f32,
}

impl Focus {
    pub fn around(site: Site, footing: Footing, reach: Reach, previous: &Self) -> Self {
        let Site { map, spaces, .. } = site;
        let enters = |portal: &Portal| {
            [portal.a, portal.b].iter().all(|id| *id == footing.surface || !(site.closed)(*id))
        };
        let vicinity = Vicinity::around(map, footing, reach.doorway + LEAVE_CLIMBING, enters);
        let occupied = spaces.of_floor(footing.surface);
        let leave =
            if occupied.is_some_and(|s| climbs(map, &s.floors)) { LEAVE_CLIMBING } else { LEAVE };
        let former = |floor: SurfaceId, space: Option<&Space>| {
            let same = |p: &&Patch| {
                p.floors.contains(&floor) || (space.is_some() && p.space == space.map(|s| s.id))
            };
            previous.patches.iter().find(same)
        };
        // Whatever surface the feet are on, the same places show from the same spot.
        let shown = |id: SurfaceId| {
            let was = previous.floors().any(|f| f == id);
            let limit = ARRIVE + if was { DEPART } else { 0.0 };
            !(site.away)(id) || vicinity.entry(id).is_some_and(|e| e.distance < limit)
        };
        let mut near: Vec<(SurfaceId, Entry)> = vicinity.floors().collect();
        near.sort_by(|a, b| a.1.distance.total_cmp(&b.1.distance).then(a.0.cmp(&b.0)));
        let mut entered: Vec<(&Space, Claim)> =
            occupied.iter().map(|s| (*s, Claim::Place)).collect();
        let mut open: VecDeque<SurfaceId> = VecDeque::new();
        if occupied.is_none() {
            open.push_back(footing.surface);
        }
        for (floor, entry) in near {
            let space = spaces.of_floor(floor);
            let former = former(floor, space);
            let limit = reach.doorway + if former.is_some() { leave } else { 0.0 };
            let apart = (entry.at.y - footing.position.y).abs() >= STOREY && !(site.level)(floor);
            if entry.distance >= limit || apart {
                continue;
            }
            match space {
                Some(space) if entered.iter().all(|(s, _)| s.id != space.id) => {
                    let was = former.is_some_and(|p| p.claim == Claim::Place);
                    let stays = was && entry.distance < LINGER;
                    entered.push((space, if stays { Claim::Place } else { Claim::Surroundings }));
                }
                Some(_) => {}
                None => open.push_back(floor),
            }
        }
        // Open ground spreads through its own portals.
        let feet = footing.position.xz();
        let away = |portal: &Portal| {
            let [a, b] = portal.ends.map(|p| p.xz());
            closest_on_segment(feet, a, b).0.distance(feet)
        };
        let mut ground: Vec<SurfaceId> = Vec::new();
        while let Some(floor) = open.pop_front() {
            if ground.contains(&floor) {
                continue;
            }
            ground.push(floor);
            for portal in map.exits(floor).filter(|p| away(p) < reach.ground) {
                let beyond = portal.other(floor);
                if spaces.of_floor(beyond).is_none() {
                    open.push_back(beyond);
                }
            }
        }
        ground.retain(|id| shown(*id));
        let patch = |&(space, claim): &(&Space, Claim)| {
            let floors: Vec<_> = space.floors.iter().copied().filter(|id| shown(*id)).collect();
            if floors.len() == space.floors.len() || Some(space.id) == occupied.map(|s| s.id) {
                return Patch { claim, ..indoors(site, space) };
            }
            arrival(map, floors)
        };
        let mut patches: Vec<Patch> = entered.iter().map(patch).collect();
        if !ground.is_empty() {
            let patch = outdoors(map, ground, feet, reach.ground);
            // What is under the feet comes first.
            if occupied.is_none() {
                patches.insert(0, Patch { claim: Claim::Place, ..patch });
            } else {
                patches.push(patch);
            }
        }
        patches.retain(|p| !p.samples.is_empty());
        Self { patches, vicinity }
    }

    pub fn floors(&self) -> impl Iterator<Item = SurfaceId> + '_ {
        self.patches.iter().flat_map(|p| p.floors.iter().copied())
    }
}

/// Whether floors climb by more than a person looks over.
pub fn climbs(map: &WalkMap, floors: &[SurfaceId]) -> bool {
    let ranges = floors.iter().filter_map(|id| map.surface(*id)).map(|s| s.elevation_range());
    let (low, high) = ranges.fold((f32::MAX, f32::MIN), |(a, b), (l, h)| (a.min(l), b.max(h)));
    high - low > WAIST
}

/// The finest grid that leaves room for the marks, which may take up to half of the points.
fn sampled(points: impl Fn(f32) -> Vec<Sample>, mut marks: Vec<Sample>) -> Vec<Sample> {
    marks.truncate(SAMPLES / 2);
    let room = SAMPLES - marks.len();
    let spacings = (0..).map(|i| 1.0 + 0.25 * i as f32);
    let mut samples = spacings.map(points).find(|s| s.len() <= room).unwrap_or_default();
    samples.extend(marks);
    samples
}

fn doorway(portal: &Portal) -> Sample {
    Sample { at: portal.middle() + Vec3::Y * DOORWAY, weight: DOORWAY_WEIGHT }
}

/// Points halfway up around a space. The floor alone says little about its volume.
fn walls(map: &WalkMap, space: &Space) -> Vec<Sample> {
    let height = if space.height.is_finite() { 0.5 * space.height } else { DOORWAY };
    let center = space.outline.center();
    let around = space.outline.edges().flat_map(|(a, b)| [a, a.midpoint(b)]);
    around
        .filter_map(|p| {
            let p = p + (center - p).normalize_or_zero() * INSET;
            let (_, floor) = space.floor_at(map, p)?;
            Some(Sample { at: p.extend(floor + height.min(WALLS)).xzy(), weight: 1.0 })
        })
        .collect()
}

/// Points on the columns that stand along a space, on the face turned toward it. They carry
/// the scale of the place, so they have to stay in sight up to a good part of their height.
fn columns(site: Site, space: &Space) -> Vec<Sample> {
    let Site { map, structure, .. } = site;
    let center = space.outline.center();
    let Some((_, floor)) = space.floor_at(map, center).filter(|_| space.height.is_finite()) else {
        return Vec::new();
    };
    let (min, max) = space.outline.bounds();
    let bounds = Bounds { min: min.extend(floor).xzy(), max: max.extend(floor + 1.0).xzy() };
    let near = structure.solids().parts_near(&bounds, 0.5);
    let stands = |part: &strate_core::structure::Part| {
        let half = part.shape.half;
        let own = part.shape.bounds();
        part.role == Role::Column
            && half.x.min(half.z) > STOUT
            && own.min.y < floor + 0.5
            && own.max.y > floor + 0.5 * space.height
            && part.shape.footprint().is_some_and(|f| f.gap(&space.outline) < 0.5)
    };
    near.iter()
        .filter_map(|id| structure.part(*id))
        .filter(|part| stands(part))
        .flat_map(|part| {
            let p = part.shape.center.xz();
            let face = part.shape.half.xz().length() + INSET;
            let p = p + (center - p).normalize_or_zero() * face;
            let at = |share: f32| p.extend(floor + share * space.height).xzy();
            [0.4, 0.7].map(|share| Sample { at: at(share), weight: COLUMN_WEIGHT })
        })
        // A column behind a wall belongs to the next room.
        .filter(|s| {
            let mut around = near.iter().filter_map(|id| structure.part(*id));
            !around.any(|part| part.shape.meets_segment(s.at, s.at, 0.0))
        })
        .collect()
}

/// The whole of a space, with its walls, columns, and doorways.
fn indoors(site: Site, space: &Space) -> Patch {
    let Site { map, spaces, .. } = site;
    let grid = |spacing| {
        let points = space.floor_grid(map, spacing).into_iter();
        points.map(|at| Sample { at: at + Vec3::Y * RAISED, weight: 1.0 }).collect()
    };
    let doorways = spaces.openings(map, space).map(|(portal, _)| doorway(portal));
    let marks = doorways.chain(columns(site, space)).chain(walls(map, space)).collect();
    Patch {
        space: Some(space.id),
        floors: space.floors.clone(),
        samples: sampled(grid, marks),
        claim: Claim::Surroundings,
    }
}

/// Floors of the next storey, before the rest of it shows.
fn arrival(map: &WalkMap, floors: Vec<SurfaceId>) -> Patch {
    let grid = |spacing| {
        let shown = floors.iter().filter_map(|id| map.surface(*id));
        let points = shown.flat_map(|s| s.boundary.grid(spacing).into_iter().map(|p| s.at(p)));
        points.map(|at| Sample { at: at + Vec3::Y * RAISED, weight: 1.0 }).collect()
    };
    let samples = sampled(grid, Vec::new());
    Patch { space: None, floors, samples, claim: Claim::Surroundings }
}

/// Streets, docks, and bridges within reach. Points matter less toward the rim, so that none
/// appears or leaves abruptly while walking.
fn outdoors(map: &WalkMap, floors: Vec<SurfaceId>, feet: Vec2, reach: f32) -> Patch {
    let weight = |p: Vec2| 1.0 - p.distance_squared(feet) / (reach * reach);
    let disk = ConvexPolygon::rect(feet - Vec2::splat(reach), feet + Vec2::splat(reach));
    let shown = || floors.iter().filter_map(|id| map.surface(*id));
    let grid = |spacing| {
        let near = shown().filter_map(|s| Some((s, s.boundary.intersection(&disk)?)));
        near.flat_map(|(s, part)| part.grid(spacing).into_iter().map(move |p| (s, p)))
            .filter(|(_, p)| weight(*p) > 0.0)
            .map(|(s, p)| Sample { at: s.at(p) + Vec3::Y * RAISED, weight: weight(p) })
            .collect()
    };
    // A closed gate explains why the way stops.
    let gates = map
        .portals()
        .iter()
        .filter(|p| !map.is_open(p.id) && (floors.contains(&p.a) || floors.contains(&p.b)))
        .filter(|p| weight(p.middle().xz()) > 0.0)
        .map(doorway)
        .collect();
    let samples = sampled(grid, gates);
    Patch { space: None, floors, samples, claim: Claim::Surroundings }
}

#[cfg(test)]
mod tests {
    use super::*;
    use district_demo::{District, Layout};

    const REACH: Reach = Reach { ground: 8.0, doorway: 3.5 };

    fn seen(district: &District, surface: &str, x: f32, z: f32, previous: &Focus) -> Focus {
        let surface = district.map.surface_named(surface).unwrap();
        let footing = Footing { surface: surface.id, position: surface.at(Vec2::new(x, z)) };
        let District { map, spaces, structure, .. } = district;
        Focus::around(
            Site {
                map,
                spaces,
                structure,
                away: &|_| false,
                closed: &|_| false,
                level: &|_| false,
            },
            footing,
            REACH,
            previous,
        )
    }

    fn names(district: &District, focus: &Focus) -> Vec<String> {
        let name = |p: &Patch| {
            p.space.map_or("open".into(), |id| district.spaces.get(id).unwrap().name.clone())
        };
        focus.patches.iter().map(name).collect()
    }

    #[test]
    fn a_space_is_shown_whole_from_anywhere_inside() {
        let district = District::reference();
        let none = Focus::default();
        let corner = seen(&district, "upper-nave", -26.0, -20.0, &none);
        let middle = seen(&district, "upper-nave", -22.0, -22.0, &none);
        assert_eq!(names(&district, &corner)[0], "nave");
        assert_eq!(corner.patches[0].samples, middle.patches[0].samples);
        let spread = |axis: usize| {
            let along = middle.patches[0].samples.iter().map(|s| s.at[axis]);
            along.clone().fold(f32::MIN, f32::max) - along.fold(f32::MAX, f32::min)
        };
        assert!(spread(0) > 9.0 && spread(2) > 9.0, "the whole hall");
    }

    #[test]
    fn a_doorway_shows_the_next_room_on_approach_and_hides_it_later() {
        let district = District::reference();
        let hall = |z: f32, previous: &Focus| seen(&district, "house/hall", 36.0, z, previous);
        let far = hall(19.0, &Focus::default());
        assert_eq!(names(&district, &far), ["toll-house/hall"]);
        let close = hall(16.0, &far);
        assert_eq!(names(&district, &close), ["toll-house/hall", "toll-house/lobby"]);
        // Between the two distances the answer depends on where one comes from.
        assert_eq!(hall(16.9, &far).patches.len(), 1);
        assert_eq!(hall(16.9, &close).patches.len(), 2);
        assert_eq!(hall(18.0, &close).patches.len(), 2, "a few steps back change nothing");
        assert_eq!(hall(18.6, &close).patches.len(), 1, "further back, the way there is forgotten");
        // Being in view gives the next room no say in the walls of this one.
        let claims: Vec<Claim> = close.patches.iter().map(|p| p.claim).collect();
        assert_eq!(claims, [Claim::Place, Claim::Surroundings]);
    }

    #[test]
    fn the_ground_under_the_feet_counts_as_a_place_outdoors_too() {
        let district = District::reference();
        let bridge = seen(&district, "great-bridge", 3.0, -3.0, &Focus::default());
        assert_eq!(bridge.patches[0].claim, Claim::Place);
    }

    #[test]
    fn open_ground_never_includes_a_street_that_is_merely_below() {
        let district = District::reference();
        let bridge = seen(&district, "great-bridge", 3.0, -3.0, &Focus::default());
        assert_eq!(names(&district, &bridge), ["open"]);
        assert!(bridge.patches[0].samples.iter().all(|s| s.at.y > 5.5));
    }

    #[test]
    fn a_closed_gate_stays_part_of_the_picture() {
        let mut district = District::reference();
        let gate = strate_core::id::PassageId::from_name(district_demo::UPPER_ASCENT);
        let closed = strate_core::surface::Access::Closed;
        district.map.set_access(gate, closed, &[], 0.35).unwrap();
        let street = seen(&district, "street/terrace", 22.0, 0.5, &Focus::default());
        let heavy: Vec<_> =
            street.patches[0].samples.iter().filter(|s| s.weight == DOORWAY_WEIGHT).collect();
        assert_eq!(heavy.len(), 1, "one gate within reach");
        assert!(street.patches[0].samples.iter().all(|s| s.at.z > -2.1), "nothing beyond it");
    }

    #[test]
    fn a_set_of_samples_fits_in_a_word_everywhere() {
        for district in Layout::ALL.map(District::of) {
            for surface in district.map.surfaces() {
                let at = surface.boundary.center();
                let focus = seen(&district, &surface.name, at.x, at.y, &Focus::default());
                assert!(!focus.patches.is_empty(), "{}", surface.name);
                for patch in &focus.patches {
                    assert!((1..=SAMPLES).contains(&patch.samples.len()), "{}", surface.name);
                }
            }
        }
    }
}
