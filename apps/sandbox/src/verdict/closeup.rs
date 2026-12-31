//! What a camera at the height of a person does to the decisions taken for one that looks down.
//!
//! The other rules open the city like a model seen from above. A wall cut at 1.8 m then hides two
//! meters of ground. Seen from 12 degrees, the same wall hides eight, and the figure with them, while
//! a ceiling above the camera hides nothing at all. So the closer the camera, the less has to stay in
//! view, down to the figure and the ground at its feet, and the more of the city stands again.
//!
//! Every wall, storey and building ends in one of three states, and in no other:
//!
//! - **Whole**, when nothing that has to be seen is behind it.
//! - **Cut** as the other rules say.
//! - **Gone**, when what they leave of it still hides the figure.
//!
//! Nothing here depends on one distance. What has to stay in view shrinks as the camera comes
//! closer, so walls stand again one after the other, from the furthest one to the nearest. From the
//! chosen framing and beyond, this rule does not exist.

use super::*;
use crate::camera::{AIM_HEIGHT, ROOM, near_plane};
use crate::zoom::Curve;

/// Heights of the points that stand for the figure, and their distance to its middle on both sides,
/// in meters.
const FIGURE: [f32; 5] = [0.15, 0.55, 0.95, 1.3, 1.65];
const SHOULDER: f32 = 0.22;
/// Ground that stays in view around the feet from the closest view, in meters.
const FOOTING: f32 = 1.5;
/// Share of that ground that a wall may hide while it is whole, before it falls and before it stands
/// again.
const GROUND: [f32; 2] = [0.3, 0.12];
/// Kept clear around the lines of sight, in meters: by a wall that is whole, and by one that would
/// be. The view would change with every step otherwise.
const CLEAR: [f32; 2] = [0.08, 0.35];
/// Share of the figure that a wall may hide from the closest view, and that its posts and pilasters
/// may. One sees around those, unless they stand right in front.
const GLIMPSE: f32 = 0.1;
const SLIVER: f32 = 0.35;
/// Share of what hides the figure that keeps a wall away once it has left.
const STAY: f32 = 0.4;
/// The camera is judged from a little further back, as an offset of the zoom. A wall has left by the
/// time the camera passes through its place.
const BACK: f32 = 0.1;
/// Spacing of the places that stand for a flight, in meters.
const TREADS: f32 = 1.2;
/// Walls this far away stand again halfway between the framing and the closest view, in meters.
const PLAN: f32 = 5.0;
/// Distance added for a wall that was cut, in meters.
const AGAIN: f32 = 0.5;

/// How close the camera is, and where.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Closeup {
    /// From 0, at the chosen framing and beyond, to 1, at the nearest view.
    pub share: f32,
    /// Way from the feet to the camera.
    pub offset: Vec3,
}

impl Closeup {
    pub fn of(curve: &Curve, zoom: f32, view: impl Fn(crate::camera::Look) -> Vec3) -> Self {
        let share = curve.closeness(zoom);
        if share <= 0.0 {
            return Self::default();
        }
        let mut look = curve.at(zoom);
        look.lens.distance *= BACK.exp();
        Self { share, offset: view(look) }
    }

    /// Radius of the ground that stays in view, in meters: of the place in use, and of what is
    /// around it.
    fn radii(&self) -> [f32; 2] {
        let place = FOOTING / (self.share * self.share);
        [place, place - FOOTING]
    }

    /// How much of [`GROUND`] applies. Next to the framing, whatever hides ground still leaves.
    fn spared(&self) -> f32 {
        (2.0 * self.share).min(1.0)
    }

    /// Radius within which walls keep the height that shows the plan of the place, in meters. Those
    /// further out stand first, and none is cut for that from the closest view.
    fn plan(&self) -> f32 {
        PLAN * (1.0 / self.share - 1.0)
    }

    /// Share of the figure that what is left of a wall may hide.
    fn tolerated(&self) -> f32 {
        ((1.0 - self.share) * (1.0 - self.share)).max(GLIMPSE)
    }
}

/// What stands or leaves as one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Unit {
    /// Everything of a building above the storey in use.
    Above(usize),
    /// The roof of a room in a building that was not declared.
    Roof(GroupId),
    /// A building in front, or a wing of one.
    Wing(usize),
    /// A wall from one end to the other, with its posts, sills and lintels.
    Panel(usize),
}

