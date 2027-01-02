//! What the cone may open: the parts that lines of sight find in the way, and nothing else.
//!
//! The cone says where an obstacle opens. It says nothing about which surface is an obstacle: the
//! top of a wall behind the figure, a rail, or the wall between two flights also lie in it. So
//! every part has to be found first on a line from the camera to the figure, or to its next
//! steps, where the cone can clear that line.
//!
//! The floor in use and its rails never open. The rest of the route gives way around the figure
//! only, when it hides the figure itself: the flight above, the wall between two flights. What
//! carries the route opens halfway, so that a post or a retaining wall keeps its outline.
//! Lines cross the built geometry, never what is drawn of it, so that an opening is no reason to
//! close.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use bevy::prelude::*;
use strate_core::id::{PartId, SurfaceId};

use crate::study::blocks::Blocks;
use crate::study::cone::Cone;
use crate::study::sightlines::{Mask, Targets};
use crate::study::watch::Steady;
use crate::verdict::Masses;

/// Share of the figure hidden by everything before the way to it opens, then before it closes.
const FIGURE: [f32; 2] = [0.2, 0.01];
/// The same for the next steps.
const STEPS: [f32; 2] = [0.25, 0.1];
/// Share of the next steps that one part has to hide to count among them.
const PART: [f32; 2] = [0.08, 0.01];
/// Seconds that each has to last. A hidden figure does not wait.
const DWELL: [[f32; 2]; 2] = [[0.0, 0.5], [0.1, 0.5]];
/// What opens this much on a line of sight no longer hides what is behind it.
pub const CLEAR: f32 = 0.5;

/// How a part that is in the way opens.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Width {
    Full,
    /// Halfway. The part carries the route, and stands in front of it.
    Half,
    /// Only around the figure. The part is the route itself: a floor, or what parts two flights.
    Narrow,
}

impl Width {
    const ALL: [Self; 3] = [Self::Full, Self::Half, Self::Narrow];

    /// From 0 for the whole cone to 1 for its core, see [`Cone::opening`].
    pub fn tight(self) -> f32 {
        match self {
            Self::Full => 0.0,
            Self::Half => 0.5,
            Self::Narrow => 1.0,
        }
    }
}

/// Why something that hides a target stays.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kept {
    /// The floor in use, or its rail.
    Footing,
    /// It belongs to the route, and the figure shows.
    Route,
    /// The cone does not reach that line.
    Beyond,
    /// It hides too little, or has not for long enough.
    Little,
}

/// One part in the way, for the recordings and the label.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Finding {
    pub part: usize,
    pub hides: Mask,
    /// Lines that the treatment leaves hidden behind it.
    pub left: Mask,
    /// How it opens, or why it does not.
    pub state: Result<Width, Kept>,
}

/// What stands in front of a target for one look.
#[derive(Clone, Copy, Debug, Default)]
struct Evidence {
    hides: Mask,
    /// The lines that the cone would clear, for each width.
    clears: [Mask; 3],
}

#[derive(Clone, Debug, Default)]
pub struct Blockers {
    /// The floor in use with its rails.
    footing: BTreeSet<usize>,
    /// The next floors with their rails, and what stands between two flights.
    route: BTreeSet<usize>,
    /// Posts, beams and walls that carry or edge them.
    carriers: BTreeSet<usize>,
    found: BTreeMap<usize, Evidence>,
    /// Whether the figure, then its next steps, are hidden.
    hidden: [Steady; 2],
    states: BTreeMap<usize, Steady>,
    open: HashMap<PartId, Width>,
    whole: HashSet<PartId>,
}

impl Blockers {
    /// Reads what stands in the way. `drawn` tells whether the part still shows where a line goes
    /// through it, once the storeys above the room have left.
    pub fn look(
        &mut self,
        (masses, blocks): (&Masses, &Blocks),
        own: SurfaceId,
        near: &BTreeSet<SurfaceId>,
        (targets, eye, cone): (&Targets, Vec3, Cone),
        drawn: impl Fn(usize, [Vec3; 2]) -> bool,
    ) {
        self.footing = blocks.railed(own).iter().copied().collect();
        self.route = near.iter().flat_map(|id| blocks.railed(*id)).copied().collect();
        self.carriers = near.iter().flat_map(|id| blocks.furnished(*id)).copied().collect();
        self.carriers.extend(blocks.carriers(masses, &self.carriers));
        self.route.extend(blocks.dividers(near.iter().copied().chain([own])));
        self.route.retain(|i| !self.footing.contains(i));
        self.carriers.retain(|i| !self.footing.contains(i) && !self.route.contains(i));
        self.found.clear();
        targets.cross(
            masses,
            eye,
            |i| blocks.shields(i),
            |i, line, ends| {
                let Some(face) = masses.face(i, eye, ends).filter(|f| drawn(i, [ends[0], *f]))
                else {
                    return;
                };
                let found = self.found.entry(i).or_default();
                found.hides |= 1 << line;
                for (width, clears) in Width::ALL.iter().zip(&mut found.clears) {
                    let open = cone.opening(eye, face, width.tight()) > CLEAR;
                    *clears |= u64::from(open) << line;
                }
            },
        );
    }

