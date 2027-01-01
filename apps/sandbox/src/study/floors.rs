//! Floors that stay whole although the cone goes through them.
//!
//! The one under the feet never opens. The others within a walk show where to go, so they stay as
//! well, with what carries them, until one of them hides the figure: the upper flight of a stair,
//! or the bridge that one has just left.

use std::collections::{BTreeMap, BTreeSet, HashSet};

use bevy::prelude::*;
use strate_core::id::{PartId, SurfaceId};

use crate::study::blocks::Blocks;
use crate::study::sightlines::Targets;
use crate::study::watch::Steady;
use crate::verdict::Masses;

/// Share of the figure that a floor hides before it opens, then before it closes again.
const HIDES: [f32; 2] = [0.2, 0.01];
/// Seconds that each has to last.
const DWELL: [f32; 2] = [0.1, 0.5];

#[derive(Clone, Debug, Default)]
pub struct Floors {
    /// Parts of the floor in use.
    own: BTreeSet<usize>,
    /// Parts of the others, and the share of the figure that each floor hides.
    near: BTreeMap<SurfaceId, (BTreeSet<usize>, f32)>,
    open: BTreeMap<SurfaceId, Steady>,
    closed: HashSet<PartId>,
}

impl Floors {
    /// Measures what the floors around the figure hide.
    pub fn look(
        &mut self,
        (masses, blocks): (&Masses, &Blocks),
        own: SurfaceId,
        near: &BTreeSet<SurfaceId>,
        (targets, eye): (&Targets, Vec3),
    ) {
        self.own = blocks.floor(own).iter().copied().collect();
        let others = near.iter().filter(|id| **id != own);
        let groups = others.map(|id| {
            let mut parts: BTreeSet<usize> = blocks.floor(*id).iter().copied().collect();
            parts.extend(blocks.carriers(masses, &parts));
            (*id, parts)
        });
        let groups: Vec<(SurfaceId, BTreeSet<usize>)> = groups.collect();
        let mut masks = vec![0; groups.len()];
        let counts = |i: usize| groups.iter().any(|(_, parts)| parts.contains(&i));
        targets.cross(masses, eye, counts, |i, line, _| {
            for (mask, (_, parts)) in masks.iter_mut().zip(&groups) {
                if parts.contains(&i) {
                    *mask |= 1 << line;
                }
            }
        });
        let shares = masks.iter().map(|mask| targets.shares(*mask)[0]);
        self.near =
            groups.iter().zip(shares).map(|((id, parts), s)| (*id, (parts.clone(), s))).collect();
    }

    /// Goes on from the last frame. Tells whether the list changed.
    pub fn follow(&mut self, masses: &Masses, seconds: f32, at_once: bool) {
        if at_once {
            self.open.clear();
        }
        self.open.retain(|id, _| self.near.contains_key(id));
        for (id, (_, share)) in &self.near {
            let state = self.open.entry(*id).or_default();
            let asked = *share > HIDES[usize::from(state.is_on())];
            state.follow(asked, DWELL, seconds, at_once);
        }
        let mut closed = self.own.clone();
        let is_open = |id: &SurfaceId| self.open[id].is_on();
        let of = |open: bool| {
            let floors = self.near.iter().filter(move |(id, _)| is_open(id) == open);
            floors.flat_map(|(_, (parts, _))| parts.iter().copied())
        };
        // Two floors may share a post.
        let opened: BTreeSet<usize> = of(true).collect();
        closed.extend(of(false).filter(|i| !opened.contains(i)));
        let ids = masses.assembly.parts();
        self.closed = closed.into_iter().map(|i| ids[i]).collect();
    }

    pub fn is_waiting(&self) -> bool {
        self.open.values().any(|state| state.is_waiting())
    }

    /// Whether the cone leaves a part alone.
    pub fn keeps(&self, part: PartId) -> bool {
        self.closed.contains(&part)
    }
}
