//! Walks a scripted figure along real routes.

use std::collections::VecDeque;

use bevy::prelude::*;
use strate_core::id::SurfaceId;
use strate_core::routes::shortest_route;

use crate::LogicalWorld;

/// Waypoints left to reach.
#[derive(Default)]
pub struct Route(VecDeque<Vec3>);

impl Route {
    /// The shortest way through each surface in turn.
    pub fn through(world: &LogicalWorld, surfaces: &[&str]) -> Self {
        let legs = surfaces.windows(2).filter_map(|leg| {
            let [from, to] = [leg[0], leg[1]].map(SurfaceId::from_name);
            shortest_route(&world.0.map, from, to, |_| true)
        });
        Self(legs.flat_map(|route| route.waypoints).collect())
    }

    /// Straight lines between places in plan. The floors decide the elevation.
    pub fn along(places: &[[f32; 2]]) -> Self {
        Self(places.iter().map(|[x, z]| Vec3::new(*x, 0.0, *z)).collect())
    }

    /// Direction to walk from here, or zero at the end.
    pub fn direction(&mut self, here: Vec3) -> Vec2 {
        while self.0.front().is_some_and(|p| (p - here).xz().length() < 0.15) {
            self.0.pop_front();
        }
        self.0.front().map_or(Vec2::ZERO, |p| (p - here).xz().normalize_or_zero())
    }

    pub fn is_done(&self) -> bool {
        self.0.is_empty()
    }
}
