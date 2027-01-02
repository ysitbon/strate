//! Steady decisions out of what each look measures.
//!
//! A building further away than a neighbor leaves as soon as it is in the way for a moment. What
//! remains is then measured alone. Neighbors only count as a severe obstruction when, together,
//! they hide both the figure and the ground around it for long enough. Every threshold has a
//! second value for the way back, and none of them depends on what has already left.

use std::collections::{BTreeMap, BTreeSet};

use bevy::prelude::*;

use crate::study::blocks::BlockId;
use crate::study::sightlines::{Mask, Reading};

/// How the figure stays in sight.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Treatment {
    /// A. The buildings that hide it and its route leave, each as a whole.
    Removal,
    /// B. They stay. A cone from the camera to the figure goes through everything.
    Cone,
}

/// When to act. The first value of a pair enters a state, and the second one leaves it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Limits {
    /// A building this close to the figure is a neighbor, in meters.
    pub near: [f32; 2],
    /// Share of the figure, or of the ground, that something further away may hide.
    pub far: [f32; 2],
    /// Seconds before it leaves, and before it comes back.
    pub far_dwell: [f32; 2],
    /// Share of the figure that neighbors hide together in a severe obstruction.
    pub body: [f32; 2],
    /// Share of the ground that they hide at the same time.
    pub route: [f32; 2],
    /// Seconds before it counts as one, and before it is over.
    pub dwell: [f32; 2],
    /// Seconds before a neighbor that hides nothing any more closes again.
    pub part_dwell: f32,
    /// Share of either that one neighbor hides to be treated with the others.
    pub part: [f32; 2],
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            near: [6.0, 8.0],
            far: [0.34, 0.1],
            far_dwell: [0.1, 1.5],
            body: [0.6, 0.35],
            route: [0.6, 0.4],
            dwell: [0.25, 1.5],
            part_dwell: 0.5,
            part: [0.1, 0.03],
        }
    }
}

/// A state that only changes once the opposite was asked for long enough.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Steady {
    on: bool,
    /// Seconds since the other state was first asked for.
    against: f32,
}

impl Steady {
    pub fn is_on(self) -> bool {
        self.on
    }

    pub fn is_waiting(self) -> bool {
        self.against > 0.0
    }

    pub fn follow(&mut self, asked: bool, dwell: [f32; 2], seconds: f32, at_once: bool) {
        if asked == self.on {
            self.against = 0.0;
            return;
        }
        self.against += seconds;
        if at_once || self.against >= dwell[usize::from(self.on)] {
            *self = Self { on: asked, against: 0.0 };
        }
    }
}

/// An obstruction that stays, and why.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Stuck {
    /// Leaving would take away the floor in use, or what it rests on.
    Kept(BlockId),
    /// The ground itself stands in the way.
    Ground,
    /// The walls of the room in use, up to its ceiling.
    Walls,
    /// Supports of the floor in use, or several things that hide too little each.
    Remains,
}

/// What was decided about the blocks in the way.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Watch {
    near: BTreeSet<BlockId>,
    far: BTreeMap<BlockId, Steady>,
    severe: Steady,
    /// Neighbors treated while the obstruction is severe.
    blockers: BTreeMap<BlockId, Steady>,
    /// Shares of the figure and of the ground hidden by the neighbors, without any treatment.
    pub loss: [f32; 2],
    /// Whether the last look led to another decision.
    changed: bool,
}

impl Watch {
    /// Goes on from the last look. `at_once` skips every wait, for the first frame after a cut.
    pub fn follow(&mut self, limits: &Limits, reading: &Reading, seconds: f32, at_once: bool) {
        let before = self.decision();
        if at_once {
            *self = Self::default();
        }
        self.weigh(limits, reading, seconds, at_once);
        self.changed = at_once || self.decision() != before;
    }

    fn decision(&self) -> (bool, Vec<BlockId>, Vec<BlockId>) {
        (self.severe.on, self.far().collect(), self.blockers().collect())
    }

