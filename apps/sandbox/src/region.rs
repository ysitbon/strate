//! The part of space that has to stay readable: the body, the way ahead, and nearby choices.
//!
//! The region lives in world space, on ground the figure can reach. Its geometry is what the
//! preview predicts, untouched. Only its openness changes over time, so a sudden change of route
//! never pops and no target is ever pushed through a wall.

use std::time::Instant;

use bevy::prelude::*;
use district_demo::BODY;
use strate_core::geometry::OrientedBox;
use strate_core::id::{PortalId, SurfaceId};

use crate::LogicalWorld;
use crate::dissolve::Paint;
use crate::explorer::{Explorer, Intent};
use crate::measure::Costs;
use crate::occlusion::{Bulk, Masking, OcclusionSettings};
use crate::preview::{NODES, Path, Preview, look_ahead};
use crate::schedule::Phase;

/// Paths kept while they close, the current one included.
const TRAILS: usize = 3;
/// Thresholds shown at once.
const CHOICES: usize = 4;
/// Upper bound on the number of lobes, shared with the shader.
pub const LOBES: usize = 1 + TRAILS * (NODES - 1) + CHOICES;
/// Two paths this far apart at the same walking distance, beyond what the figure walked, are
/// different routes.
const SAME_ROUTE: f32 = 0.6;
/// A longer move within one frame is a cut, not a walk.
const CUT: f32 = 2.0;
/// Share of the reach kept at rest.
const AT_REST: f32 = 0.7;
/// Height above ground at which the way ahead is aimed.
const PATH_LIFT: f32 = 0.5;
/// Openings narrow to this share of their size at the far end of a path.
const FAR_END: f32 = 0.65;
const CHOICE: f32 = 0.5;

/// What a person can adjust while playing.
#[derive(Resource, Clone, Copy, Debug, PartialEq)]
pub struct RegionSettings {
    /// Extra reach along the way ahead, in meters.
    pub anticipation: f32,
    pub timing: Timing,
}

/// Pace of a transition, in seconds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Timing {
    /// Time to give way.
    pub fade_out: f32,
    /// Time to come back.
    pub fade_in: f32,
    /// Wait before coming back.
    pub return_delay: f32,
}

impl Default for RegionSettings {
    fn default() -> Self {
        Self {
            anticipation: 4.5,
            timing: Timing { fade_out: 0.22, fade_in: 0.38, return_delay: 0.15 },
        }
    }
}

/// What a lobe keeps in view. The shader paints an opening after the one that caused it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    Body,
    /// The way ahead.
    Path,
    /// A way ahead that was just given up and is closing.
    FormerPath,
    /// A threshold beside the way ahead.
    Choice,
}

impl Target {
    /// Hue in the diagnostic views, shared with the shader.
    fn color(self) -> Color {
        match self {
            Self::Body => Color::linear_rgb(1.0, 0.35, 0.05),
            Self::Path => Color::linear_rgb(0.1, 0.45, 1.0),
            Self::FormerPath => Color::linear_rgb(0.65, 0.25, 0.9),
            Self::Choice => Color::linear_rgb(0.15, 0.85, 0.35),
        }
    }
}

/// A solid that leaves a target this far on the near side cannot hide it, in meters. A body
/// against a wall is 0.35 m away from it.
pub const CLEAR: [f32; 2] = [0.05, 0.3];

/// A tapered capsule to keep in view.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lobe {
    pub target: Target,
    /// Ends of the axis.
    pub ends: [Vec3; 2],
    /// Multiplies both radii at each end.
    pub scale: [f32; 2],
    /// Height of the axis above the ground it serves. What lies lower is never in the way.
    pub lift: [f32; 2],
    /// From 0, closed, to 1, fully open.
    pub weight: f32,
    /// Still asked for. Otherwise it is closing, and may not open anything new.
    pub wanted: bool,
}

/// An openness that rises at once, waits, then falls.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Ease {
    value: f32,
    idle: f32,
}

