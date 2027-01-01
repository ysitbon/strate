//! Moves sections between whole, cut and gone.
//!
//! Sections that go from the same state to the same state share one row of the table read by the
//! shader. A section asked to do something else takes the progress of its row along, so that
//! nothing ever jumps or starts over.

use std::collections::{BTreeMap, HashMap, HashSet};

use bevy::prelude::*;

use crate::region::Timing;
use crate::reveal::{SLOTS, Shown, Slot};
use crate::transition::{Passage, Stand};
use crate::verdict::Reason;

#[derive(Clone, Copy, Debug, PartialEq)]
struct Row {
    passage: Passage,
    target: Stand,
    reason: Reason,
    anchor: f32,
}

#[derive(Clone, Debug, Default)]
pub struct Table {
    rows: BTreeMap<u16, Row>,
    /// Rows created by the change under way, by the row they come from and what they head for.
    moves: HashMap<(u16, [u32; 4]), u16>,
    /// Requests refused because the table was full.
    pub overflow: usize,
}

fn bits(stand: Stand) -> [u32; 4] {
    let plane = stand.plane();
    let kind = u32::from(matches!(stand, Stand::Cut(_)));
    [kind, plane.x.to_bits(), plane.y.to_bits(), plane.z.to_bits()]
}

impl Table {
    /// Starts a change of plan. Sections moved by the same change stay together.
    pub fn begin(&mut self) {
        self.moves.clear();
    }

    /// The row that takes a section from where `slot` left it to another state.
    pub fn shift(&mut self, slot: Slot, to: Stand, reason: Reason, ground: f32, now: bool) -> Slot {
        let from = self.rows.get(&slot.0).copied();
        let heading = from.map_or(Stand::Whole, |row| row.target);
        if heading == to && !now {
            return slot;
        }
        if now && to == Stand::Whole {
            return Slot::default();
        }
        // At once, where a section comes from does not matter.
        let key = (if now { 0 } else { slot.0 }, bits(to));
        if let Some(known) = self.moves.get(&key) {
            return Slot(*known);
        }
        let free = (1..SLOTS as u16).find(|n| !self.rows.contains_key(n));
        let Some(number) = free else {
            self.overflow += 1;
            return slot;
        };
        let passage = if now {
            Passage::resting(to)
        } else {
            from.map_or(Passage::default(), |row| row.passage)
        };
        let anchor = from.map_or(ground, |row| row.anchor);
        self.rows.insert(number, Row { passage, target: to, reason, anchor });
        self.moves.insert(key, number);
        Slot(number)
    }

    pub fn advance(&mut self, timing: &Timing, seconds: f32) {
        for row in self.rows.values_mut() {
            row.passage.advance(row.target, Vec2::ZERO, timing, seconds);
        }
    }

    /// Whether some rows have nothing left to do.
    pub fn is_loose(&self) -> bool {
        let whole = |row: &Row| row.passage.rest() == Some(Stand::Whole);
        self.rows.values().any(whole) || !self.moves.is_empty()
    }

    /// Frees the rows of sections that are whole again, or that no section reads, and joins those
    /// that came to rest in the same state.
    pub fn tidy<'a>(&mut self, slots: impl Iterator<Item = Mut<'a, Slot>>) {
        let mut joined: HashMap<[u32; 4], u16> = HashMap::new();
        let mut instead: HashMap<u16, u16> = HashMap::new();
        for (number, row) in &self.rows {
            let Some(rest) = row.passage.rest().filter(|rest| *rest == row.target) else {
                continue;
            };
            let same =
                if rest == Stand::Whole { 0 } else { *joined.entry(bits(rest)).or_insert(*number) };
            instead.insert(*number, same);
        }
        let mut used = HashSet::new();
        for mut slot in slots {
            let own = instead.get(&slot.0).copied().unwrap_or(slot.0);
            slot.set_if_neq(Slot(own));
            used.insert(own);
        }
        self.rows.retain(|number, _| used.contains(number));
        self.moves.clear();
    }

    /// Whether nothing is on its way.
    #[cfg(test)]
    pub fn is_settled(&self) -> bool {
        self.rows.values().all(|row| row.passage.rest() == Some(row.target))
    }

    pub fn shown(&self) -> impl Iterator<Item = Shown> + '_ {
        self.rows.iter().map(|(slot, row)| Shown {
            slot: *slot,
            reason: row.reason,
            planes: row.passage.planes(),
            gone: row.passage.gone(),
            anchor: row.anchor,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TIMING: Timing = Timing { fade_out: 0.2, fade_in: 0.2, return_delay: 0.0 };
    const CUT: Stand = Stand::Cut(Vec3::new(0.0, 0.0, 3.0));

    fn gone(table: &Table, slot: Slot) -> f32 {
        table.shown().find(|row| row.slot == slot.0).map_or(0.0, |row| row.gone)
    }

    #[test]
    fn sections_of_one_change_share_a_row_and_keep_their_progress() {
        let mut table = Table::default();
        let go = |table: &mut Table, slots: &mut [Slot], to| {
            table.begin();
            for slot in slots {
                *slot = table.shift(*slot, to, Reason::Foreground, 0.0, false);
            }
        };
        let mut slots = [Slot::default(); 3];
        go(&mut table, &mut slots, Stand::Gone);
        assert!(slots[0].0 != 0 && slots.iter().all(|s| *s == slots[0]));
        table.advance(&TIMING, 0.1);
        let half = gone(&table, slots[0]);
        assert!((0.4..0.6).contains(&half), "{half}");
        // One of them turns back from where it is.
        go(&mut table, &mut slots[..1], Stand::Whole);
        assert_ne!(slots[0], slots[1]);
        assert_eq!(gone(&table, slots[0]), half);
        (0..5).for_each(|_| table.advance(&TIMING, 0.05));
        let mut world = World::new();
        let all: Vec<Entity> = slots.iter().map(|s| world.spawn(*s).id()).collect();
        table.tidy(world.query::<&mut Slot>().iter_mut(&mut world));
        let after: Vec<Slot> = all.iter().map(|e| *world.get::<Slot>(*e).unwrap()).collect();
        assert_eq!(after[0], Slot::default());
        assert_eq!((after[1], table.shown().count()), (slots[1], 1));
    }

    #[test]
    fn a_change_at_once_rests_where_it_goes() {
        let mut table = Table::default();
        table.begin();
        let cut = table.shift(Slot::default(), CUT, Reason::Storey, 0.0, true);
        assert!(table.is_settled());
        assert_eq!(table.shift(cut, Stand::Whole, Reason::Storey, 0.0, true), Slot::default());
    }
}
