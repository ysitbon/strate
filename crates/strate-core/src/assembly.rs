//! How parts depend on one another: which mass a detail belongs to, and what a part carries.
//!
//! Together with the owner of each part, this gives several levels of grouping without a
//! fixed hierarchy: a building, a mass with its details, a single part. Whatever stands on a
//! mass is found by following the contacts, so a storey, a roof, or a wing needs no label.
//!
//! The index is derived from a [`Structure`] and holds no state of its own. Parts are
//! numbered in identity order, so that callers can keep side tables in plain arrays.

use crate::geometry::{Bounds, OrientedBox};
use crate::id::PartId;
use crate::structure::{Part, Role, Structure};

/// Lists of part numbers, one list for each part.
#[derive(Clone, Debug, Default)]
struct Links {
    /// Where each list starts, and one last entry for the end.
    starts: Vec<u32>,
    links: Vec<u32>,
}

impl Links {
    fn new(count: usize, mut pairs: Vec<(u32, u32)>) -> Self {
        pairs.sort_unstable();
        pairs.dedup();
        let start = |i: usize| pairs.partition_point(|(from, _)| (*from as usize) < i) as u32;
        Self {
            starts: (0..=count).map(start).collect(),
            links: pairs.iter().map(|p| p.1).collect(),
        }
    }

    fn of(&self, i: usize) -> &[u32] {
        &self.links[self.starts[i] as usize..self.starts[i + 1] as usize]
    }
}

#[derive(Clone, Debug, Default)]
pub struct Assembly {
    parts: Vec<PartId>,
    anchored: Vec<bool>,
    hosts: Vec<u32>,
    details: Links,
    supports: Links,
    carried: Links,
}

impl Assembly {
    #[must_use]
    pub fn of(structure: &Structure) -> Self {
        let parts: Vec<PartId> = structure.parts().map(|p| p.id).collect();
        let index = |id: &PartId| parts.binary_search(id).ok().map(|i| i as u32);
        let count = parts.len();
        let supports: Vec<(u32, u32)> = structure
            .parts()
            .enumerate()
            .flat_map(|(i, part)| {
                part.supports.iter().filter_map(index).map(move |s| (i as u32, s))
            })
            .collect();
        let nearest: Vec<u32> = structure
            .parts()
            .enumerate()
            .map(|(i, part)| {
                chosen_host(structure, part).and_then(|h| index(&h)).unwrap_or(i as u32)
            })
            .collect();
        // A detail may be fixed to another detail. Contacts between details can form a ring,
        // so the climb is bounded.
        let hosts: Vec<u32> =
            (0..count as u32).map(|i| (0..8).fold(i, |at, _| nearest[at as usize])).collect();
        let details =
            hosts.iter().enumerate().filter(|(i, h)| *i as u32 != **h).map(|(i, h)| (*h, i as u32));
        Self {
            anchored: structure.parts().map(|p| p.role == Role::Foundation).collect(),
            details: Links::new(count, details.collect()),
            carried: Links::new(count, supports.iter().map(|(i, s)| (*s, *i)).collect()),
            supports: Links::new(count, supports),
            hosts,
            parts,
        }
    }

    /// Identities in the order of their numbers.
    #[must_use]
    pub fn parts(&self) -> &[PartId] {
        &self.parts
    }

    #[must_use]
    pub fn index(&self, part: PartId) -> Option<usize> {
        self.parts.binary_search(&part).ok()
    }

    /// The mass that a rail, pilaster, or bracket belongs to. Any other part is its own host.
    #[must_use]
    pub fn host(&self, part: usize) -> usize {
        self.hosts[part] as usize
    }