impl Ease {
    pub const OPEN: Self = Self { value: 1.0, idle: 0.0 };

    pub fn advance(&mut self, wanted: bool, timing: &Timing, seconds: f32) {
        if wanted {
            self.idle = 0.0;
            self.value = (self.value + seconds / timing.fade_out.max(1e-3)).min(1.0);
        } else {
            // Only the time past the delay closes the opening, whatever the frame rate.
            let before = self.idle;
            self.idle += seconds;
            let late = self.idle - before.max(timing.return_delay);
            self.value = (self.value - late.max(0.0) / timing.fade_in.max(1e-3)).max(0.0);
        }
    }

    /// At rest somewhere between closed and open.
    pub fn at(value: f32) -> Self {
        Self { value, idle: 0.0 }
    }

    /// Moves to a value between closed and open, without any delay.
    pub fn approach(&mut self, goal: f32, timing: &Timing, seconds: f32) {
        let step = seconds / timing.fade_out.max(1e-3);
        self.value += (goal - self.value).clamp(-step, step);
    }

    /// Whether the last frame asked for it.
    pub fn is_wanted(self) -> bool {
        self.idle == 0.0
    }

    pub fn is_closed(self) -> bool {
        self.value <= 0.0
    }

    pub fn is_open(self) -> bool {
        self.value >= 1.0
    }

    pub fn weight(self) -> f32 {
        self.value * self.value * (3.0 - 2.0 * self.value)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Trail {
    path: Path,
    ease: Ease,
}

#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct Region {
    feet: Option<Vec3>,
    trails: Vec<Trail>,
    /// Index of the trail that follows the current route.
    current: usize,
    choices: Vec<(PortalId, Vec3, Ease)>,
    /// Share of the reach in use. It shrinks at rest.
    stretch: Ease,
    floors: Vec<SurfaceId>,
    cut: bool,
    /// Masses give way on their own, and only the body is left to look after.
    body_only: bool,
}

impl Region {
    /// Updates the region from a fresh preview. After a change of the world, `rebuilt`, former
    /// paths may lead through what now stands there, so they are dropped.
    pub fn follow(
        &mut self,
        feet: Vec3,
        preview: &Preview,
        moving: bool,
        rebuilt: bool,
        settings: &RegionSettings,
        seconds: f32,
    ) {
        let cut = self.feet.is_none_or(|before| before.distance(feet) > CUT);
        let moved = self.feet.map_or(0.0, |before| before.distance(feet));
        self.feet = Some(feet);
        self.cut = cut;
        self.floors.clone_from(&preview.floors);
        if cut {
            // The camera cuts too. Nothing on screen to blend from.
            let open = Ease::OPEN;
            self.trails = vec![Trail { path: preview.path, ease: open }];
            self.current = 0;
            self.choices =
                preview.thresholds.iter().take(CHOICES).map(|&(id, at)| (id, at, open)).collect();
            self.stretch.value = if moving { 1.0 } else { 0.0 };
            return;
        }
        if rebuilt {
            let ease = self.trails[self.current].ease;
            self.trails = vec![Trail { path: preview.path, ease }];
            self.current = 0;
        }
        self.stretch.advance(moving, &settings.timing, seconds * 0.5);
        self.follow_route(&preview.path, moved, settings, seconds);
        self.follow_choices(&preview.thresholds, settings, seconds);
    }

