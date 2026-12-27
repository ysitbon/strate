//! Where the stability studies stand.

use bevy::math::Vec3Swizzles;
use bevy::prelude::*;
use district_demo::District;
use strate_core::surface::Footing;

use crate::scenes::Scene;

/// Distance between two spots of the survey, in meters. The player view is wider than this, so
/// neighboring pictures overlap.
const SPACING: f32 = 6.0;
/// Room kept from the edge of a floor.
const MARGIN: f32 = 0.4;

/// Which places a study visits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tour {
    /// Every walkway instead of the chosen views of the layout.
    pub everywhere: bool,
    /// One place out of this many, starting from the first number. Lets several processes
    /// divide a tour.
    pub share: [usize; 2],
}

impl Default for Tour {
    fn default() -> Self {
        Self { everywhere: false, share: [0, 1] }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Spot {
    /// Usable as a file name.
    pub name: String,
    pub footing: Footing,
    pub heading: Vec2,
}

impl Tour {
    pub fn spots(self, district: &District) -> Vec<Spot> {
        let all = if self.everywhere { survey(district) } else { chosen(district) };
        let [first, every] = self.share;
        all.into_iter().skip(first).step_by(every).collect()
    }
}

fn chosen(district: &District) -> Vec<Spot> {
    let places = Scene::of(district.layout()).places();
    let spots = places.filter_map(|(name, floor, at, heading)| {
        let surface = district.map.surface_named(floor)?;
        let footing = Footing { surface: surface.id, position: surface.at(at) };
        Some(Spot { name: name.into(), footing, heading })
    });
    spots.collect()
}

/// Spots spread over every floor, whatever the layout. The middle of a floor always counts.
fn survey(district: &District) -> Vec<Spot> {
    let mut spots = Vec::new();
    for surface in district.map.surfaces() {
        let middle = surface.center().xz();
        let (low, high) = surface.boundary.bounds();
        let count = |low: f32, high: f32| ((high - low) * 0.5 / SPACING) as i32;
        let (across, along) = (count(low.x, high.x), count(low.y, high.y));
        let grid = (-across..=across).flat_map(|x| (-along..=along).map(move |z| (x, z)));
        for (i, (x, z)) in grid.enumerate() {
            let at = middle + Vec2::new(x as f32, z as f32) * SPACING;
            if (x, z) != (0, 0) && !surface.boundary.contains(at, -MARGIN) {
                continue;
            }
            // Successive spots face different ways, so that openings vary.
            let turn = spots.len() as f32 * 2.4;
            spots.push(Spot {
                name: format!("{}@{i}", surface.name).replace('/', "."),
                footing: Footing { surface: surface.id, position: surface.at(at) },
                heading: Vec2::from_angle(turn),
            });
        }
    }
    spots
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use district_demo::Layout;

    use super::*;

    #[test]
    fn a_survey_stands_on_every_floor_and_shares_cover_it_once() {
        for layout in Layout::ALL {
            let district = District::of(layout);
            let tour = |share| Tour { everywhere: true, share }.spots(&district);
            let all = tour([0, 1]);
            let floors: HashSet<_> = all.iter().map(|s| s.footing.surface).collect();
            assert_eq!(floors.len(), district.map.surfaces().len());
            for spot in &all {
                let floor = district.map.surface(spot.footing.surface).unwrap();
                assert!(floor.boundary.contains(spot.footing.position.xz(), 1e-3), "{spot:?}");
            }
            let names: HashSet<_> = all.iter().map(|s| &s.name).collect();
            assert_eq!(names.len(), all.len(), "images would overwrite one another");
            let parts: usize = (0..3).map(|i| tour([i, 3]).len()).sum();
            assert_eq!(parts, all.len());
        }
    }
}
