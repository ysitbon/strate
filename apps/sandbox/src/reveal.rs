//! Carries out the verdicts: gives each mass that gives way a slot in a table shared with the
//! shader, and moves every slot smoothly toward what was decided.
//!
//! All sections of a mass, details included, read the same slot, so a building leaves and
//! returns as one. The state belongs to logical identities: rebuilding entities or cutting to
//! another place never leaves a stale section behind.

use std::collections::{BTreeMap, HashSet};
use std::time::Instant;

use bevy::math::Vec3Swizzles;
use bevy::prelude::*;
use strate_core::id::{PartId, SpaceId, SurfaceId};

use crate::LogicalWorld;
use crate::camera::ViewMode;
use crate::dissolve::Paint;
use crate::explorer::Explorer;
use crate::focus::{Focus, Reach, Site};
use crate::joints::UNDER_FLOOR;
use crate::measure::Costs;
use crate::occlusion::{Masking, OcclusionSettings};
use crate::projection::{Projection, Section};
use crate::region::{Ease, Region, Timing};
use crate::schedule::Phase;
use crate::verdict::{
    Masses, Reason, Scene, Treatment, Verdict, VerdictSettings, Verdicts, nearest_floor,
};

/// Rows of the table, shared with the shader. The first one means "whole".
pub const SLOTS: usize = 512;
/// The camera or the figure moves this far before masses are judged again, in meters.
const STRIDE: f32 = 0.2;

/// What a person can adjust while playing, besides the verdicts themselves.
#[derive(Resource, Clone, Copy, Debug, PartialEq)]
pub struct RevealSettings {
    /// Radius of the open ground that masses may not hide, in meters.
    pub reach: f32,
    /// Distance to a doorway at which the next room starts to show, in meters.
    pub approach: f32,
    pub timing: Timing,
}

impl Default for RevealSettings {
    fn default() -> Self {
        Self {
            reach: 8.0,
            approach: 3.5,
            timing: Timing { fade_out: 0.35, fade_in: 0.5, return_delay: 0.35 },
        }
    }
}

/// Row of the table that a section reads. Zero when nothing applies to it.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Slot(pub u16);

/// A mass, and the floor its cut follows. A long wall beside a stair uses several rows.
type Key = (PartId, Option<SurfaceId>);

#[derive(Clone, Copy, Debug, PartialEq)]
struct Row {
    slot: u16,
    verdict: Verdict,
    /// Still asked for by the last decision.
    wanted: bool,
    /// Progress toward leaving the view.
    hide: Ease,
    /// Progress of the cut from the top of the mass down to its plane.
    sink: Ease,
    /// Slope along X and Z, then elevation at the origin.
    plane: Vec3,
    /// Height of the mass above that plane.
    span: f32,
    /// Middle of the mass in plan.
    pivot: Vec2,
}

impl Row {
    /// The cut starts level at the top of the mass and only leans on its way down, so that a
    /// flat roof is never sliced askew.
    fn moving_plane(&self) -> Vec3 {
        let progress = self.sink.weight();
        let slope = self.plane.xy() * progress;
        let level = self.plane.xy().dot(self.pivot) + self.plane.z + self.span * (1.0 - progress);
        slope.extend(level - slope.dot(self.pivot))
    }
}

/// What a row tells the shader.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shown {
    pub slot: u16,
    pub reason: Reason,
    /// Share of the mass already gone, whatever the elevation.
    pub removal: f32,
    /// Nothing is drawn above this plane: slope along X and Z, then elevation at the origin.
    pub plane: Vec3,
}

#[derive(Resource, Default)]
pub struct Reveal {
    focus: Focus,
    verdicts: Verdicts,
    rows: BTreeMap<Key, Row>,
    free: Vec<u16>,
    judged_from: Option<(Vec3, Vec3)>,
    /// Masses left whole because the table was full.
    pub overflow: usize,
}

impl Reveal {
    pub fn focus(&self) -> &Focus {
        &self.focus
    }

    pub fn verdicts(&self) -> &Verdicts {
        &self.verdicts
    }

    /// Space under the feet, if any.
    pub fn occupied(&self) -> Option<SpaceId> {
        self.focus.patches.first().and_then(|p| p.space)
    }