    /// Every path is shown exactly as it was predicted. Only its openness changes over time.
    ///
    /// A path that goes on follows the prediction. It moves with the walk and stops at the same
    /// wall. Any other one opens in its own place, while the path it replaces closes where it is.
    /// Shifting or blending points instead would push them through the walls that stop them.
    fn follow_route(&mut self, path: &Path, moved: f32, settings: &RegionSettings, seconds: f32) {
        let goes_on = |trail: &Trail| trail.path.apart(path) < moved + SAME_ROUTE;
        let known = |i: &usize| self.trails.get(*i).is_some_and(goes_on);
        let matching = Some(self.current).filter(known).or_else(|| {
            let apart = |i: &usize| self.trails[*i].path.apart(path);
            (0..self.trails.len()).filter(known).min_by(|a, b| apart(a).total_cmp(&apart(b)))
        });
        self.current = matching.unwrap_or_else(|| {
            let fresh = Trail { path: *path, ease: Ease::default() };
            if self.trails.len() < TRAILS {
                self.trails.push(fresh);
                return self.trails.len() - 1;
            }
            let weakest = (0..TRAILS)
                .min_by(|a, b| self.trails[*a].ease.value.total_cmp(&self.trails[*b].ease.value))
                .expect("there is at least one trail");
            self.trails[weakest] = fresh;
            weakest
        });
        self.trails[self.current].path = *path;
        for (i, trail) in self.trails.iter_mut().enumerate() {
            trail.ease.advance(i == self.current, &settings.timing, seconds);
        }
    }

    fn follow_choices(
        &mut self,
        thresholds: &[(PortalId, Vec3)],
        settings: &RegionSettings,
        seconds: f32,
    ) {
        let wanted = &thresholds[..thresholds.len().min(CHOICES)];
        // A threshold just crossed is seen from its other side, which is another target.
        let same = |a: (PortalId, Vec3), b: (PortalId, Vec3)| a.0 == b.0 && a.1.distance(b.1) < 0.1;
        for (id, at, ease) in &mut self.choices {
            let wanted = wanted.iter().any(|w| same(*w, (*id, *at)));
            ease.advance(wanted, &settings.timing, seconds);
        }
        self.choices.retain(|(_, _, ease)| ease.value > 0.0);
        for &(id, at) in wanted {
            let known = self.choices.iter().any(|c| same((c.0, c.1), (id, at)));
            if self.choices.len() < CHOICES && !known {
                let mut ease = Ease::default();
                ease.advance(true, &settings.timing, seconds);
                self.choices.push((id, at, ease));
            }
        }
    }

    /// Forgets the route, so that the next update settles at once as after a jump.
    pub fn forget(&mut self) {
        self.feet = None;
    }

    /// Whether the figure was moved elsewhere this frame, camera included.
    pub fn is_cut(&self) -> bool {
        self.cut
    }

    /// Where the way ahead ends, on the ground.
    pub fn destination(&self) -> Option<Vec3> {
        self.trails.get(self.current).map(|t| t.path.nodes[NODES - 1])
    }

    /// Where the feet are about to be: each point of the way ahead, then the one at exactly this
    /// distance.
    pub fn steps(&self, within: f32) -> impl Iterator<Item = Vec3> + '_ {
        let nodes = self.trails.get(self.current).map_or(&[][..], |t| &t.path.nodes);
        let mut left = within;
        nodes.windows(2).map_while(move |pair| {
            let length = pair[0].distance(pair[1]);
            let share = left / length.max(1e-3);
            left -= length;
            (share > 0.0).then(|| pair[0].lerp(pair[1], share.min(1.0)))
        })
    }

    /// Whether a floor is one the figure is about to walk, rather than a roof over it.
    pub fn connects(&self, floor: SurfaceId) -> bool {
        self.floors.binary_search(&floor).is_ok()
    }

    /// Prepares the search for geometry between the eye and the region, at its full reach.
    pub fn scope(&self, eye: Vec3, radius: f32) -> Scope {
        let count = if self.body_only { 1 } else { LOBES };
        let lobes: Vec<Lobe> = self.lobes_within(1.0).take(count).collect();
        let points = || lobes.iter().flat_map(|l| l.ends);
        let center = points().sum::<Vec3>() / (2 * lobes.len()).max(1) as f32;
        let spread = points().map(|p| p.distance(center)).fold(0.0, f32::max) + radius;
        let away = center - eye;
        Scope { axis: away.normalize_or_zero(), range: away.length(), eye, radius, spread, lobes }
    }

