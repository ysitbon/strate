//! One record for each layout, read by the scripted modes.

use bevy::prelude::*;
use district_demo::Layout;

use super::{reference, relief, scale};
use crate::camera::{Framing, Orbit};

pub struct Scene {
    /// Inspection view of the whole layout.
    pub overview: Orbit,
    /// Framings of the player camera that the preset key goes through. The first one is used
    /// at launch.
    pub framings: &'static [Framing],
    /// What the cutaway opens.
    pub cut: Cut,
    pub shots: &'static [Shot],
    pub clips: &'static [Clip],
    /// Surfaces of the measured walk.
    pub walk: &'static [&'static str],
}

impl Scene {
    pub fn of(layout: Layout) -> &'static Self {
        match layout {
            Layout::Reference => &reference::SCENE,
            Layout::Scale => &scale::SCENE,
            Layout::Relief => &relief::SCENE,
        }
    }

    /// Name, floor, position, and heading of the player views taken without any key.
    pub fn places(&self) -> impl Iterator<Item = (&'static str, &'static str, Vec2, Vec2)> {
        let plain = self.shots.iter().take_while(|shot| shot.keys.is_empty());
        plain.filter_map(|shot| match shot.view {
            View::Walk { surface, at, heading } => Some((shot.name, surface, at, heading)),
            View::Orbit(_) => None,
        })
    }
}

/// Everything of these owners on the camera side of a plane is removed from view.
pub struct Cut {
    pub owners: &'static [&'static str],
    pub z: f32,
}

pub enum View {
    Walk { surface: &'static str, at: Vec2, heading: Vec2 },
    Orbit(Orbit),
}

pub struct Shot {
    pub name: &'static str,
    /// Diagnostic keys pressed first. Their effect lasts until pressed again.
    pub keys: &'static [KeyCode],
    pub view: View,
}

pub const fn shot(name: &'static str, keys: &'static [KeyCode], view: View) -> Shot {
    Shot { name, keys, view }
}

pub const fn walk(surface: &'static str, x: f32, z: f32, heading: Vec2) -> View {
    View::Walk { surface, at: Vec2::new(x, z), heading }
}

pub enum Action {
    /// A cut to another place.
    Place(&'static str, f32, f32),
    Walk(Vec2, f32),
    Follow(&'static [&'static str]),
    /// Straight from one place in plan to the next, so that a walk can hug a wall.
    Along(&'static [[f32; 2]]),
    Wait(f32),
    /// Turns the camera around the figure at a steady pace, by this many degrees in this many
    /// seconds.
    Turn(f32, f32),
    /// Brings the camera to about this distance, in meters and seconds, with the motion of the
    /// wheel. It arrives during the next action. Zero is the distance of the framing.
    Zoom(f32, f32),
    /// Several of these at once, until all of them are over.
    Together(&'static [Action]),
}

pub struct Clip {
    pub name: &'static str,
    pub actions: &'static [Action],
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::LogicalWorld;
    use crate::route::Route;
    use district_demo::District;

    fn stands(world: &LogicalWorld, name: &str, at: Vec2) -> bool {
        let surface = world.0.map.surface_named(name);
        surface.is_some_and(|s| s.boundary.contains(at, 0.0))
    }

    #[test]
    fn every_clip_starts_on_a_real_floor_and_follows_an_existing_route() {
        for layout in Layout::ALL {
            let world = LogicalWorld(District::of(layout));
            for clip in Scene::of(layout).clips {
                for action in clip.actions {
                    match action {
                        Action::Place(name, x, z) => {
                            let at = Vec2::new(*x, *z);
                            assert!(stands(&world, name, at), "{}: {name} at {at}", clip.name);
                        }
                        Action::Follow(surfaces) => {
                            for leg in surfaces.windows(2) {
                                assert!(!Route::through(&world, leg).is_done(), "{leg:?}");
                            }
                        }
                        Action::Walk(..)
                        | Action::Along(_)
                        | Action::Wait(_)
                        | Action::Turn(..)
                        | Action::Zoom(..) => {}
                        Action::Together(all) => {
                            let ways = |a: &&Action| {
                                matches!(a, Action::Walk(..) | Action::Along(_) | Action::Follow(_))
                            };
                            assert!(all.iter().filter(ways).count() <= 1, "{}", clip.name);
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn every_view_and_the_measured_walk_name_real_floors() {
        for layout in Layout::ALL {
            let (world, scene) = (LogicalWorld(District::of(layout)), Scene::of(layout));
            for (name, surface, at, _) in scene.places() {
                assert!(stands(&world, surface, at), "{name}: {surface} at {at}");
            }
            for leg in scene.walk.windows(2) {
                assert!(!Route::through(&world, leg).is_done(), "{leg:?}");
            }
        }
    }
}