    /// Details fixed to a mass, directly or through another detail.
    pub fn details(&self, host: usize) -> impl Iterator<Item = usize> + '_ {
        self.details.of(host).iter().map(|i| *i as usize)
    }

    pub fn supports(&self, part: usize) -> impl Iterator<Item = usize> + '_ {
        self.supports.of(part).iter().map(|i| *i as usize)
    }

    /// Parts that rest on this one or hang from it.
    pub fn carried(&self, part: usize) -> impl Iterator<Item = usize> + '_ {
        self.carried.of(part).iter().map(|i| *i as usize)
    }

    /// Parts left without any contact, directly or not, to a foundation once some contacts
    /// are gone. `changed` lists the parts that lost something, `holds(support, part)` tells
    /// whether a contact remains. The changed parts themselves are never reported.
    ///
    /// One remaining contact is enough, unlike in [`Structure::unsupported`]. This answers
    /// "would it float?", not "would it stand?".
    #[must_use]
    pub fn left_floating(
        &self,
        changed: &[usize],
        holds: impl Fn(usize, usize) -> bool,
    ) -> Vec<usize> {
        let mut state = vec![State::Untouched; self.parts.len()];
        for &i in changed {
            state[i] = State::Changed;
        }
        // Everything above a lost contact is in doubt.
        let mut doubtful = Vec::new();
        for &i in changed {
            for c in self.carried(i) {
                if state[c] == State::Untouched && !holds(i, c) && !self.anchored[c] {
                    state[c] = State::Doubtful;
                    doubtful.push(c);
                }
            }
        }
        let mut next = 0;
        while let Some(&i) = doubtful.get(next) {
            next += 1;
            for c in self.carried(i) {
                if state[c] == State::Untouched && !self.anchored[c] {
                    state[c] = State::Doubtful;
                    doubtful.push(c);
                }
            }
        }
        // Whatever still touches something sound is sound, and so is what it carries.
        let mut sound: Vec<usize> = Vec::new();
        for &i in &doubtful {
            if self.supports(i).any(|s| state[s] != State::Doubtful && holds(s, i)) {
                sound.push(i);
            }
        }
        while let Some(i) = sound.pop() {
            if state[i] != State::Doubtful {
                continue;
            }
            state[i] = State::Untouched;
            sound.extend(self.carried(i).filter(|&c| state[c] == State::Doubtful && holds(i, c)));
        }
        doubtful.retain(|&i| state[i] == State::Doubtful);
        doubtful.sort_unstable();
        doubtful
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum State {
    Untouched,
    Changed,
    Doubtful,
}

/// Rails, pilasters, and brackets. They belong to a mass.
pub(crate) fn is_detail(part: &Part) -> bool {
    matches!(part.role, Role::Trim | Role::Bracket)
}

/// The support a detail shares the most contact with. A mass comes before another detail, then
/// one from the same owner comes first.
fn chosen_host(structure: &Structure, detail: &Part) -> Option<PartId> {
    if !is_detail(detail) {
        return None;
    }
    let candidates = detail.supports.iter().filter_map(|s| structure.part(*s));
    let best = candidates.max_by(|a, b| {
        let own = |p: &Part| p.group == detail.group;
        let contact = |p: &Part| shared_volume(&detail.shape, &p.shape);
        is_detail(b)
            .cmp(&is_detail(a))
            .then(own(a).cmp(&own(b)))
            .then(contact(a).total_cmp(&contact(b)))
            // Equal contacts are common in a grid. The smallest identity wins.
            .then(b.id.cmp(&a.id))
    })?;
    Some(best.id)
}

/// Overlap of two bounds, widened a little so that touching faces count.
fn shared_volume(a: &OrientedBox, b: &OrientedBox) -> f32 {
    let (Bounds { min: a0, max: a1 }, Bounds { min: b0, max: b1 }) = (a.bounds(), b.bounds());
    (a1.min(b1) - a0.max(b0) + 0.1).max(glam::Vec3::ZERO).element_product()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::structure::Era;
    use glam::Vec3;

    fn part(name: &str, group: &str, role: Role, min: [f32; 3], max: [f32; 3]) -> Part {
        let shape = OrientedBox::from_bounds(Bounds::new(Vec3::from(min), Vec3::from(max)));
        Part::new(name, group, Era(0), role, shape)
    }

    /// Two towers joined by a slab, with a rail on the slab and a pilaster on one tower.
    fn towers() -> (Structure, Assembly) {
        let structure = Structure::new([
            part("bed", "ground", Role::Foundation, [-50.0, -2.0, -50.0], [50.0, 0.0, 50.0]),
            part("west", "west", Role::Volume, [0.0, 0.0, 0.0], [4.0, 10.0, 4.0]),
            part("east", "east", Role::Volume, [12.0, 0.0, 0.0], [16.0, 10.0, 4.0]),
            part("link", "link", Role::Slab, [3.0, 10.0, 0.0], [13.0, 10.4, 4.0]),
            part("hut", "hut", Role::Volume, [6.0, 10.4, 1.0], [8.0, 12.4, 3.0]),
            part("rail", "link", Role::Trim, [4.0, 10.4, 3.9], [12.0, 11.4, 4.0]),
            part("pilaster", "east", Role::Trim, [16.0, 2.0, 1.0], [16.3, 10.0, 1.4]),
        ])
        .unwrap();
        let assembly = Assembly::of(&structure);
        (structure, assembly)
    }

    fn at(assembly: &Assembly, name: &str) -> usize {
        assembly.index(PartId::from_name(name)).unwrap()
    }

    fn floating(gone: &[&str]) -> Vec<&'static str> {
        let (_, assembly) = towers();
        let gone: Vec<usize> = gone.iter().map(|n| at(&assembly, n)).collect();
        let left = assembly.left_floating(&gone, |support, _| !gone.contains(&support));
        let names = ["bed", "west", "east", "link", "hut", "rail", "pilaster"];
        names.into_iter().filter(|n| left.contains(&at(&assembly, n))).collect()
    }

    #[test]
    fn a_detail_belongs_to_the_mass_it_touches_most() {
        let (_, assembly) = towers();
        let host = |name: &str| assembly.host(at(&assembly, name));
        assert_eq!(host("pilaster"), at(&assembly, "east"));
        assert_eq!(host("rail"), at(&assembly, "link"));
        assert_eq!(host("hut"), at(&assembly, "hut"), "a volume is a mass of its own");
        let details: Vec<_> = assembly.details(at(&assembly, "link")).collect();
        assert_eq!(details, [at(&assembly, "rail")]);
    }

    /// Following the pilaster would leave the lintel behind when the tower next door goes.
    #[test]
    fn a_detail_prefers_a_mass_over_another_detail() {
        let structure = Structure::new([
            part("bed", "ground", Role::Foundation, [-9.0, -1.0, -9.0], [9.0, 0.0, 9.0]),
            part("tower", "tower", Role::Volume, [0.0, 0.0, 0.0], [4.0, 9.0, 4.0]),
            part("pilaster", "porch", Role::Trim, [3.9, 0.0, 1.0], [4.5, 5.0, 2.0]),
            part("lintel", "porch", Role::Trim, [3.95, 4.0, 1.0], [4.5, 5.0, 3.0]),
        ])
        .unwrap();
        let assembly = Assembly::of(&structure);
        let lintel = at(&assembly, "lintel");
        assert!(assembly.supports(lintel).any(|s| s == at(&assembly, "pilaster")));
        assert_eq!(assembly.host(lintel), at(&assembly, "tower"));
    }

    #[test]
    fn a_span_floats_only_when_its_last_support_goes() {
        assert_eq!(floating(&["east"]), ["pilaster"]);
        assert_eq!(floating(&["east", "west"]), ["link", "hut", "rail", "pilaster"]);
        assert_eq!(floating(&["link"]), ["hut", "rail"]);
    }

    #[test]
    fn a_mass_cut_below_a_contact_no_longer_holds_it() {
        let (structure, assembly) = towers();
        let gone = ["east", "west"].map(|n| at(&assembly, n));
        let base = |i: usize| structure.part(assembly.parts()[i]).unwrap().shape.bounds().min.y;
        // Both towers keep their first five meters.
        let left = assembly.left_floating(&gone, |s, c| !gone.contains(&s) || base(c) < 5.0);
        assert!(left.contains(&at(&assembly, "link")));
        assert!(!left.contains(&at(&assembly, "pilaster")), "it starts below the cut");
    }

    /// A ring of parts that only hold each other must not keep itself in the air.
    #[test]
    fn mutual_contacts_do_not_count_as_support() {
        let structure = Structure::new([
            part("bed", "g", Role::Foundation, [-9.0, -1.0, -9.0], [9.0, 0.0, 9.0]),
            part("post", "g", Role::Column, [0.0, 0.0, 0.0], [1.0, 4.0, 1.0]),
            part("a", "g", Role::Slab, [0.0, 4.0, 0.0], [3.0, 4.4, 1.0]),
            part("b", "g", Role::Slab, [3.0, 4.0, 0.0], [6.0, 4.4, 1.0]),
        ])
        .unwrap();
        let assembly = Assembly::of(&structure);
        let [post, a, b] = ["post", "a", "b"].map(|n| at(&assembly, n));
        assert!(assembly.supports(a).any(|s| s == b) && assembly.supports(b).any(|s| s == a));
        assert_eq!(assembly.left_floating(&[post], |s, _| s != post), {
            let mut both = [a, b];
            both.sort_unstable();
            both
        });
    }
}
