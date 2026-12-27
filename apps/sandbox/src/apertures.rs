//! Carries out what `sightlines` decides: keeps a table of places and of units that open for
//! them, shared with the shader, and moves every opening smoothly.
//!
//! An opening has the shape of a place. It grows from the floor up and closes the same way, so
//! nothing is ever half transparent. Nothing here decides what should open.

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::fmt::Write;
use std::time::Instant;

use bevy::math::Vec3Swizzles;
use bevy::prelude::*;
use strate_core::id::PartId;
use strate_core::prism::Prism;

use crate::LogicalWorld;
use crate::camera::{Framing, Lens, ViewMode};
use crate::dissolve::{self, Paint};
use crate::explorer::{Explorer, Intent, SPEED};
use crate::measure::Costs;
use crate::occlusion::OcclusionSettings;
use crate::places::{self, PLACES, Place, PlaceId, Reach};
use crate::projection::{Projection, Section};
use crate::region::{self, Ease, Region, Timing};
use crate::reveal::{self, RevealSettings, SLOTS, Slot};
use crate::schedule::Phase;
use crate::sightlines::{Decision, Lonely, Reason, Sightlines, Unit};
use crate::verdict::{Masses, VerdictSettings};

/// The camera or the figure moves this far before masses are judged again, in meters.
const STRIDE: f32 = 0.2;
/// Time that a mass stays open for a place still in reach once it hides nothing of it, in
/// seconds. Such an opening does not show. Behind a row of columns, or on the way around a
/// flight, the mass is back in front of the place before that.
const PATIENCE: f32 = 1.2;
/// Two openings closer than this look the same.
const SAME: f32 = 1e-3;

/// What a row stands for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Key {
    Unit(Unit),
    /// A part on its way from one unit to another. A floor that comes into use closes from
    /// where its building stood open, instead of jumping.
    Moving(PartId),
}

#[derive(Clone, Debug, Default)]
struct Row {
    slot: u16,
    opens: BTreeMap<PlaceId, Ease>,
}

impl Row {
    fn weight(&self, id: PlaceId) -> f32 {
        self.opens.get(&id).map_or(0.0, |ease| ease.weight())
    }

    fn looks_like(&self, other: &Self) -> bool {
        let mut ids = self.opens.keys().chain(other.opens.keys());
        ids.all(|id| (self.weight(*id) - other.weight(*id)).abs() < SAME)
    }
}

struct Shown {
    /// Row of the table of places.
    index: usize,
    place: Place,
    /// Still one of the places of this moment.
    current: bool,
}

/// What a row tells the shader: how far it opens for each place, and why.
pub struct Opened {
    pub slot: u16,
    pub weights: [u8; PLACES],
    pub reason: Option<Reason>,
}

#[derive(Resource, Default)]
pub struct Apertures {
    places: BTreeMap<PlaceId, Shown>,
    decision: Decision,
    rows: BTreeMap<Key, Row>,
    lonely: Lonely,
    free: Vec<u16>,
    /// Highest slot handed out so far.
    used: u16,
    judged_from: Option<(Vec3, Vec3)>,
    /// Every unit has a row, for the view that shows the reasons.
    explained: bool,
    /// Units left whole because the table was full.
    pub overflow: usize,
}

impl Apertures {
    pub fn decision(&self) -> &Decision {
        &self.decision
    }