    pub fn shown(&self) -> impl Iterator<Item = Shown> + '_ {
        self.rows.values().map(|row| Shown {
            slot: row.slot,
            reason: row.verdict.reason,
            removal: row.hide.weight(),
            plane: if row.sink.is_closed() { Vec3::Z * f32::MAX } else { row.moving_plane() },
        })
    }

    fn clear(&mut self) {
        *self = Self::default();
    }

    /// The row for a mass, created from the state of its other rows so that changing floors
    /// or treatments never starts a transition over.
    fn row(&mut self, key: Key, verdict: Verdict) -> Option<&mut Row> {
        if !self.rows.contains_key(&key) {
            let first = (key.0, None);
            let sibling = self.rows.range(first..).next().filter(|(k, _)| k.0 == key.0);
            let (hide, sink) = sibling.map(|(_, r)| (r.hide, r.sink)).unwrap_or_default();
            let next = self.rows.len() as u16 + 1;
            let slot = self.free.pop().or((usize::from(next) < SLOTS).then_some(next))?;
            let row = Row {
                slot,
                verdict,
                wanted: true,
                hide,
                sink,
                plane: Vec3::ZERO,
                span: 0.0,
                pivot: Vec2::ZERO,
            };
            self.rows.insert(key, row);
        }
        self.rows.get_mut(&key)
    }

    fn advance(&mut self, timing: &Timing, seconds: f32, cut: bool) {
        let settle = |ease: &mut Ease, on: bool| {
            if cut {
                *ease = if on { Ease::OPEN } else { Ease::default() };
            } else {
                ease.advance(on, timing, seconds);
            }
        };
        for row in self.rows.values_mut() {
            let hidden = row.verdict.treatment == Treatment::Hidden;
            settle(&mut row.hide, row.wanted && hidden);
            settle(&mut row.sink, row.wanted && !hidden);
        }
    }

    /// Forgets rows that no longer change anything. Tells whether there were any.
    fn release(&mut self) -> bool {
        let idle = |r: &Row| !r.wanted && r.hide.is_closed() && r.sink.is_closed();
        let done: Vec<Key> = self.rows.iter().filter(|(_, r)| idle(r)).map(|(k, _)| *k).collect();
        for key in &done {
            if let Some(row) = self.rows.remove(key) {
                self.free.push(row.slot);
            }
        }
        !done.is_empty()
    }
}

pub fn plugin(app: &mut App) {
    app.init_resource::<Reveal>()
        .init_resource::<RevealSettings>()
        .init_resource::<VerdictSettings>()
        .add_systems(
            Update,
            (index.run_if(resource_changed::<LogicalWorld>), update)
                .chain()
                .after(Phase::Camera)
                .after(Phase::Project)
                .before(Phase::Occlude),
        );
}

/// Outlines the spaces being shown with lines that ignore depth.
pub fn overlay_plugin(app: &mut App) {
    app.add_systems(Update, draw.after(update));
}

fn index(
    mut commands: Commands,
    world: Res<LogicalWorld>,
    masses: Option<Res<Masses>>,
    mut costs: ResMut<Costs>,
) {
    let start = Instant::now();
    let structure = &world.0.structure;
    if !masses.is_some_and(|m| m.describes(structure)) {
        commands.insert_resource(Masses::of(structure));
    }
    costs.index = start.elapsed();
}

