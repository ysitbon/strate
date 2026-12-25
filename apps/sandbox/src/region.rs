//! The part of space that has to stay readable: the body, the way ahead, and nearby choices.
//!
//! The region lives in world space, on ground the figure can reach. Its geometry follows the
//! walk; its openness changes over time, so a sudden change of route never pops.

use std::time::Instant;

use bevy::prelude::*;
use district_demo::BODY;
use strate_core::id::PortalId;

use crate::LogicalWorld;
use crate::explorer::{Explorer, Intent};
use crate::measure::Costs;
use crate::preview::{NODES, Path, Preview, look_ahead};
use crate::schedule::Phase;

/// Paths kept while they close, the current one included.
const TRAILS: usize = 3;
/// Thresholds shown at once.
const CHOICES: usize = 4;
/// Upper bound on the number of lobes.
#[cfg(test)]
const LOBES: usize = 1 + TRAILS * (NODES - 1) + CHOICES;
/// Two paths this far apart at the same walking distance are different routes.
const SAME_ROUTE: f32 = 1.2;
/// Time constant that absorbs small changes of the same route, in seconds.
const SETTLE: f32 = 0.08;
/// A longer move within one frame is a cut, not a walk.
const CUT: f32 = 2.0;
/// Share of the reach kept at rest.
const AT_REST: f32 = 0.4;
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
    /// Seconds for an opening to appear.
    pub fade_out: f32,
    /// Seconds for an opening to close.
    pub fade_in: f32,
    /// Seconds before an opening starts to close.
    pub return_delay: f32,
}

impl Default for RegionSettings {
    fn default() -> Self {
        Self { anticipation: 4.5, fade_out: 0.22, fade_in: 0.38, return_delay: 0.15 }
    }
}

/// A tapered capsule to keep in view.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lobe {
    /// Ends of the axis.
    pub ends: [Vec3; 2],
    /// Multiplies both radii at each end.
    pub scale: [f32; 2],
    /// Height of the axis above the ground it serves. What lies lower is never in the way.
    pub lift: [f32; 2],
    /// From 0, closed, to 1, fully open.
    pub weight: f32,
}

/// An openness that rises at once, waits, then falls.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Ease {
    value: f32,
    idle: f32,
}

impl Ease {
    fn advance(&mut self, wanted: bool, settings: &RegionSettings, seconds: f32) {
        if wanted {
            self.idle = 0.0;
            self.value = (self.value + seconds / settings.fade_out.max(1e-3)).min(1.0);
        } else {
            // Only the time past the delay closes the opening, whatever the frame rate.
            let before = self.idle;
            self.idle += seconds;
            let late = self.idle - before.max(settings.return_delay);
            self.value = (self.value - late.max(0.0) / settings.fade_in.max(1e-3)).max(0.0);
        }
    }

    fn weight(self) -> f32 {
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
}

impl Region {
    /// Updates the region from a fresh preview.
    pub fn follow(
        &mut self,
        feet: Vec3,
        preview: &Preview,
        moving: bool,
        settings: &RegionSettings,
        seconds: f32,
    ) {
        let cut = self.feet.is_none_or(|before| before.distance(feet) > CUT);
        let moved = self.feet.map_or(Vec3::ZERO, |before| feet - before);
        self.feet = Some(feet);
        if cut {
            // The camera cuts too. Nothing on screen to blend from.
            let open = Ease { value: 1.0, idle: 0.0 };
            self.trails = vec![Trail { path: preview.path, ease: open }];
            self.current = 0;
            self.choices =
                preview.thresholds.iter().take(CHOICES).map(|&(id, at)| (id, at, open)).collect();
            self.stretch.value = if moving { 1.0 } else { 0.0 };
            return;
        }
        self.stretch.advance(moving, settings, seconds * 0.5);
        self.follow_route(&preview.path, moved, settings, seconds);
        self.follow_choices(&preview.thresholds, settings, seconds);
    }

