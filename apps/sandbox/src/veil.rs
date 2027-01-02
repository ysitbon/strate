//! Chooses the sections that the shader may open, and how firmly.
//!
//! Two questions come first. Can the opening reach the section? The answer is conservative, so
//! that a section has finished easing in by the time anything shows. Is its part in the way? See
//! `evidence`. Only then does the shader decide which pixels disappear.

use std::time::Instant;

use bevy::mesh::MeshTag;
use bevy::prelude::*;

use crate::LogicalWorld;
use crate::camera::ViewMode;
use crate::dissolve::DissolveSettings;
use crate::evidence::{Evidence, Targets, View};
use crate::explorer::{Explorer, SPEED};
use crate::ground::Ground;
use crate::measure::Costs;
use crate::occlusion::{Bulk, Masking, OcclusionSettings, Sight, bulk, sight_targets};
use crate::projection::Section;
use crate::region::{Ease, Region, RegionSettings, depth_inside};
use crate::reveal::Slot;
use crate::schedule::Phase;
use crate::study::{Study, StudySettings, Width};
use crate::verdict::Masses;
use crate::zoom::Zoom;

/// Room to spare beyond the distance walked while a section eases in, in meters.
const EARLY: f32 = 0.25;
// Flags of the tag, shared with the shader.
pub const PROTECTED: u32 = 1 << 15;
pub const BODY_ONLY: u32 = 1 << 16;
/// Two bits for each axis: how deep the section lies inside its part, or `NOT_A_BOX`.
pub const DEPTH_SHIFT: u32 = 17;
pub const NOT_A_BOX: u32 = 3;
pub const SLOT_SHIFT: u32 = 23;

/// How far a section has been handed over to the shader.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq)]
pub struct Veil {
    strength: Ease,
    /// Openings narrow on slender parts and on floors about to be walked.
    tight: Ease,
}

impl Veil {
    #[cfg(test)]
    pub const OPEN: Self = Self { strength: Ease::OPEN, tight: Ease::OPEN };

    pub fn strength(self) -> f32 {
        self.strength.weight()
    }

    pub fn tightness(self) -> f32 {
        self.tight.weight()
    }

    /// Layout shared with the shader: strength, tightness, flags, depth inside the part, then
    /// the row of the mass.
    ///
    /// This is the only place where the decisions about a section meet. A protected floor
    /// ignores both the local opening and the mass it belongs to.
    fn tag(self, slot: Slot, protected: bool, bulk: Bulk, depth: [u32; 3]) -> u32 {
        if protected {
            return PROTECTED;
        }
        let strength = (self.strength.weight() * 255.0).round() as u32;
        let tight = (self.tight.weight() * 127.0).round() as u32;
        let flag = |on: bool, bit: u32| if on { bit } else { 0 };
        // An idle section keeps an empty tag, so nothing is sent to the renderer.
        let body_only = strength > 0 && bulk == Bulk::Slender;
        let row = u32::from(slot.0) << SLOT_SHIFT;
        let depth = if strength > 0 { depth[0] | depth[1] << 2 | depth[2] << 4 } else { 0 };
        strength | tight << 8 | flag(body_only, BODY_ONLY) | depth << DEPTH_SHIFT | row
    }
}

/// Sections the shader currently evaluates.
#[derive(Resource, Default)]
pub struct Candidates(pub usize);

pub fn plugin(app: &mut App) {
    app.init_resource::<Candidates>().init_resource::<Evidence>().add_systems(
        Update,
        veil.run_if(|settings: Res<OcclusionSettings>| {
            settings.masking().uses_shader() || settings.is_changed()
        })
        .in_set(Phase::Occlude),
    );
}