    /// Everything to keep in view, the body first.
    pub fn lobes(&self) -> impl Iterator<Item = Lobe> + '_ {
        let count = if self.body_only { 1 } else { LOBES };
        self.lobes_within(AT_REST + (1.0 - AT_REST) * self.stretch.weight()).take(count)
    }

    /// The same, for a given share of the way ahead.
    fn lobes_within(&self, stretch: f32) -> impl Iterator<Item = Lobe> + '_ {
        let body = self.feet.map(|feet| Lobe {
            target: Target::Body,
            ends: [feet + Vec3::Y * 0.2, feet + Vec3::Y * (BODY.height - 0.1)],
            scale: [1.0; 2],
            lift: [0.2, BODY.height - 0.1],
            weight: 1.0,
            wanted: true,
        });
        let open = self.trails.iter().enumerate().filter(|(_, t)| t.ease.value > 0.0);
        let paths = open.flat_map(move |(i, trail)| {
            let target = if i == self.current { Target::Path } else { Target::FormerPath };
            let used = stretch * (NODES - 1) as f32;
            (0..NODES - 1).filter_map(move |i| {
                let start = i as f32;
                let share = (used - start).min(1.0);
                let [a, b] = [trail.path.nodes[i], trail.path.nodes[i + 1]];
                let b = a.lerp(b, share.max(0.0));
                let size = |at: f32| 1.0 + (FAR_END - 1.0) * (at / used).min(1.0);
                (share > 0.0 && a.distance(b) > 1e-3).then(|| Lobe {
                    target,
                    ends: [a + Vec3::Y * PATH_LIFT, b + Vec3::Y * PATH_LIFT],
                    scale: [size(start), size(start + share)],
                    lift: [PATH_LIFT; 2],
                    weight: trail.ease.weight(),
                    wanted: target == Target::Path,
                })
            })
        });
        let choices = self.choices.iter().map(|(_, at, ease)| Lobe {
            target: Target::Choice,
            ends: [*at + Vec3::Y * PATH_LIFT, *at + Vec3::Y * (PATH_LIFT + 0.01)],
            scale: [CHOICE; 2],
            lift: [PATH_LIFT; 2],
            weight: ease.weight(),
            wanted: ease.is_wanted(),
        });
        body.into_iter().chain(paths).chain(choices)
    }
}

/// The part of the region that a section gives way to.
///
/// A slender part never hides a route, only a piece of the body.
pub fn served(lobes: &[Lobe], bulk: Bulk) -> &[Lobe] {
    let count = if bulk == Bulk::Slender { lobes.len().min(1) } else { lobes.len() };
    &lobes[..count]
}

/// Everything between the eye and the region, widened by a radius in meters at its depth.
pub struct Scope {
    eye: Vec3,
    axis: Vec3,
    range: f32,
    radius: f32,
    spread: f32,
    lobes: Vec<Lobe>,
}

impl Scope {
    /// Fast rejection of a sphere far from the line of sight.
    pub fn may_meet(&self, center: Vec3, radius: f32) -> bool {
        let offset = center - self.eye;
        let along = offset.dot(self.axis).clamp(0.0, self.range);
        let limit = radius + self.spread;
        offset.distance_squared(self.axis * along) < limit * limit
    }

    /// Whether any point of a box could be opened. It may say yes for nothing, never no.
    pub fn reaches(&self, shape: &OrientedBox, bulk: Bulk) -> bool {
        let extent = shape.half.length();
        let away = shape.center - self.eye;
        let distance = away.length();
        let ray = away / distance.max(1e-3);
        let plan = Vec3::new(ray.x, 0.0, ray.z).normalize_or_zero();
        served(&self.lobes, bulk).iter().any(|lobe| {
            let (target, along, miss, _) = lobe.approach(self.eye, ray);
            // The box covers more of the target the closer it stands to the eye.
            let shadow = extent * (along / (distance - extent).max(0.5)).max(1.0);
            let widest = lobe.scale[0].max(lobe.scale[1]);
            let slack = extent + lobe.ends[0].distance(lobe.ends[1]);
            miss <= self.radius * widest + shadow
                && (target - shape.center).dot(plan) > -slack
                && shape.center.y + extent > lobe.ground()
        })
    }
}