    fn follow_route(&mut self, path: &Path, moved: Vec3, settings: &RegionSettings, seconds: f32) {
        let apart = |trail: &Trail| {
            // Only the trail in use travels with the body. Abandoned ones stay in place.
            let pairs = trail.path.nodes.iter().zip(&path.nodes);
            pairs.map(|(a, b)| a.distance(*b)).fold(0.0, f32::max)
        };
        if let Some(trail) = self.trails.get_mut(self.current) {
            for node in &mut trail.path.nodes {
                *node += moved;
            }
        }
        let same = |i: &usize| self.trails.get(*i).is_some_and(|t| apart(t) < SAME_ROUTE);
        let matching = Some(self.current).filter(same).or_else(|| {
            let known = (0..self.trails.len()).filter(same);
            known.min_by(|a, b| apart(&self.trails[*a]).total_cmp(&apart(&self.trails[*b])))
        });
        self.current = matching.unwrap_or_else(|| {
            if let Some(trail) = self.trails.get_mut(self.current) {
                for node in &mut trail.path.nodes {
                    *node -= moved;
                }
            }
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
        let blend = 1.0 - (-seconds / SETTLE).exp();
        for (i, trail) in self.trails.iter_mut().enumerate() {
            trail.ease.advance(i == self.current, settings, seconds);
            if i == self.current {
                trail.path.spacing = path.spacing;
                for (node, target) in trail.path.nodes.iter_mut().zip(path.nodes) {
                    *node = node.lerp(target, blend);
                }
            }
        }
    }

    fn follow_choices(
        &mut self,
        thresholds: &[(PortalId, Vec3)],
        settings: &RegionSettings,
        seconds: f32,
    ) {
        let wanted = &thresholds[..thresholds.len().min(CHOICES)];
        for (id, _, ease) in &mut self.choices {
            ease.advance(wanted.iter().any(|(w, _)| w == id), settings, seconds);
        }
        self.choices.retain(|(_, _, ease)| ease.value > 0.0);
        for &(id, at) in wanted {
            if self.choices.len() < CHOICES && !self.choices.iter().any(|c| c.0 == id) {
                let mut ease = Ease::default();
                ease.advance(true, settings, seconds);
                self.choices.push((id, at, ease));
            }
        }
    }

    /// Everything to keep in view, the body first.
    pub fn lobes(&self) -> impl Iterator<Item = Lobe> + '_ {
        let body = self.feet.map(|feet| Lobe {
            ends: [feet + Vec3::Y * 0.2, feet + Vec3::Y * (BODY.height - 0.1)],
            scale: [1.0; 2],
            lift: [0.2, BODY.height - 0.1],
            weight: 1.0,
        });
        let stretch = AT_REST + (1.0 - AT_REST) * self.stretch.weight();
        let paths = self.trails.iter().filter(|t| t.ease.value > 0.0).flat_map(move |trail| {
            let used = stretch * (NODES - 1) as f32;
            (0..NODES - 1).filter_map(move |i| {
                let start = i as f32;
                let share = (used - start).min(1.0);
                let [a, b] = [trail.path.nodes[i], trail.path.nodes[i + 1]];
                let b = a.lerp(b, share.max(0.0));
                let size = |at: f32| 1.0 + (FAR_END - 1.0) * (at / used).min(1.0);
                (share > 0.0 && a.distance(b) > 1e-3).then(|| Lobe {
                    ends: [a + Vec3::Y * PATH_LIFT, b + Vec3::Y * PATH_LIFT],
                    scale: [size(start), size(start + share)],
                    lift: [PATH_LIFT; 2],
                    weight: trail.ease.weight(),
                })
            })
        });
        let choices = self.choices.iter().map(|(_, at, ease)| Lobe {
            ends: [*at + Vec3::Y * PATH_LIFT, *at + Vec3::Y * (PATH_LIFT + 0.01)],
            scale: [CHOICE; 2],
            lift: [PATH_LIFT; 2],
            weight: ease.weight(),
        });
        body.into_iter().chain(paths).chain(choices)
    }
}

/// Draws the region over the scene.
#[derive(Resource, Default)]
pub struct ShowRegion(pub bool);

pub fn plugin(app: &mut App) {
    app.init_resource::<Region>()
        .init_resource::<RegionSettings>()
        .init_resource::<ShowRegion>()
        .add_systems(Update, update.after(Phase::Move).before(Phase::Occlude));
}

/// Outlines the region with lines that ignore depth.
pub fn overlay_plugin(app: &mut App) {
    app.add_systems(Update, (toggle, draw).chain().after(update));
}

fn update(
    time: Res<Time>,
    world: Res<LogicalWorld>,
    intent: Res<Intent>,
    settings: Res<RegionSettings>,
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
    region.follow(footing.position, &ahead, moving, &settings, time.delta_secs());
    costs.preview = start.elapsed();
}

fn toggle(keys: Res<ButtonInput<KeyCode>>, mut show: ResMut<ShowRegion>) {
    if keys.just_pressed(KeyCode::KeyV) {
        show.0 = !show.0;
    }
}

fn draw(show: Res<ShowRegion>, region: Res<Region>, mut gizmos: Gizmos) {
    if !show.0 {
        return;
    }
    for lobe in region.lobes() {
        let color = Color::srgba(0.35, 0.8, 1.0, lobe.weight);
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
        Preview { path: Path { nodes, spacing: 1.0 }, thresholds: Vec::new() }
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
                region.follow(feet, &straight(feet, direction), true, &settings, 1.0 / rate);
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
            region.follow(Vec3::ZERO, &straight(Vec3::ZERO, direction), true, &settings, 0.016);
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
            region.follow(Vec3::ZERO, &ahead, true, &settings, 0.016);
        }
        let walking = furthest(&region);
        for _ in 0..120 {
            region.follow(Vec3::ZERO, &ahead, false, &settings, 0.016);
        }
        assert!((furthest(&region) - walking * AT_REST).abs() < 0.01);
        let rest: Vec<Lobe> = region.lobes().collect();
        for _ in 0..30 {
            region.follow(Vec3::ZERO, &ahead, false, &settings, 0.016);
        }
        assert_eq!(region.lobes().collect::<Vec<_>>(), rest, "nothing oscillates at rest");
    }

    #[test]
    fn a_cut_shows_the_new_place_at_once() {
        let settings = RegionSettings::default();
        let mut region = Region::default();
        region.follow(Vec3::ZERO, &straight(Vec3::ZERO, Vec3::X), true, &settings, 0.016);
        let far = Vec3::new(40.0, 6.0, 0.0);
        region.follow(far, &straight(far, Vec3::Z), true, &settings, 0.016);
        assert!(region.lobes().all(|l| l.weight == 1.0 && l.ends[0].distance(far) < 8.0));
    }
}