fn update(
    time: Res<Time>,
    world: Res<LogicalWorld>,
    (mode, masking, region): (Res<ViewMode>, Res<OcclusionSettings>, Res<Region>),
    settings: Res<RevealSettings>,
    rules: Res<VerdictSettings>,
    masses: Res<Masses>,
    projection: Res<Projection>,
    explorer: Single<&Explorer>,
    camera: Single<&Transform, With<Camera3d>>,
    mut reveal: ResMut<Reveal>,
    mut costs: ResMut<Costs>,
    mut sections: Query<(&Section, &mut Slot)>,
) {
    let start = Instant::now();
    if *mode != ViewMode::Player || masking.masking() != Masking::Hybrid {
        if !reveal.rows.is_empty() || reveal.judged_from.is_some() {
            reveal.clear();
            for (_, mut slot) in &mut sections {
                slot.set_if_neq(Slot::default());
            }
        }
        return;
    }
    let cut = region.is_cut() || reveal.judged_from.is_none();
    let (eye, feet) = (camera.translation, explorer.footing.position);
    let moved =
        reveal.judged_from.is_none_or(|(e, f)| e.distance(eye).max(f.distance(feet)) > STRIDE);
    let changed = world.is_changed() || settings.is_changed() || rules.is_changed();
    if cut || moved || changed {
        reveal.judged_from = Some((eye, feet));
        let reach = Reach { ground: settings.reach, doorway: settings.approach };
        let (map, spaces, structure) = (&world.0.map, &world.0.spaces, &world.0.structure);
        if cut {
            // Nothing on screen to be consistent with.
            (reveal.focus, reveal.verdicts) = default();
        }
        let focus =
            Focus::around(Site { map, spaces, structure }, explorer.footing, reach, &reveal.focus);
        let scene =
            Scene { map, structure, spaces, masses: &masses, focus: &focus, eye, settings: *rules };
        let verdicts = scene.decide(&reveal.verdicts);
        (reveal.focus, reveal.verdicts) = (focus, verdicts);
        assign(&mut reveal, &world, &masses, &projection, *rules, &mut sections);
    }
    reveal.advance(&settings.timing, time.delta_secs(), cut);
    if reveal.release() {
        let used: HashSet<u16> = reveal.rows.values().map(|r| r.slot).collect();
        for (_, mut slot) in &mut sections {
            if slot.0 != 0 && !used.contains(&slot.0) {
                *slot = Slot::default();
            }
        }
    }
    costs.verdicts = start.elapsed();
}

/// Points the sections of every judged part to their rows. Details share the row of their mass
/// as long as they give way in the same manner.
fn assign(
    reveal: &mut Reveal,
    world: &LogicalWorld,
    masses: &Masses,
    projection: &Projection,
    rules: VerdictSettings,
    sections: &mut Query<(&Section, &mut Slot)>,
) {
    let map = &world.0.map;
    for row in reveal.rows.values_mut() {
        row.wanted = false;
    }
    let shown: Vec<SurfaceId> = reveal.focus.floors().collect();
    let verdicts = std::mem::take(&mut reveal.verdicts);
    reveal.overflow = 0;
    let assembly = &masses.assembly;
    for (&part, &verdict) in &verdicts {
        let host = assembly.index(part).map_or(part, |i| assembly.parts()[assembly.host(i)]);
        let alike = verdicts.get(&host).is_some_and(|v| v.treatment == verdict.treatment);
        let mass = if alike { host } else { part };
        let Some(solid) = world.0.structure.part(mass).map(|p| p.shape) else {
            continue;
        };
        let pivot = solid.center.xz();
        for &entity in projection.entities(part) {
            let Ok((section, mut slot)) = sections.get_mut(entity) else {
                continue;
            };
            let at = section.bounds.center.xz();
            let (floor, plane) = match verdict.treatment {
                Treatment::Hidden => (None, Vec3::ZERO),
                Treatment::CutAt(level) => (None, Vec3::Z * (level - UNDER_FLOOR)),
                Treatment::CutAlongFloors => {
                    let Some(floor) = nearest_floor(map, shown.iter().copied(), at) else {
                        continue;
                    };
                    let slope = floor.gradient();
                    let origin = floor.height_at(Vec2::ZERO) + rules.cut_height;
                    (Some(floor.id), slope.extend(origin))
                }
            };
            let Some(row) = reveal.row((mass, floor), verdict) else {
                reveal.overflow += 1;
                continue;
            };
            if !row.wanted {
                // First section of this pass.
                (row.wanted, row.verdict, row.span) = (true, verdict, 0.0);
            }
            if verdict.treatment != Treatment::Hidden {
                row.plane = plane;
                row.pivot = pivot;
                let top = section.bounds.bounds().max.y;
                row.span = row.span.max(top - plane.xy().dot(pivot) - plane.z);
            }
            slot.set_if_neq(Slot(row.slot));
        }
    }
    reveal.verdicts = verdicts;
}