impl Lobe {
    /// Closest approach of a view ray: the point on the axis, the distance along the ray, the
    /// gap between them, and the position on the axis from 0 to 1.
    fn approach(&self, eye: Vec3, ray: Vec3) -> (Vec3, f32, f32, f32) {
        let axis = self.ends[1] - self.ends[0];
        let offset = eye - self.ends[0];
        let slope = ray.dot(axis);
        let spread = (axis.length_squared() - slope * slope).max(1e-5);
        let s = ((axis.dot(offset) - slope * ray.dot(offset)) / spread).clamp(0.0, 1.0);
        let target = self.ends[0] + axis * s;
        let along = ray.dot(target - eye);
        (target, along, (eye + ray * along).distance(target), s)
    }

    /// Lowest ground this lobe serves.
    fn ground(&self) -> f32 {
        (self.ends[0].y - self.lift[0]).min(self.ends[1].y - self.lift[1])
    }

    /// How much of the geometry at `point` gives way, from 0 to 1. The shader evaluates the
    /// same expression for each pixel. `solid` is the part it belongs to, unless it is a floor.
    pub fn opening(
        &self,
        eye: Vec3,
        point: Vec3,
        solid: Option<&OrientedBox>,
        [inner, outer]: [f32; 2],
    ) -> f32 {
        let ray = (point - eye).normalize();
        let (target, along, miss, s) = self.approach(eye, ray);
        if along <= 0.0 {
            return 0.0;
        }
        let smooth = |low: f32, high: f32, x: f32| {
            let t = ((x - low) / (high - low)).clamp(0.0, 1.0);
            t * t * (3.0 - 2.0 * t)
        };
        let mix = |[a, b]: [f32; 2]| a + (b - a) * s;
        let scale = mix(self.scale);
        let cover = 1.0 - smooth(inner * scale, outer * scale, miss);
        let nearer = (target - point).dot(Vec3::new(ray.x, 0.0, ray.z).normalize());
        let rise = point.y - (target.y - mix(self.lift));
        let clear = solid.map_or(0.0, |s| smooth(CLEAR[0], CLEAR[1], clearance(s, eye, target)));
        self.weight * cover * smooth(0.15, 0.45, nearer) * smooth(0.5, 0.9, rise) * (1.0 - clear)
    }
}

/// How far a target stands on the same side of a box as the eye. When it is positive, no line
/// of sight to the target crosses the box, whatever the direction the figure faces.
pub fn clearance(solid: &OrientedBox, eye: Vec3, target: Vec3) -> f32 {
    let axes = solid.axes().into_iter().zip(solid.half.to_array());
    let beyond = axes.filter_map(|(axis, half)| {
        let toward = (eye - solid.center).dot(axis);
        let side = axis * toward.signum();
        (toward.abs() > half).then(|| (target - solid.center).dot(side) - half)
    });
    beyond.fold(f32::MIN, f32::max)
}

/// How many sections of a part stand between each face of this one that looks at the eye and
/// the outside. From two on, the outside is further than any opening reaches.
pub fn depth_inside(whole: &OrientedBox, piece: &OrientedBox, eye: Vec3) -> [u32; 3] {
    let axes = piece.axes();
    std::array::from_fn(|i| {
        let side = axes[i] * (eye - piece.center).dot(axes[i]).signum();
        let left = whole.half[i] - (piece.center - whole.center).dot(side) - piece.half[i];
        (left / (2.0 * piece.half[i])).round().clamp(0.0, 2.0) as u32
    })
}

pub fn plugin(app: &mut App) {
    app.init_resource::<Region>()
        .init_resource::<RegionSettings>()
        .add_systems(Update, update.after(Phase::Move).before(Phase::Occlude));
}