    pub fn places(&self) -> impl Iterator<Item = &Place> + '_ {
        self.places.values().filter(|s| s.current).map(|s| &s.place)
    }

    /// Every volume in the table, with its row.
    pub fn prisms(&self) -> impl Iterator<Item = (usize, &Prism)> + '_ {
        self.places.values().map(|s| (s.index, &s.place.prism))
    }

    pub fn opened(&self) -> impl Iterator<Item = Opened> + '_ {
        self.rows.iter().map(|(key, row)| {
            let mut weights = [0; PLACES];
            for (id, ease) in &row.opens {
                if let Some(shown) = self.places.get(id) {
                    weights[shown.index] = (ease.weight() * 255.0).round() as u8;
                }
            }
            let unit = match key {
                Key::Unit(unit) => Some(unit),
                Key::Moving(part) => self.decision.homes.get(part),
            };
            let reason = unit.and_then(|u| self.decision.findings.get(u)).map(|f| f.reason);
            Opened { slot: row.slot, weights, reason }
        })
    }

    /// Volumes that the sections with this slot leave in sight, and how far each has grown.
    pub fn volumes(&self, slot: Slot) -> impl Iterator<Item = (&Prism, f32)> + '_ {
        let row = self.rows.values().find(move |row| slot.0 != 0 && row.slot == slot.0);
        let opens = row.into_iter().flat_map(|row| &row.opens);
        opens.filter_map(|(id, ease)| Some((&self.places.get(id)?.place.prism, ease.weight())))
    }

    /// Whether sections with this slot leave a point in sight.
    pub fn clears(&self, slot: Slot, point: Vec3) -> bool {
        self.volumes(slot).any(|(prism, weight)| weight > 0.95 && prism.contains(point))
    }

    /// One line for each mass that stands in the way: what it hides and what follows from it.
    pub fn explain(&self, world: &LogicalWorld) -> String {
        let world = &world.0;
        let place = |id: &PlaceId| match id {
            PlaceId::Body => "the figure".to_string(),
            PlaceId::Space(id) => world.spaces.get(*id).map_or("?".into(), |s| s.name.clone()),
            PlaceId::Floor(id) => world.map.surface(*id).map_or("?".into(), |s| s.name.clone()),
        };
        let mut out = String::from("unit,parts in the way,decision,hidden share of each place\n");
        for (unit, finding) in &self.decision.findings {
            let own = || self.decision.homes.iter().filter(|(_, u)| *u == unit);
            // Owners only exist as identities. The first part of one tells its name.
            let example = own().find_map(|(id, _)| world.structure.part(*id));
            let owner = example.map_or("?", |p| p.name.split('/').next().unwrap_or("?"));
            let name = match unit {
                Unit::Owner(_) => owner.to_string(),
                Unit::Post(_) => example.map_or("?".into(), |p| p.name.clone()),
                Unit::Floor(id) => place(&PlaceId::Floor(*id)),
                Unit::Back => "behind the figure".into(),
            };
            let hides = finding
                .hides
                .iter()
                .map(|(id, share)| format!("{} {:.0}%", place(id), share * 100.0));
            let hides = hides.collect::<Vec<_>>().join("; ");
            let _ = writeln!(out, "{name},{},{},{hides}", own().count(), finding.reason.describe());
        }
        out
    }

    fn row(&mut self, key: Key) -> Option<&mut Row> {
        if !self.rows.contains_key(&key) {
            let next = self.used + 1;
            let slot = self.free.pop().or_else(|| {
                (usize::from(next) < SLOTS).then(|| {
                    self.used = next;
                    next
                })
            })?;
            self.rows.insert(key, Row { slot, ..default() });
        }
        self.rows.get_mut(&key)
    }

    /// Takes over the places of this frame. A place that is no longer one keeps its last shape
    /// until nothing is open for it.
    fn follow(&mut self, places: Vec<Place>) {
        for shown in self.places.values_mut() {
            shown.current = false;
        }
        for place in places {
            if let Some(shown) = self.places.get_mut(&place.id) {
                (shown.place, shown.current) = (place, true);
                continue;
            }
            let taken: Vec<usize> = self.places.values().map(|s| s.index).collect();
            if let Some(index) = (0..PLACES).find(|i| !taken.contains(i)) {
                self.places.insert(place.id, Shown { index, place, current: true });
            }
        }
    }

    /// Adopts a decision. Returns the slot of every part that may stand in the way.
    fn adopt(&mut self, decision: Decision, cut: bool) -> Vec<(PartId, Slot)> {
        let previous = std::mem::replace(&mut self.decision, decision);
        self.overflow = 0;
        let wanted: Vec<(Unit, BTreeSet<PlaceId>)> =
            self.decision.findings.iter().map(|(unit, f)| (*unit, f.opens.clone())).collect();
        for (unit, places) in wanted {
            if places.is_empty() && !self.explained {
                continue;
            }
            match self.row(Key::Unit(unit)) {
                Some(row) => places.into_iter().for_each(|id| {
                    row.opens.entry(id).or_default();
                }),
                None => self.overflow += 1,
            }
        }
        let homes = std::mem::take(&mut self.decision.homes);
        let mut slots = Vec::with_capacity(homes.len());
        for (&part, &unit) in &homes {
            let moving = Key::Moving(part);
            let moved = previous.homes.get(&part).filter(|before| **before != unit && !cut);
            if let Some(before) = moved.filter(|_| !self.rows.contains_key(&moving)) {
                let from = self.rows.get(&Key::Unit(*before)).cloned().unwrap_or_default();
                let to = self.rows.get(&Key::Unit(unit)).cloned().unwrap_or_default();
                if !from.looks_like(&to)
                    && let Some(row) = self.row(moving)
                {
                    row.opens = from.opens;
                }
            }
            let row = self.rows.get(&moving).or_else(|| self.rows.get(&Key::Unit(unit)));
            slots.push((part, Slot(row.map_or(0, |row| row.slot))));
        }
        // What can no longer stand in the way needs no row.
        slots.extend(
            previous.homes.keys().filter(|p| !homes.contains_key(*p)).map(|p| (*p, Slot(0))),
        );
        self.decision.homes = homes;
        slots
    }

    /// Moves every opening. Returns the parts that have joined their unit, with its slot.
    fn advance(&mut self, timing: &Timing, seconds: f32, cut: bool) -> Vec<(PartId, Slot)> {
        let decision = &self.decision;
        let near: Vec<PlaceId> = self.places().map(|p| p.id).collect();
        for (key, row) in &mut self.rows {
            let unit = match key {
                Key::Unit(unit) => Some(unit),
                Key::Moving(part) => decision.homes.get(part),
            };
            let wanted = unit.and_then(|u| decision.findings.get(u)).map(|f| &f.opens);
            for id in wanted.into_iter().flatten() {
                row.opens.entry(*id).or_default();
            }
            row.opens.retain(|id, ease| {
                let on = wanted.is_some_and(|w| w.contains(id));
                if cut {
                    *ease = if on { Ease::OPEN } else { Ease::default() };
                } else {
                    let patience = if near.contains(id) { PATIENCE } else { 0.0 };
                    let timing = if unit == Some(&Unit::Back) {
                        // It comes to stand behind the figure and still hides something, so it
                        // shows that it is open. It is back before the next flight begins.
                        Timing { return_delay: 0.0, fade_in: timing.fade_out, ..*timing }
                    } else {
                        Timing { return_delay: timing.return_delay + patience, ..*timing }
                    };
                    ease.advance(on, &timing, seconds);
                }
                on || !ease.is_closed()
            });
        }
        let mut joined = Vec::new();
        for (key, row) in &self.rows {
            let Key::Moving(part) = key else { continue };
            let home = decision.homes.get(part).and_then(|u| self.rows.get(&Key::Unit(*u)));
            if home.map_or(row.opens.is_empty(), |home| row.looks_like(home)) {
                joined.push((*part, Slot(home.map_or(0, |home| home.slot))));
            }
        }
        for (part, _) in &joined {
            if let Some(row) = self.rows.remove(&Key::Moving(*part)) {
                self.free.push(row.slot);
            }
        }
        joined
    }

    /// Forgets rows and places that no longer open anything. Returns the slots given back.
    fn release(&mut self) -> HashSet<u16> {
        let findings = &self.decision.findings;
        let idle = |key: &Key, row: &Row| {
            let explained =
                matches!(key, Key::Unit(u) if self.explained && findings.contains_key(u));
            row.opens.is_empty() && !explained
        };
        let done: Vec<Key> =
            self.rows.iter().filter(|(key, row)| idle(key, row)).map(|(key, _)| *key).collect();
        let slots: HashSet<u16> =
            done.iter().filter_map(|key| self.rows.remove(key)).map(|row| row.slot).collect();
        self.free.extend(&slots);
        let rows = &self.rows;
        self.places.retain(|id, s| s.current || rows.values().any(|r| r.opens.contains_key(id)));
        slots
    }
}