/// One place of the figure, with the lines that lead from it to the camera.
struct Stance {
    eye: Vec3,
    points: Vec<Vec3>,
    sight: Sight,
    /// Where the near plane may be, between the camera and the place it is judged from.
    lens: [Vec3; 2],
    /// Whether walls answer to it, and not only posts.
    walls: bool,
}

/// Numbers the walls. Parts of one wall touch one another and lie in one plane.
pub(super) fn panels(assembly: &Assembly, masses: &mut [Mass]) {
    fn root(of: &mut [usize], mut i: usize) -> usize {
        while of[i] != i {
            of[i] = of[of[i]];
            i = of[i];
        }
        i
    }
    let in_wall = |mass: &Mass| {
        mass.surface.is_none() && matches!(mass.role, Role::Wall | Role::Column | Role::Beam)
    };
    let mut of: Vec<usize> = (0..masses.len()).collect();
    for i in 0..masses.len() {
        let wall = &masses[i];
        if wall.role != Role::Wall || assembly.host(i) != i {
            continue;
        }
        let across = lengthwise(&wall.solid).0.xz();
        // A pier is higher than it is long.
        let across = match level_axes(&wall.solid) {
            _ if across.length() > 0.1 => across.normalize().perp(),
            Some((_, across)) => across.normalize_or_zero(),
            None => continue,
        };
        let same = |j: usize| {
            let other = &masses[j];
            let offset = (other.solid.center - wall.solid.center).xz();
            let level = other.bounds.max.y.min(wall.bounds.max.y + PROUD)
                > other.bounds.min.y.max(wall.bounds.min.y - PROUD);
            in_wall(other)
                && assembly.host(j) == j
                && other.building == wall.building
                && other.owner == wall.owner
                && offset.dot(across).abs() < 0.5 * ALIGNED
                && level
                && !ends_at(other, wall)
        };
        let near = assembly.supports(i).chain(assembly.carried(i));
        for j in near.filter(|j| same(*j)).collect::<Vec<_>>() {
            let (a, b) = (root(&mut of, i), root(&mut of, j));
            of[a.max(b)] = a.min(b);
        }
    }
    for (i, mass) in masses.iter_mut().enumerate() {
        mass.panel = root(&mut of, i);
    }
}