/// Outlines the region with lines that ignore depth.
pub fn overlay_plugin(app: &mut App) {
    app.add_systems(Update, draw.after(update));
}

pub fn update(
    time: Res<Time>,
    world: Res<LogicalWorld>,
    intent: Res<Intent>,
    settings: Res<RegionSettings>,
    masking: Res<OcclusionSettings>,
    explorer: Single<&Explorer>,
    mut region: ResMut<Region>,
    mut costs: ResMut<Costs>,
) {
    let start = Instant::now();
    let solids = world.0.structure.solids();
    let (footing, heading) = (explorer.footing, explorer.heading);
    let ahead =
        look_ahead(&world.0.map, solids, &BODY, footing, heading, settings.anticipation.max(0.1));
    let moving = intent.direction != Vec2::ZERO;
    region.body_only = masking.masking() == Masking::Hybrid;
    region.follow(
        footing.position,
        &ahead,
        moving,
        world.is_changed(),
        &settings,
        time.delta_secs(),
    );
    costs.preview = start.elapsed();
}

fn draw(paint: Res<Paint>, region: Res<Region>, mut gizmos: Gizmos) {
    if *paint != Paint::Region {
        return;
    }
    for lobe in region.lobes() {
        let color = lobe.target.color().with_alpha(lobe.weight);
        gizmos.line(lobe.ends[0], lobe.ends[1], color);
        let ground = lobe.ends[1] - Vec3::Y * lobe.lift[1];
        let flat = Quat::from_rotation_x(std::f32::consts::FRAC_PI_2);
        gizmos.circle(Isometry3d::new(ground, flat), 0.4 * lobe.scale[1], color);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn straight(feet: Vec3, direction: Vec3) -> Preview {
        let nodes = std::array::from_fn(|i| feet + direction * i as f32);
        Preview { path: Path { nodes }, thresholds: Vec::new(), floors: Vec::new() }
    }

    /// Walks one second along +X, turns back for `after` seconds, then reports the openness
    /// toward +X and toward -X.
    fn reversal(rate: f32, after: f32) -> (f32, f32) {
        let settings = RegionSettings::default();
        let mut region = Region::default();
        let mut feet = Vec3::ZERO;
        let mut walk = |direction: Vec3, seconds: f32| {
            for _ in 0..(seconds * rate).round() as u32 {
                feet += direction * 4.3 / rate;
                region.follow(feet, &straight(feet, direction), true, false, &settings, 1.0 / rate);
            }
        };
        walk(Vec3::X, 1.0);
        walk(Vec3::NEG_X, after);
        let toward = |sign: f32| {
            let paths = region
                .trails
                .iter()
                .filter(|t| (t.path.nodes[NODES - 1].x - t.path.nodes[0].x) * sign > 0.0);
            paths.map(|t| t.ease.value).fold(0.0, f32::max)
        };
        (toward(1.0), toward(-1.0))
    }

    #[test]
    fn a_reversal_opens_one_side_while_the_other_waits_then_closes() {
        let (old, new) = reversal(60.0, 0.1);
        assert!(old == 1.0 && (0.3..0.7).contains(&new), "{old} {new}");
        let (old, new) = reversal(60.0, 0.35);
        assert!((0.2..0.8).contains(&old) && new == 1.0, "{old} {new}");
        assert_eq!(reversal(60.0, 1.0), (0.0, 1.0));
    }

    #[test]
    fn transitions_last_as_long_at_any_frame_rate() {
        for after in [0.1, 0.3, 0.4] {
            let reference = reversal(120.0, after);
            for rate in [30.0, 60.0] {
                let (old, new) = reversal(rate, after);
                assert!((old - reference.0).abs() < 0.06, "{rate} Hz, {after} s: {old}");
                assert!((new - reference.1).abs() < 0.06, "{rate} Hz, {after} s: {new}");
            }
        }
    }

    #[test]
    fn hesitating_between_two_routes_reopens_them_instead_of_adding_more() {
        let settings = RegionSettings::default();
        let mut region = Region::default();
        for i in 0..40 {
            let direction = if i / 4 % 2 == 0 { Vec3::X } else { Vec3::Z };
            region.follow(
                Vec3::ZERO,
                &straight(Vec3::ZERO, direction),
                true,
                false,
                &settings,
                0.016,
            );
        }
        assert_eq!(region.trails.len(), 2);
        assert!(region.lobes().count() <= LOBES);
    }

    #[test]
    fn the_reach_shrinks_at_rest_and_then_holds_still() {
        let settings = RegionSettings::default();
        let mut region = Region::default();
        let furthest = |region: &Region| region.lobes().map(|l| l.ends[1].x).fold(0.0, f32::max);
        let ahead = straight(Vec3::ZERO, Vec3::X);
        for _ in 0..60 {
            region.follow(Vec3::ZERO, &ahead, true, false, &settings, 0.016);
        }
        let walking = furthest(&region);
        for _ in 0..120 {
            region.follow(Vec3::ZERO, &ahead, false, false, &settings, 0.016);
        }
        assert!((furthest(&region) - walking * AT_REST).abs() < 0.01);
        let rest: Vec<Lobe> = region.lobes().collect();
        for _ in 0..30 {
            region.follow(Vec3::ZERO, &ahead, false, false, &settings, 0.016);
        }
        assert_eq!(region.lobes().collect::<Vec<_>>(), rest, "nothing oscillates at rest");
    }

    #[test]
    fn a_cut_shows_the_new_place_at_once() {
        let settings = RegionSettings::default();
        let mut region = Region::default();
        region.follow(Vec3::ZERO, &straight(Vec3::ZERO, Vec3::X), true, false, &settings, 0.016);
        let far = Vec3::new(40.0, 6.0, 0.0);
        region.follow(far, &straight(far, Vec3::Z), true, false, &settings, 0.016);
        assert!(region.lobes().all(|l| l.weight == 1.0 && l.ends[0].distance(far) < 8.0));
    }

    #[test]
    fn a_section_reads_the_outside_of_its_part() {
        let whole = OrientedBox::upright(Vec2::ZERO, Vec2::new(23.0, 9.0), 0.0, 12.0, 0.4);
        let eye = Vec3::new(30.0, 25.0, 22.0);
        for piece in crate::meshes::solid_sections(&whole, 5.0, -4.0) {
            let mut outside = piece;
            for (i, inside) in depth_inside(&whole, &piece, eye).into_iter().enumerate() {
                let axis = piece.axes()[i];
                let side = axis * (eye - piece.center).dot(axis).signum();
                let shift = side * piece.half[i] * 2.0 * inside as f32;
                outside.center += shift * 0.5;
                outside.half[i] += shift.length() * 0.5;
            }
            // No opening reaches further than this from the section.
            for at in piece.corners().map(|c| c + Vec3::new(1.5, 0.5, -1.5)) {
                let exact = clearance(&whole, eye, at);
                let read = clearance(&outside, eye, at);
                assert!((exact - read).abs() < 1e-3 || exact.max(read) < 0.0, "{exact} {read}");
            }
        }
    }

    fn way(ends: [Vec3; 2]) -> Lobe {
        let lift = [PATH_LIFT; 2];
        Lobe { target: Target::Path, ends, scale: [1.0; 2], lift, weight: 1.0, wanted: true }
    }

    /// Largest opening over the faces of a wall seen from the player camera.
    fn widest(wall: &OrientedBox, eye: Vec3, lobe: &Lobe) -> f32 {
        let step = |i: usize| i as f32 / 10.0 - 1.0;
        let cube = (0..21usize.pow(3)).map(|i| [i % 21, i / 21 % 21, i / 441].map(step));
        cube.map(Vec3::from)
            .filter(|p| p.abs().max_element() == 1.0)
            .map(|p| wall.center + wall.rotation * (p * wall.half))
            .map(|p| lobe.opening(eye, p, Some(wall), [1.5, 3.5]))
            .fold(0.0, f32::max)
    }

    #[test]
    fn a_wall_only_opens_for_a_route_that_goes_behind_it() {
        let wall = OrientedBox::upright(Vec2::new(0.0, 0.0), Vec2::new(0.4, 12.0), 0.0, 4.0, 0.0);
        let eye = Vec3::new(16.0, 20.0, 16.0);
        let route = |x: f32| way([Vec3::new(x, 0.5, 2.0), Vec3::new(x, 0.5, -3.0)]);
        // The body slides along the wall, a radius away from its face.
        let along = 0.2 + BODY.radius;
        assert_eq!(widest(&wall, eye, &route(along)), 0.0);
        assert_eq!(
            widest(&wall, eye, &way([Vec3::new(4.0, 0.5, 0.0), Vec3::new(along, 0.5, 0.0)])),
            0.0
        );
        assert_eq!(widest(&wall, eye, &route(-along)), 1.0, "the same route on the far side");
        let around = way([Vec3::new(along, 0.5, -6.5), Vec3::new(-2.0, 0.5, -6.0)]);
        assert!(widest(&wall, eye, &around) > 0.9, "a route that turns the corner");
    }

    #[test]
    fn the_wall_around_a_doorway_opens_only_from_behind() {
        let lintel = OrientedBox::upright(Vec2::ZERO, Vec2::new(0.4, 2.0), 2.4, 4.0, 0.0);
        let eye = Vec3::new(16.0, 20.0, 16.0);
        let choice = |x: f32| way([Vec3::new(x, 0.5, 0.0), Vec3::new(x, 0.51, 0.0)]);
        let step = crate::preview::NEAR_SIDE;
        assert_eq!(widest(&lintel, eye, &choice(step)), 0.0, "seen from the front");
        assert!(widest(&lintel, eye, &choice(0.0)) > 0.9, "why the threshold itself is no target");
        assert!(widest(&lintel, eye, &choice(-step)) > 0.9, "seen from behind");
    }

    #[test]
    fn a_wall_opens_gradually_as_a_target_passes_behind_it() {
        let wall = OrientedBox::upright(Vec2::new(0.0, 0.0), Vec2::new(0.4, 12.0), 0.0, 4.0, 0.0);
        let eye = Vec3::new(16.0, 20.0, 16.0);
        let mut before = 0.0;
        for i in 0..=40 {
            let x = 0.6 - i as f32 * 0.02;
            let at = Vec3::new(x, 0.5, 0.0);
            let open = widest(&wall, eye, &way([at, at + Vec3::Y * 0.01]));
            assert!((-1e-3..0.2).contains(&(open - before)), "{x}: from {before} to {open}");
            before = open;
        }
        assert_eq!(before, 1.0);
    }

    #[test]
    fn only_what_stands_in_front_and_above_the_ground_opens() {
        let body = Lobe {
            target: Target::Body,
            ends: [Vec3::Y * 0.2, Vec3::Y * 1.7],
            scale: [1.0; 2],
            lift: [0.2, 1.7],
            weight: 1.0,
            wanted: true,
        };
        let eye = Vec3::new(0.0, 20.0, 20.0);
        let open = |point: Vec3| body.opening(eye, point, None, [1.5, 3.5]);
        assert_eq!(open(Vec3::new(0.0, 6.0, 5.0)), 1.0, "a roof on the sight line");
        assert_eq!(open(Vec3::new(0.0, 0.0, 1.0)), 0.0, "the floor in front of the feet");
        assert_eq!(open(Vec3::new(0.0, 2.0, -1.0)), 0.0, "the wall behind the head");
        assert_eq!(open(Vec3::new(9.0, 6.0, 5.0)), 0.0, "a roof to the side");
        let edge = open(Vec3::new(1.8, 6.0, 5.0));
        assert!((0.2..0.8).contains(&edge), "a gradual rim: {edge}");
    }
}
