//! An autopilot that only uses the public movement function.

use district_demo::{BODY, District, Landmark};
use glam::{Vec2, Vec3Swizzles};
use strate_core::id::SurfaceId;
use strate_core::routes::shortest_route;
use strate_core::surface::{Footing, Portal, Surface};
use strate_core::walk::walk;

pub struct Explorer<'a> {
    pub district: &'a District,
    pub footing: Footing,
    /// Every surface entered so far.
    pub visited: Vec<SurfaceId>,
}

impl<'a> Explorer<'a> {
    pub fn at(district: &'a District, landmark: Landmark) -> Self {
        Self::on(district, landmark.surface_name())
    }

    pub fn on(district: &'a District, surface: &str) -> Self {
        let surface = district.map.surface_named(surface).unwrap();
        let footing = Footing { surface: surface.id, position: surface.center() };
        Self::resume(district, footing)
    }

    /// Goes on from where a body stands, for example after a door was closed.
    pub fn resume(district: &'a District, footing: Footing) -> Self {
        Self { district, footing, visited: vec![footing.surface] }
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

    /// Moves by one displacement, whatever its length.
    pub fn push(&mut self, displacement: Vec2) {
        let District { map, structure, .. } = self.district;
        self.footing = walk(map, structure.solids(), &BODY, self.footing, displacement).footing;
        if self.visited.last() != Some(&self.footing.surface) {
            self.visited.push(self.footing.surface);
        }
    }

    /// Walks straight toward a plan position at 4.3 m/s and 60 Hz.
    pub fn walk_to(&mut self, x: f32, z: f32) {
        let target = Vec2::new(x, z);
        for _ in 0..6000 {
            let offset = target - self.footing.position.xz();
            if offset.length() < 0.05 {
                return;
            }
            let before = self.footing.position;
            self.push(offset.clamp_length_max(4.3 / 60.0));
            let after = self.footing.position;
            let rise = (after.y - before.y).abs();
            let run = after.xz().distance(before.xz());
            assert!(run < 4.4 / 60.0, "moved by {run} m in one step on {}", self.surface());
            assert!(rise < 0.06, "jumped by {rise} m on {}", self.surface());
            assert!(
                after.distance(before) > 1e-4,
                "stuck on {} at {before} while walking to {target}",
                self.surface(),
            );
        }
        panic!("never reached {target}");
    }

    /// Takes the shortest route through open portals accepted by `allowed`.
    pub fn travel(&mut self, goal: SurfaceId, allowed: impl Fn(&Portal) -> bool) {
        let map = &self.district.map;
        let route = shortest_route(map, self.footing.surface, goal, allowed)
            .unwrap_or_else(|| panic!("no route from {}", self.surface()));
        for point in &route.waypoints[1..] {
            self.walk_to(point.x, point.z);
        }
        assert_eq!(self.footing.surface, goal);
    }

    /// Whether the walk stepped from one of two floors to the other.
    pub fn crossed(&self, a: SurfaceId, b: SurfaceId) -> bool {
        self.visited.windows(2).any(|w| w == [a, b] || w == [b, a])
    }

    /// Visits named surfaces in order.
    pub fn follow(&mut self, names: &[&str]) {
        for name in names {
            self.travel(SurfaceId::from_name(name), |_| true);
        }
    }
}
