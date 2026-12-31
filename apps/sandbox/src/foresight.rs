//! Looks a moment ahead while a close view turns around the figure.
//!
//! From a few meters away a turn passes a wall every few degrees. A wall that comes back as soon as
//! it may is often in the way again before it is whole, whatever it waits for first. So the sides
//! that the view is about to reach are judged as well, and what one of them needs gone stays gone.
//! This only ever delays a return: nothing leaves earlier for it, and a view at rest forgets it.

use std::collections::BTreeMap;

use strate_core::id::PartId;

use crate::azimuth::{SECTOR, wrapped};
use crate::reveal::Side;
use crate::verdict::Verdicts;

/// How far ahead, in seconds. A little more than it takes a wall to come back.
const AHEAD: f32 = 0.4;
/// Kept for a little longer than the pace says, in seconds. It is never quite steady.
const MARGIN: f32 = 0.1;
/// The view never turns by more than this in that time, in degrees. A flick of the mouse ends soon.
const FARTHEST: f32 = 90.0;
/// Time constant of the pace that is counted on, in seconds.
const STEADY: f32 = 0.08;

#[derive(Debug, Default)]
pub struct Foresight {
    /// Degrees in a second.
    pace: f32,
    clock: f32,
    /// The furthest side judged, with what it needs out of the way.
    ahead: Option<(Side, Verdicts)>,
    /// Sides judged before the view reached them.
    judged: BTreeMap<u32, Verdicts>,
    /// When the view will have passed the last side that needs a part cut or gone, and the last one
    /// that needs it gone.
    until: BTreeMap<PartId, [f32; 2]>,
}

impl Foresight {
    /// Follows the view, which has turned by some degrees since the last frame.
    pub fn follow(&mut self, turned: f32, seconds: f32) {
        if seconds > 0.0 {
            self.pace += (turned / seconds - self.pace) * (1.0 - (-seconds / STEADY).exp());
            self.clock += seconds;
        }
        let now = self.clock;
        self.until.retain(|_, until| until[0] > now);
    }

    /// The side that the view is about to reach, if that is another one.
    pub fn next(&self, side: Side) -> Option<Side> {
        let by = (self.pace * AHEAD).clamp(-FARTHEST, FARTHEST);
        let sectors = (by / SECTOR).round();
        let azimuth = wrapped(side.azimuth + sectors * SECTOR);
        (sectors != 0.0).then_some(Side { azimuth, ..side })
    }

    /// Whether this is the side looked at last.
    pub fn knows(&self, side: Side) -> bool {
        self.ahead.as_ref().is_some_and(|(ahead, _)| *ahead == side)
    }

    /// Takes what the side ahead needs out of the way.
    pub fn look(&mut self, side: Side, verdicts: Verdicts) {
        self.pass();
        self.judged.insert(side.azimuth.to_bits(), verdicts.clone());
        self.ahead = Some((side, verdicts));
    }

    /// What was found for a side before the view reached it. Each is only needed once.
    pub fn recall(&mut self, side: Side) -> Option<Verdicts> {
        self.judged.remove(&side.azimuth.to_bits())
    }

    /// Forgets the sides that were judged from another place or zoom, not what they needed.
    pub fn move_on(&mut self) {
        self.pass();
        self.judged.clear();
    }

    pub fn forget(&mut self) {
        *self = Self::default();
    }

    /// Whether a part will have to be out of the way again in a moment, or gone altogether.
    pub fn needs(&self, part: PartId, gone: bool) -> bool {
        let ahead = self.ahead.as_ref().and_then(|(_, verdicts)| verdicts.get(&part));
        self.until.get(&part).is_some_and(|until| until[usize::from(gone)] > self.clock)
            || ahead.is_some_and(|verdict| !gone || verdict.is_gone())
    }

    pub fn is_idle(&self) -> bool {
        self.ahead.is_none() && self.until.is_empty()
    }

    fn pass(&mut self) {
        let until = self.clock + AHEAD + MARGIN;
        for (part, verdict) in self.ahead.take().into_iter().flat_map(|(_, verdicts)| verdicts) {
            let known = self.until.entry(part).or_default();
            known[0] = until;
            if verdict.is_gone() {
                known[1] = until;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::verdict::{Reason, Treatment, Verdict};

    const FRAME: f32 = 1.0 / 60.0;

    fn hiding(name: &str) -> Verdicts {
        let gone = Verdict { treatment: Treatment::Hidden, reason: Reason::Foreground };
        [(PartId::from_name(name), gone)].into_iter().collect()
    }

    #[test]
    fn it_looks_the_way_the_view_turns_and_nowhere_at_rest() {
        let side = Side { azimuth: 45.0, zoom: -1.0 };
        let ahead = [90.0, -90.0, 0.0, 9000.0].map(|pace| {
            let mut foresight = Foresight::default();
            (0..60).for_each(|_| foresight.follow(pace * FRAME, FRAME));
            foresight.next(side).map(|side| side.azimuth)
        });
        assert_eq!(ahead, [Some(81.0), Some(9.0), None, Some(135.0)]);
    }

    /// What was judged from one zoom says nothing about another one, but a wall still waits for it.
    #[test]
    fn another_zoom_is_judged_again() {
        let mut foresight = Foresight::default();
        let side = Side { azimuth: 81.0, zoom: -1.0 };
        foresight.look(side, hiding("tower"));
        foresight.move_on();
        assert!(foresight.recall(side).is_none() && !foresight.knows(side));
        assert!(foresight.needs(PartId::from_name("tower"), true));
    }

    /// A building that the next side needs away stays away until that side has passed.
    #[test]
    fn what_is_needed_ahead_is_kept_until_the_view_has_passed_it() {
        let mut foresight = Foresight::default();
        let tower = PartId::from_name("tower");
        let side = |azimuth| Side { azimuth, zoom: -1.0 };
        foresight.look(side(81.0), hiding("tower"));
        assert!(foresight.needs(tower, true) && foresight.knows(side(81.0)));
        foresight.look(side(82.5), Verdicts::default());
        assert!(foresight.recall(side(81.0)).is_some() && foresight.recall(side(81.0)).is_none());
        (0..29).for_each(|_| foresight.follow(1.5, FRAME));
        assert!(foresight.needs(tower, true));
        (0..2).for_each(|_| foresight.follow(1.5, FRAME));
        assert!(
            !foresight.needs(tower, true) && !foresight.needs(PartId::from_name("wall"), false)
        );
    }
}