    fn weigh(&mut self, limits: &Limits, reading: &Reading, seconds: f32, at_once: bool) {
        let blocks = &reading.blocks;
        let within = |id: BlockId, known: bool| {
            blocks.get(&id).is_some_and(|b| b.distance <= limits.near[usize::from(known)])
        };
        let near = blocks.keys().copied().filter(|id| within(*id, self.near.contains(id)));
        self.near = near.collect();
        let share = |id: &BlockId| {
            let [body, route] = reading.shares(blocks.get(id).map_or(0, |b| b.mask));
            body.max(route)
        };
        // Once it has left, a building further away stays out of the count whatever it hides.
        let far: BTreeSet<BlockId> = blocks.keys().chain(self.far.keys()).copied().collect();
        for id in far {
            // A blocker that falls behind stays away: it must not come back just to leave again.
            let handed = self.blockers.get(&id).is_some_and(|s| s.on);
            let known = handed || self.far.get(&id).is_some_and(|s| s.on);
            let asked = !self.near.contains(&id) && share(&id) > limits.far[usize::from(known)];
            let state = self.far.entry(id).or_default();
            state.follow(asked, limits.far_dwell, seconds, at_once || (handed && asked));
            if *state == Steady::default() {
                self.far.remove(&id);
            }
        }
        let together = self.near.iter().map(|id| blocks[id].mask).fold(0, |a, b| a | b);
        self.loss = reading.shares(together);
        let level = usize::from(self.severe.on);
        let [body, route] = self.loss;
        // One of them back in view is enough to read the place again.
        let asked = body > limits.body[level] && route > limits.route[level];
        self.severe.follow(asked, limits.dwell, seconds, at_once);
        if !self.severe.on {
            self.blockers.clear();
            return;
        }
        let known: BTreeSet<BlockId> =
            self.near.iter().chain(self.blockers.keys()).copied().collect();
        for id in known {
            let on = self.blockers.get(&id).is_some_and(|s| s.on);
            let asked = self.near.contains(&id) && share(&id) > limits.part[usize::from(on)];
            let state = self.blockers.entry(id).or_default();
            // The obstruction as a whole has already waited.
            state.follow(asked, [0.0, limits.part_dwell], seconds, at_once);
            if *state == Steady::default() {
                self.blockers.remove(&id);
            }
        }
    }

    /// Blocks further away that have to leave.
    pub fn far(&self) -> impl Iterator<Item = BlockId> + '_ {
        self.far.iter().filter(|(_, s)| s.on).map(|(id, _)| *id)
    }

    /// Neighbors that hide the figure and its route together.
    pub fn blockers(&self) -> impl Iterator<Item = BlockId> + '_ {
        self.blockers.iter().filter(|(_, s)| s.on).map(|(id, _)| *id)
    }

    pub fn is_severe(&self) -> bool {
        self.severe.on
    }

    /// Whether the last look changed a decision, or may have.
    pub fn is_changing(&self) -> bool {
        self.changed
    }

    /// Whether a wait is running, so that the next frame may decide otherwise without any move.
    pub fn is_waiting(&self) -> bool {
        let waits = |s: &Steady| s.is_waiting();
        waits(&self.severe) || self.far.values().any(waits) || self.blockers.values().any(waits)
    }

    /// What still hides the figure and the ground, after some blocks have left.
    pub fn rest(reading: &Reading, left: &BTreeSet<BlockId>) -> Mask {
        let stay = reading.blocks.iter().filter(|(id, _)| !left.contains(id));
        stay.map(|(_, b)| b.mask).fold(reading.ground | reading.own, |a, b| a | b)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_state_waits_before_it_changes_and_forgets_a_short_request() {
        let mut state = Steady::default();
        let dwell = [0.25, 0.5];
        for _ in 0..3 {
            state.follow(true, dwell, 0.1, false);
            state.follow(false, dwell, 0.1, false);
        }
        assert!(!state.on, "three short requests are not a long one");
        (0..3).for_each(|_| state.follow(true, dwell, 0.1, false));
        assert!(state.on);
        (0..4).for_each(|_| state.follow(false, dwell, 0.1, false));
        assert!(state.on);
        state.follow(false, dwell, 0.1, false);
        assert!(!state.on);
        state.follow(true, dwell, 0.0, true);
        assert!(state.on, "a cut does not wait");
    }
}