    /// Goes on from the last frame. Tells whether something opens or closes.
    pub fn follow(
        &mut self,
        (masses, blocks): (&Masses, &Blocks),
        targets: &Targets,
        seconds: f32,
        at_once: bool,
    ) -> bool {
        if at_once {
            (self.hidden, self.states) = default();
        }
        // What can open at all, and what it would show.
        let of = |i: &usize, e: &Evidence| match self.fits(*i) {
            None => [0.0; 2],
            Some(Width::Narrow) => [targets.shares(e.clears[Width::Narrow as usize])[0], 0.0],
            Some(width) => targets.shares(e.clears[width as usize]),
        };
        let useful: BTreeMap<usize, [f32; 2]> =
            self.found.iter().map(|(i, e)| (*i, of(i, e))).collect();
        let together = self.found.iter().filter(|(i, _)| useful[*i] != [0.0; 2]);
        let together = targets.shares(together.fold(0, |all, (_, e)| all | e.hides));
        for (n, limits) in [FIGURE, STEPS].into_iter().enumerate() {
            let state = &mut self.hidden[n];
            let asked = together[n] > limits[usize::from(state.is_on())];
            state.follow(asked, DWELL[n], seconds, at_once);
        }
        let known: BTreeSet<usize> = useful.keys().chain(self.states.keys()).copied().collect();
        for i in known {
            let [figure, steps] = useful.get(&i).copied().unwrap_or_default();
            let state = self.states.entry(i).or_default();
            let asked = (self.hidden[0].is_on() && figure > 0.0)
                || (self.hidden[1].is_on() && steps > PART[usize::from(state.is_on())]);
            // The obstruction as a whole has already waited.
            state.follow(asked, DWELL[0], seconds, at_once);
            if *state == Steady::default() {
                self.states.remove(&i);
            }
        }
        self.states.retain(|i, _| !self.footing.contains(i));
        let ids = masses.assembly.parts();
        self.whole = self.footing.iter().map(|i| ids[*i]).collect();
        let before = std::mem::take(&mut self.open);
        for (&i, _) in self.states.iter().filter(|(_, state)| state.is_on()) {
            let Some(width) = self.fits(i) else { continue };
            self.open.insert(ids[i], width);
            // A ledge or a pilaster would stay in the air, even one under a roof to walk on. The
            // rail of a floor in use would not.
            let loose = |d: &usize| !self.footing.contains(d) && !self.route.contains(d);
            for detail in blocks.ornaments(masses, i).filter(loose) {
                self.open.insert(ids[detail], width);
            }
        }
        debug_assert!(self.states.keys().all(|i| blocks.shields(*i)));
        self.open != before
    }

    /// The widest opening that a part may take. None for the footing.
    fn fits(&self, part: usize) -> Option<Width> {
        if self.footing.contains(&part) {
            None
        } else if self.route.contains(&part) {
            Some(Width::Narrow)
        } else if self.carriers.contains(&part) {
            Some(Width::Half)
        } else {
            Some(Width::Full)
        }
    }

    pub fn is_waiting(&self) -> bool {
        self.hidden.iter().chain(self.states.values()).any(|state| state.is_waiting())
    }

    /// How the cone goes through a part, if it does.
    pub fn width(&self, part: PartId) -> Option<Width> {
        self.open.get(&part).copied()
    }

    /// Whether a part has to be whole now, whatever it was doing.
    pub fn keeps(&self, part: PartId) -> bool {
        self.whole.contains(&part)
    }

    /// Everything in the way, and what became of it.
    pub fn findings<'a>(&'a self, masses: &'a Masses) -> impl Iterator<Item = Finding> + 'a {
        let ids = masses.assembly.parts();
        self.found.iter().map(move |(&part, found)| {
            let width = self.width(ids[part]);
            let (state, clears) = match width {
                Some(width) => (Ok(width), found.clears[width as usize]),
                None if self.footing.contains(&part) => (Err(Kept::Footing), 0),
                None if self.route.contains(&part) => (Err(Kept::Route), 0),
                None if found.clears[0] == 0 => (Err(Kept::Beyond), 0),
                None => (Err(Kept::Little), 0),
            };
            Finding { part, hides: found.hides, left: found.hides & !clears, state }
        })
    }
}