fn draw(paint: Res<Paint>, world: Res<LogicalWorld>, reveal: Res<Reveal>, mut gizmos: Gizmos) {
    if *paint != Paint::Spaces {
        return;
    }
    let map = &world.0.map;
    for (i, patch) in reveal.focus().patches.iter().enumerate() {
        let strength = if i == 0 { 1.0 } else { 0.45 };
        let color = match patch.space {
            Some(_) => Color::srgba(0.35, 0.8, 1.0, strength),
            None => Color::srgba(1.0, 0.8, 0.3, strength),
        };
        for sample in &patch.samples {
            gizmos.cross(Isometry3d::from_translation(sample.at), 0.12 * sample.weight, color);
        }
        let Some(space) = patch.space.and_then(|id| world.0.spaces.get(id)) else {
            for floor in patch.floors.iter().filter_map(|id| map.surface(*id)) {
                for (a, b) in floor.boundary.edges() {
                    gizmos.line(floor.at(a), floor.at(b), color);
                }
            }
            continue;
        };
        let height = if space.height.is_finite() { space.height } else { 0.0 };
        let level = |p: Vec2| space.floor_at(map, p).map_or(0.0, |(_, y)| y);
        for (a, b) in space.outline.edges() {
            let [a, b] = [a, b].map(|p| Vec3::new(p.x, level(p), p.y));
            let up = Vec3::Y * height;
            gizmos.line(a, b, color);
            gizmos.line(a + up, b + up, color);
            gizmos.line(a, a + up, color);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HIDDEN: Verdict = Verdict { treatment: Treatment::Hidden, reason: Reason::Foreground };

    #[test]
    fn a_full_table_leaves_masses_whole_and_frees_rows_later() {
        let mut reveal = Reveal::default();
        let part = |i: usize| (PartId::from_name(&i.to_string()), None);
        for i in 1..SLOTS {
            assert!(reveal.row(part(i), HIDDEN).is_some());
        }
        assert!(reveal.row(part(SLOTS), HIDDEN).is_none());
        reveal.rows.get_mut(&part(7)).unwrap().wanted = false;
        assert!(reveal.release());
        assert!(reveal.row(part(SLOTS), HIDDEN).is_some());
        let mut slots: Vec<u16> = reveal.rows.values().map(|r| r.slot).collect();
        slots.sort_unstable();
        slots.dedup();
        assert_eq!(slots.len(), SLOTS - 1, "one row for each mass");
        assert_eq!((slots[0], slots[SLOTS - 2]), (1, SLOTS as u16 - 1));
    }

    #[test]
    fn a_cut_starts_level_and_ends_along_the_slope() {
        let cut = Verdict { treatment: Treatment::CutAlongFloors, reason: Reason::Boundary };
        let mut row = Row {
            slot: 1,
            verdict: cut,
            wanted: true,
            hide: Ease::default(),
            sink: Ease::default(),
            plane: Vec3::new(0.5, 0.0, 1.0),
            span: 4.0,
            pivot: Vec2::new(10.0, 3.0),
        };
        assert_eq!(row.moving_plane(), Vec3::new(0.0, 0.0, 10.0));
        row.sink = Ease::OPEN;
        assert!(row.moving_plane().distance(row.plane) < 1e-5);
    }

    #[test]
    fn a_mass_that_changes_floors_or_treatment_continues_its_transition() {
        let mut reveal = Reveal::default();
        let timing = RevealSettings::default().timing;
        let mass = PartId::from_name("wall");
        let cut = Verdict { treatment: Treatment::CutAlongFloors, reason: Reason::Boundary };
        let key = |floor: &str| (mass, Some(SurfaceId::from_name(floor)));
        reveal.row(key("hall"), cut).unwrap();
        reveal.advance(&timing, 0.2, false);
        let sink = reveal.rows[&key("hall")].sink;
        assert!(sink.weight() > 0.0 && sink.weight() < 1.0);
        assert_eq!(reveal.row(key("stairs"), cut).unwrap().sink, sink);
        assert_eq!(reveal.row((mass, None), HIDDEN).unwrap().sink, sink);
    }
}