pub fn veil(
    time: Res<Time>,
    (world, masses, mut evidence): (Res<LogicalWorld>, Res<Masses>, ResMut<Evidence>),
    mode: Res<ViewMode>,
    masking: Res<OcclusionSettings>,
    easing: Res<RegionSettings>,
    (shape, zoom): (Res<DissolveSettings>, Res<Zoom>),
    (study, trial): (Res<Study>, Res<StudySettings>),
    region: Res<Region>,
    explorer: Single<&Explorer>,
    camera: Single<&Transform, With<Camera3d>>,
    mut sight: ResMut<Sight>,
    mut candidates: ResMut<Candidates>,
    mut costs: ResMut<Costs>,
    mut sections: Query<(&Section, &Slot, &mut Veil, &mut MeshTag)>,
) {
    let start = Instant::now();
    if *mode == ViewMode::Player && masking.masking().treatment().is_some() {
        // The cone goes through what is in the way. The footing and its rails are whole at once.
        let ground = Ground::under(&world.0.map, explorer.footing);
        let settled = |on| if on { Ease::OPEN } else { Ease::default() };
        candidates.0 = 0;
        for (section, slot, mut veil, mut tag) in &mut sections {
            let protected = ground.holds(section) || study.keeps(section.mass);
            let width = study.width(section.mass).filter(|_| !protected);
            let open = width.is_some();
            let tight = width.map_or(0.0, Width::tight);
            candidates.0 += usize::from(open);
            let mut next = *veil;
            if study.is_at_once() || protected {
                next = Veil { strength: settled(open), tight: Ease::at(tight) };
            } else {
                if next.strength == Ease::default() {
                    next.tight = Ease::at(tight);
                }
                let seconds = time.delta_secs();
                // A part that closes keeps the width it had.
                if open {
                    next.tight.approach(tight, &trial.openings, seconds);
                }
                next.strength.advance(open, &trial.openings, seconds);
                if next.strength.is_closed() {
                    next = Veil::default();
                }
            }
            veil.set_if_neq(next);
            let free = [NOT_A_BOX; 3];
            tag.set_if_neq(MeshTag::new(veil.tag(*slot, protected, Bulk::Massive, free)));
        }
        evidence.clear();
        if sight.lost {
            sight.lost = false;
        }
        costs.occlusion = start.elapsed();
        return;
    }
    let active = *mode == ViewMode::Player && masking.masking().opens_locally();
    if !active {
        if !mode.is_changed() && !masking.is_changed() {
            return;
        }
        for (_, _, mut veil, mut tag) in &mut sections {
            veil.set_if_neq(Veil::default());
            tag.set_if_neq(MeshTag::default());
        }
        candidates.0 = 0;
        evidence.clear();
        if sight.lost {
            sight.lost = false;
        }
        return;
    }
    let removes = masking.masking() == Masking::Hybrid;
    let eye = camera.translation;
    let [_, outer] = shape.radii(zoom.opening());
    let lead = SPEED * easing.timing.fade_out + EARLY;
    let scope = region.scope(eye, outer + lead);
    let ground = Ground::under(&world.0.map, explorer.footing);
    let targets = sight_targets(&explorer);
    let seconds = time.delta_secs();
    // Nothing on screen to blend from.
    let cut = region.is_cut() || mode.is_changed();
    evidence.renew(cut);
    let shown = Targets::of(&region, eye, lead);
    let view = View { targets: &shown, structure: &world.0.structure, assembly: &masses.assembly };
    let mut covered = [false; 3];
    let mut count = 0;
    for (section, slot, mut veil, mut tag) in &mut sections {
        let protected = ground.holds(section);
        let near = scope.may_meet(section.bounds.center, section.bounds.half.length());
        let idle = *veil == Veil::default() && *slot == Slot::default() && tag.value == 0;
        if !near && !protected && idle {
            continue;
        }
        let bulk = bulk(&section.bounds);
        // A mass that gives way has nothing left to open. A cut one would show its hollow box.
        let whole = *slot == Slot::default();
        let open = near
            && whole
            && !protected
            && bulk != Bulk::Thin
            && scope.reaches(&section.bounds, bulk)
            && (!removes || masses.may_open(section.part))
            && evidence.justifies(&view, section.part);
        // The body is wider than any thin part, which cannot hide it.
        if near && !open && bulk != Bulk::Thin && whole {
            for (covered, target) in covered.iter_mut().zip(targets) {
                *covered |= section.bounds.meets_segment(target, eye, 0.0);
            }
        }
        let mut next = *veil;
        let walkable = section.surface.is_some_and(|surface| region.connects(surface));
        let tight = walkable || bulk == Bulk::Slender;
        if protected {
            next = Veil::default();
        } else if cut {
            let settled = |on| if on { Ease::OPEN } else { Ease::default() };
            next.strength = settled(open);
            next.tight = settled(tight);
        } else {
            if next.strength == Ease::default() {
                // Nothing shows yet, so there is nothing to ease from.
                next.tight = if tight { Ease::OPEN } else { Ease::default() };
            }
            next.strength.advance(open, &easing.timing, seconds);
            next.tight.advance(tight, &easing.timing, seconds);
            if next.strength.is_closed() {
                next = Veil::default();
            }
        }
        count += usize::from(!next.strength.is_closed());
        veil.set_if_neq(next);
        // Only an opening asks where the outside of the part is.
        let solid = !next.strength.is_closed() && section.surface.is_none();
        let part = solid.then(|| world.0.structure.part(section.part)).flatten();
        let depth =
            part.map_or([NOT_A_BOX; 3], |part| depth_inside(&part.shape, &section.bounds, eye));
        tag.set_if_neq(MeshTag::new(next.tag(*slot, protected, bulk, depth)));
    }
    let lost = covered == [true; 3];
    if sight.lost != lost {
        sight.lost = lost;
    }
    candidates.0 = count;
    costs.occlusion = start.elapsed();
}