pub fn plugin(app: &mut App) {
    app.init_resource::<Apertures>().add_systems(
        Update,
        (forget.before(reveal::update), update.after(reveal::update))
            .after(dissolve::change_view)
            .after(Phase::Camera)
            .after(Phase::Project)
            .after(region::update)
            .before(Phase::Occlude),
    );
}

/// Outlines the places with lines that ignore depth.
pub fn overlay_plugin(app: &mut App) {
    app.add_systems(Update, draw.after(update));
}

/// Leaves nothing behind for another technique, which then starts from whole masses.
fn forget(
    (mode, masking): (Res<ViewMode>, Res<OcclusionSettings>),
    mut apertures: ResMut<Apertures>,
    mut sections: Query<&mut Slot>,
) {
    let active = *mode == ViewMode::Player && masking.masking().opens_along_sight();
    if !active && apertures.judged_from.is_some() {
        *apertures = Apertures::default();
        for mut slot in &mut sections {
            slot.set_if_neq(Slot::default());
        }
    }
}

fn update(
    time: Res<Time>,
    world: Res<LogicalWorld>,
    (mode, masking, region): (Res<ViewMode>, Res<OcclusionSettings>, Res<Region>),
    (settings, rules, framing): (Res<RevealSettings>, Res<VerdictSettings>, Res<Framing>),
    paint: Res<Paint>,
    masses: Res<Masses>,
    projection: Res<Projection>,
    (explorer, intent): (Single<&Explorer>, Res<Intent>),
    camera: Single<&Transform, With<Camera3d>>,
    mut apertures: ResMut<Apertures>,
    mut costs: ResMut<Costs>,
    mut sections: Query<&mut Slot, With<Section>>,
) {
    if *mode != ViewMode::Player || !masking.masking().opens_along_sight() {
        return;
    }
    let start = Instant::now();
    let state = &mut *apertures;
    let cut = region.is_cut() || state.judged_from.is_none();
    if cut {
        // Nothing on screen to be consistent with.
        *state = Apertures::default();
        for mut slot in &mut sections {
            slot.set_if_neq(Slot::default());
        }
    }
    let mut assign = |slots: Vec<(PartId, Slot)>| {
        for (part, next) in slots {
            for &entity in projection.entities(part) {
                if let Ok(mut slot) = sections.get_mut(entity) {
                    slot.set_if_neq(next);
                }
            }
        }
    };
    let (eye, footing) = (camera.translation, explorer.footing);
    let feet = footing.position;
    let reach = Reach {
        walk: settings.walk,
        ground: settings.reach * framing.lens().distance / Lens::P1.distance,
        foot: rules.cut_height,
    };
    let known = |id| state.places.get(&id).is_some_and(|s| s.current);
    let mut places = places::around(&world.0.map, &world.0.spaces, footing, reach, known);
    // A wall or a column may stand closer to the body than the edge of its window.
    if let Some(body) = places.first_mut() {
        body.prism.face(eye, feet, places::GIRTH);
    }
    state.follow(places);
    let moved =
        state.judged_from.is_none_or(|(e, f)| e.distance(eye).max(f.distance(feet)) > STRIDE);
    let explained = matches!(*paint, Paint::Reasons | Paint::Masses);
    let changed = world.is_changed()
        || settings.is_changed()
        || rules.is_changed()
        || framing.is_changed()
        || explained != state.explained;
    if world.is_changed() {
        state.lonely = Lonely::default();
    }
    if moved || changed {
        (state.judged_from, state.explained) = (Some((eye, feet)), explained);
        let places: Vec<Place> = state.places().cloned().collect();
        let closing: Vec<&Place> =
            state.places.values().filter(|s| !s.current).map(|s| &s.place).collect();
        let lines = Sightlines {
            structure: &world.0.structure,
            masses: &masses,
            places: &places,
            eye,
            ahead: intent.velocity().extend(0.0).xzy()
                * (settings.timing.fade_out + STRIDE / SPEED),
            obstruction: rules.obstruction,
        };
        let decision = lines.decide(&closing, &state.decision, &mut state.lonely);
        assign(state.adopt(decision, cut));
    }
    assign(state.advance(&settings.timing, time.delta_secs(), cut));
    let released = state.release();
    if !released.is_empty() {
        for mut slot in &mut sections {
            if released.contains(&slot.0) {
                *slot = Slot::default();
            }
        }
    }
    costs.verdicts = start.elapsed();
}

fn draw(paint: Res<Paint>, apertures: Res<Apertures>, mut gizmos: Gizmos) {
    if *paint != Paint::Spaces {
        return;
    }
    for place in apertures.places() {
        let color = match place.id {
            PlaceId::Body => Color::srgb(1.0, 0.4, 0.1),
            PlaceId::Space(_) => Color::srgb(0.35, 0.8, 1.0),
            PlaceId::Floor(_) => Color::srgb(1.0, 0.8, 0.3),
        };
        let corners: Vec<Vec3> = place.prism.corners().collect();
        let count = corners.len() / 2;
        for i in 0..count {
            let next = (i + 1) % count;
            gizmos.line(corners[i], corners[next], color);
            gizmos.line(corners[i + count], corners[next + count], color);
            gizmos.line(corners[i], corners[i + count], color);
        }
        for sample in &place.samples {
            gizmos.cross(Isometry3d::from_translation(*sample), 0.12, color);
        }
    }
}
