//! The opening of treatment B, as the shader makes it.
//!
//! A cone goes from the camera to the figure. Everything in it gives way, near or far, as long as
//! it stands in front of the figure and above the ground under its feet. The cone is always there.
//! It only shows where something is in the way, and has no threshold to cross.

use bevy::math::Vec3Swizzles;
use bevy::prelude::*;

/// Height of the torso above the ground, in meters.
pub const TORSO: f32 = 1.1;
/// Depth in front of the figure over which the opening fades in, in meters. What stands at the
/// depth of the figure or behind it never opens.
pub const IN_FRONT: [f32; 2] = [0.05, 0.25];
/// The same above the ground under the feet.
pub const ABOVE: [f32; 2] = [0.05, 0.25];

/// Share of both radii left to a surface of the route that hides the figure, so that the way
/// around the hole stays readable.
pub const TIGHT: f32 = 0.3;

/// What the shader needs to open the way to the figure.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cone {
    pub torso: Vec3,
    /// Radii at the depth of the figure: fully clear up to the first one, untouched beyond the
    /// second one.
    pub radii: [f32; 2],
}

impl Cone {
    /// Share of a point that is gone, if its part may open. Mirrors `cone_opening` in the shader.
    /// `tight` goes from 0, all of the cone, to 1, its narrow core.
    pub fn opening(&self, eye: Vec3, point: Vec3, tight: f32) -> f32 {
        let scale = 1.0 + (TIGHT - 1.0) * tight;
        let radii = self.radii.map(|radius| radius * scale);
        let ray = (point - eye).normalize_or_zero();
        let toward = self.torso - eye;
        let cover = 1.0 - smoothstep(radii, (toward - ray * toward.dot(ray)).length());
        let depth = (toward.length() - (point - eye).dot(toward.normalize_or_zero())).max(0.0);
        let flat = (self.torso - point).xz().dot(ray.xz().normalize_or_zero());
        let front = smoothstep(IN_FRONT, depth) * smoothstep(IN_FRONT, flat);
        cover * front * smoothstep(ABOVE, point.y - (self.torso.y - TORSO))
    }
}

fn smoothstep([low, high]: [f32; 2], x: f32) -> f32 {
    let t = ((x - low) / (high - low)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[cfg(test)]
mod tests {
    use super::*;

    const EYE: Vec3 = Vec3::new(20.0, 21.1, 20.0);
    const CONE: Cone = Cone { torso: Vec3::new(0.0, TORSO, 0.0), radii: [4.0, 7.0] };

    #[test]
    fn only_what_stands_in_front_and_above_the_feet_opens() {
        let open = |x, y, z| CONE.opening(EYE, Vec3::new(x, y, z), 0.0);
        assert_eq!(open(1.5, 2.6, 1.5), 1.0, "in front of the torso");
        assert_eq!(open(-1.5, 2.6, -1.5), 0.0, "behind the figure");
        assert_eq!(open(1.5, -1.0, 1.5), 0.0, "below the ground in use");
        assert!(open(3.9, 1.1, -3.0) < 1.0, "beside the figure");
    }

    #[test]
    fn it_narrows_toward_the_camera_and_goes_all_the_way() {
        let toward = EYE - CONE.torso;
        let side = Vec3::new(1.0, 0.0, -1.0).normalize();
        for share in [0.1, 0.5, 0.9] {
            let at =
                |offset: f32| CONE.opening(EYE, CONE.torso + toward * share + side * offset, 0.0);
            assert_eq!(at(0.0), 1.0, "at {share} of the way");
            assert!(at(3.5 * (1.0 - share)) > 0.99 && at(8.0 * (1.0 - share)) < 0.01);
            let near = CONE.torso + toward * share + side * 2.5 * (1.0 - share);
            assert_eq!(CONE.opening(EYE, near, 1.0), 0.0, "a surface of the route keeps its edge");
        }
    }
}