impl Scene<'_> {
    /// Gives every wall in question its state for a camera that is closer than the framing.
    pub(super) fn come_closer(&self, previous: &Verdicts, chosen: &mut BTreeMap<usize, Verdict>) {
        if !self.settings.up_close || self.close.share <= 0.0 || !self.is_shared() {
            return;
        }
        let stances = self.stances();
        // Parts that would stand again, and those that something of is left.
        let mut units: BTreeMap<Unit, Vec<usize>> = BTreeMap::new();
        for (&i, verdict) in chosen.iter().filter(|(i, _)| self.may_change(**i)) {
            units.entry(self.unit(i, *verdict)).or_default().push(i);
        }
        let ground = self.ground();
        let entered: BTreeSet<usize> = self.looked_through(previous).into_iter().collect();
        let mut whole: BTreeSet<Unit> = BTreeSet::new();
        for (&unit, members) in &units {
            if matches!(unit, Unit::Wing(wing) if entered.contains(&wing)) {
                continue;
            }
            // Nothing is known of what gave way for another side.
            let known = !previous.is_empty() && !self.has_turned();
            let stood = known && members.iter().any(|i| !previous.contains_key(self.part(*i)));
            if self.may_stand(unit, members, &stances, &ground, stood) {
                whole.insert(unit);
            }
        }
        for (unit, members) in &units {
            for &i in members.iter().filter(|_| whole.contains(unit)) {
                // A wall that goes on above a storey that is not drawn ends with that storey.
                let open = |b: usize| !whole.contains(&Unit::Above(b));
                let ceiling = self.storey(i).filter(|_| self.mass(i).building.is_some_and(open));
                let ceiling = ceiling.map_or(f32::INFINITY, |storey| storey.ceiling);
                let verdict = chosen.get_mut(&i).expect("it was chosen above");
                if self.mass(i).bounds.max.y > ceiling + BEARING {
                    verdict.treatment = Treatment::CutAt(ceiling);
                } else {
                    chosen.remove(&i);
                }
            }
        }
        for (i, reason) in self.in_the_way(&stances, previous, chosen) {
            chosen.insert(i, Verdict { treatment: Treatment::Hidden, reason });
        }
        // A detail of a wall has no state of its own.
        let details: Vec<usize> =
            chosen.keys().copied().filter(|&i| self.masses.assembly.host(i) != i).collect();
        for d in details {
            let host = self.facade_of(d);
            if host == d
                || self.is_rail(d)
                || matches!(self.away(d), Some(w) if !whole.contains(&Unit::Wing(w)))
            {
                continue;
            }
            match chosen.get(&host).copied() {
                Some(verdict) if verdict.treatment == Treatment::Hidden => {
                    chosen.insert(d, verdict);
                }
                Some(_) => {}
                None => {
                    chosen.remove(&d);
                }
            }
        }
    }

    fn part(&self, i: usize) -> &PartId {
        &self.masses.assembly.parts()[i]
    }

    /// Wing of a building that the figure is not in.
    fn away(&self, i: usize) -> Option<usize> {
        let mass = self.mass(i);
        mass.wing.filter(|_| mass.building.is_some_and(|b| !self.storeys.contains_key(&b)))
    }

    /// Floors, flights and what edges them keep the state that the other rules give them.
    fn may_change(&self, i: usize) -> bool {
        let host = self.masses.assembly.host(i) == i;
        let floor = self.mass(i).surface.is_some() && self.mass(i).building.is_none();
        host && !floor && !self.is_flight(i) && self.mass(i).edges.is_empty()
    }

    fn unit(&self, i: usize, verdict: Verdict) -> Unit {
        let mass = self.mass(i);
        match (verdict.reason, mass.building) {
            (Reason::Overhead, Some(building)) => Unit::Above(building),
            (Reason::Overhead, None) => Unit::Roof(mass.owner),
            _ => self.away(i).map_or(Unit::Panel(mass.panel), Unit::Wing),
        }
    }

    /// Places that the answer has to be the same from. On a stair these are all those of the flight
    /// or of the landing in use, so that no wall changes with a step.
    fn stances(&self) -> Vec<Stance> {
        let feet = self.footing.position;
        let floor = self.map.surface(self.footing.surface).filter(|_| self.is_climbing());
        let mut places = vec![feet];
        if let Some(floor) = floor {
            let grid = floor.boundary.grid(TREADS).into_iter().map(|p| floor.at(p));
            let grid: Vec<Vec3> = grid.collect();
            if !grid.is_empty() {
                places = grid;
            }
        }
        let side = self.close.offset.xz().perp().normalize_or_zero() * SHOULDER;
        let stance = |(at, walls): (Vec3, bool)| {
            let across = [-1.0, -0.5, 0.0, 0.5, 1.0].map(|k| Vec3::new(side.x, 0.0, side.y) * k);
            let points = FIGURE.iter().flat_map(|y| across.map(|x| at + x + Vec3::Y * *y));
            let (eye, points) = (at + self.close.offset, points.collect::<Vec<_>>());
            let body = at + Vec3::Y * AIM_HEIGHT;
            let closest = body.lerp(eye, (-BACK).exp());
            let lens = [closest, eye].map(|eye| near_plane(body, eye));
            Stance { eye, sight: Sight::over(eye, points.iter().copied()), points, lens, walls }
        };
        // One post further along may cover the figure on a single step.
        let here = [(feet, false)].into_iter().filter(|_| self.is_climbing());
        places.into_iter().map(|at| (at, true)).chain(here).map(stance).collect()
    }

    /// Ground that has to stay in view, with its share of the whole. On a stair, the flight itself
    /// stands for it.
    fn ground(&self) -> Vec<(Vec3, f32)> {
        if self.is_climbing() {
            return Vec::new();
        }
        let feet = self.footing.position;
        let [place, around] = self.close.radii();
        let mut out = Vec::new();
        for patch in &self.focus.patches {
            let radius = if patch.claim == Claim::Place { place } else { around };
            let near = |s: &&Sample| {
                let away = s.at - feet;
                away.xz().length() <= radius && away.y.abs() < STATURE
            };
            let near: Vec<&Sample> = patch.samples.iter().filter(near).collect();
            let total: f32 = near.iter().map(|s| s.weight).sum();
            out.extend(near.iter().map(|s| (s.at, s.weight / total)));
        }
        out
    }

    /// Whether a mass that goes up to an elevation is in the way of a line that leaves a point.
    fn hides(
        &self,
        i: usize,
        [at, eye]: [Vec3; 2],
        margin: f32,
        top: impl Fn(Vec2) -> f32,
    ) -> bool {
        // What the figure leans on is behind it.
        let from = at + (eye - at).normalize_or_zero() * (AT_FOOT + 2.0 * margin);
        self.mass(i).solid.crossing(from, eye, margin).is_some_and(|ends| {
            ends.into_iter().any(|share| {
                let p = from.lerp(eye, share);
                p.y < top(p.xz()) + margin
            })
        })
    }

    /// Whether the camera would be inside a mass that goes up to an elevation.
    fn holds(&self, i: usize, stance: &Stance, margin: f32, top: impl Fn(Vec2) -> f32) -> bool {
        let [near, far] = stance.lens;
        let margin = ROOM + margin;
        self.mass(i).solid.meets_segment(near, far, margin)
            && near.y.min(far.y) < top(near.xz()).max(top(far.xz())) + margin
    }

    /// Whether something may be whole, given whether it already is.
    fn may_stand(
        &self,
        unit: Unit,
        members: &[usize],
        stances: &[Stance],
        ground: &[(Vec3, f32)],
        stood: bool,
    ) -> bool {
        let margin = CLEAR[usize::from(!stood)];
        let ceiling = |i: usize| match unit {
            Unit::Panel(_) => self.storey(i).map_or(f32::INFINITY, |s| s.ceiling + BEARING),
            _ => f32::INFINITY,
        };
        let hides_figure = |&i: &usize| {
            let far = |s: &&Stance| s.sight.misses(self.mass(i), ROOM + 2.0 * margin);
            stances.iter().filter(|s| s.walls && !far(s)).any(|s| {
                let mut lines = s.points.iter().map(|p| [*p, s.eye]);
                self.holds(i, s, margin, |_| ceiling(i))
                    || lines.any(|line| self.hides(i, line, margin, |_| ceiling(i)))
            })
        };
        if members.iter().any(hides_figure) {
            return false;
        }
        if matches!(unit, Unit::Panel(_)) && self.is_in_plan(members, stood) {
            return false;
        }
        let eye = self.footing.position + self.close.offset;
        let sight = Sight::over(eye, ground.iter().map(|g| g.0));
        let members: Vec<usize> =
            members.iter().copied().filter(|i| !sight.misses(self.mass(*i), 0.0)).collect();
        let lost = ground.iter().filter(|(at, _)| {
            members.iter().any(|&i| self.hides(i, [*at, eye], 0.0, |_| ceiling(i)))
        });
        lost.map(|(_, share)| share).sum::<f32>()
            <= self.close.spared() * GROUND[usize::from(!stood)]
    }

    /// Whether a wall is so near that the plan of the place still counts more than its height.
    fn is_in_plan(&self, members: &[usize], stood: bool) -> bool {
        let radius = self.close.plan() + if stood { 0.0 } else { AGAIN };
        let feet = self.footing.position.xz();
        let away = |i: &usize| {
            let Bounds { min, max } = self.mass(*i).bounds;
            feet.distance(feet.clamp(min.xz(), max.xz()))
        };
        self.close.share < 1.0 && members.iter().any(|i| away(i) < radius)
    }

    /// Walls that still hide the figure with what is left of them. They leave from one end to the
    /// other, and the foot of a building in front leaves with all that stands on it: a hole that
    /// follows the figure along a wall would say nothing about the place.
    fn in_the_way(
        &self,
        stances: &[Stance],
        previous: &Verdicts,
        chosen: &BTreeMap<usize, Verdict>,
    ) -> Vec<(usize, Reason)> {
        let reach = stances.iter().flat_map(|s| s.points.iter().copied().chain([s.eye]));
        let bounds = Bounds {
            min: reach.clone().fold(Vec3::MAX, Vec3::min),
            max: reach.fold(Vec3::MIN, Vec3::max),
        };
        let assembly = &self.masses.assembly;
        let seen = |i: usize| chosen.get(&i).is_none_or(|v| v.treatment != Treatment::Hidden);
        let mut units: BTreeMap<Unit, Vec<usize>> = BTreeMap::new();
        let near = self.masses.structure.solids().parts_near(&bounds, 0.0);
        for i in near.into_iter().filter_map(|id| assembly.index(id)).filter(|i| seen(*i)) {
            if let Some(unit) = self.leaves_with(i) {
                units.entry(unit).or_default().push(i);
            }
        }
        let known = !previous.is_empty() && !self.has_turned();
        let kept = |i: usize, p: Vec2| chosen.get(&i).map_or(f32::INFINITY, |v| self.kept(*v, p));
        units.retain(|_, members| {
            let gone = |i: &usize| {
                previous.get(self.part(*i)).is_some_and(|v| v.treatment == Treatment::Hidden)
            };
            let left = known && members.iter().any(gone);
            let margin = if left { CLEAR[1] } else { 0.0 };
            let ease = if left { STAY } else { 1.0 };
            let limits = [self.close.tolerated(), self.close.tolerated().max(SLIVER)];
            stances.iter().any(|stance| {
                let near = members.iter().copied();
                let near =
                    near.filter(|i| !stance.sight.misses(self.mass(*i), ROOM + 2.0 * margin));
                let (stout, thin): (Vec<usize>, Vec<usize>) = near.partition(|i| self.is_stout(*i));
                let within = |i: &usize| self.holds(*i, stance, margin, |p| kept(*i, p));
                if stout.iter().any(within) {
                    return true;
                }
                let mut hidden = [0; 2];
                for p in &stance.points {
                    let line = [*p, stance.eye];
                    let behind = |i: &usize| self.hides(*i, line, margin, |p| kept(*i, p));
                    let wall = stance.walls && stout.iter().any(behind);
                    hidden[0] += usize::from(wall);
                    hidden[1] += usize::from(wall || thin.iter().any(behind));
                }
                let share = |k: usize| hidden[k] as f32 / stance.points.len() as f32;
                let first = usize::from(!stance.walls);
                (first..2).any(|k| share(k) > limits[k] * ease)
            })
        });
        // The rest of the same walls, out of the way or not.
        let parts = 0..self.masses.masses.len();
        let leaving = parts.filter(|i| {
            let unit = self.leaves_with(*i).filter(|unit| units.contains_key(unit));
            unit.is_some_and(|unit| matches!(unit, Unit::Wing(_)) || self.is_here(*i)) && seen(*i)
        });
        let reason = |i: usize| chosen.get(&i).map_or(Reason::Foreground, |v| v.reason);
        leaving.map(|i| (i, reason(i))).collect()
    }

    /// What a part leaves with when it hides the figure. Floors, flights, railings and bridges never
    /// leave for that.
    fn leaves_with(&self, i: usize) -> Option<Unit> {
        let host = self.masses.assembly.host(i);
        let mass = self.mass(host);
        let stays = self.is_rail(i)
            || mass.surface.is_some()
            || matches!(mass.role, Role::Deck | Role::Foundation)
            || (mass.building.is_none() && matches!(mass.role, Role::Beam | Role::Bracket));
        (!stays).then(|| self.away(host).map_or(Unit::Panel(mass.panel), Unit::Wing))
    }

    /// Whether a part hides the figure from one side to the other wherever it stands.
    fn is_stout(&self, i: usize) -> bool {
        let mass = self.mass(i);
        matches!(mass.role, Role::Wall | Role::Volume | Role::Slab) || mass.girth > SLENDER
    }

    /// Whether a part starts below the ceiling of the storey in use. A post may link two storeys of
    /// one facade, and only this one is in the way.
    fn is_here(&self, i: usize) -> bool {
        let bounds = self.mass(i).bounds;
        self.storey(i).is_none_or(|storey| {
            bounds.min.y < storey.ceiling - BEARING && bounds.max.y > storey.floor + BEARING
        })
    }
}
