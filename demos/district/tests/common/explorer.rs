//! An autopilot that only uses the public movement function.

use district_demo::{BODY, District, Landmark};
use glam::{Vec2, Vec3Swizzles};
use strate_core::routes::shortest_route;
use strate_core::surface::{Footing, Surface};
use strate_core::walk::walk;

pub struct Explorer<'a> {
    pub district: &'a District,
    pub footing: Footing,
}

impl<'a> Explorer<'a> {
    pub fn at(district: &'a District, landmark: Landmark) -> Self {
        Self {
            district,
            footing: district.landmark(landmark),
        }
    }

    fn floor(&self) -> &'a Surface {
        self.district.map.surface(self.footing.surface).unwrap()
    }

    pub fn surface(&self) -> &'a str {
        &self.floor().name
    }

    pub fn elevation(&self) -> f32 {
        self.footing.position.y
    }

    /// Walks straight toward a plan position at 4.3 m/s and 60 Hz.
    pub fn walk_to(&mut self, x: f32, z: f32) {
        let target = Vec2::new(x, z);
        for _ in 0..6000 {
            let offset = target - self.footing.position.xz();
            if offset.length() < 0.05 {
                return;
            }
            let step = offset.clamp_length_max(4.3 / 60.0);
            let next = walk(
                &self.district.map,
                self.district.structure.solids(),
                &BODY,
                self.footing,
                step,
            );
            let rise = (next.footing.position.y - self.footing.position.y).abs();
            assert!(rise < 0.06, "jumped by {rise} m on {}", self.surface());
            assert!(
                next.footing.position.distance(self.footing.position) > 1e-4,
                "stuck on {} at {} while walking to {target}",
                self.surface(),
                self.footing.position,
            );
            self.footing = next.footing;
        }
        panic!("never reached {target}");
    }

    /// Visits named surfaces in order, always through open portals.
    pub fn follow(&mut self, names: &[&str]) {
        for name in names {
            let map = &self.district.map;
            let goal = map
                .surface_named(name)
                .unwrap_or_else(|| panic!("no surface `{name}`"));
            let route = shortest_route(map, self.footing.surface, goal.id, |_| true)
                .unwrap_or_else(|| panic!("no route from {} to {name}", self.surface()));
            for point in &route.waypoints[1..] {
                self.walk_to(point.x, point.z);
            }
            assert_eq!(self.surface(), *name);
        }
    }
}
