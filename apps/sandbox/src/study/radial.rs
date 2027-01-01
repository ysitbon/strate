//! The opening of treatment B, as the shader makes it.
//!
//! One opening, always around the torso of the figure. It never moves toward the camera or along
//! the route, and never grows to make up for what it misses.

use bevy::math::Vec3Swizzles;
use bevy::prelude::*;

/// Height of the torso above the ground, in meters.
pub const TORSO: f32 = 1.1;
/// Depth in front of the figure over which the opening fades in, in meters. What stands at the
/// depth of the figure or behind it never opens.
pub const IN_FRONT: [f32; 2] = [0.05, 0.25];
/// The same above the ground under the feet.
pub const ABOVE: [f32; 2] = [0.05, 0.25];

/// How the distance to the torso is measured.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Variant {
    /// In the world. A facade that lies beyond the sphere stays closed.
    Sphere,
    /// Across the line of sight, at the depth of the figure. The opening looks the same on
    /// screen, and goes through everything in front.
    Projected,
}

/// What the shader needs to open the blockers.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Radial {
    pub variant: Variant,
    pub torso: Vec3,
    /// Fully clear up to the first one, untouched beyond the second one.
    pub radii: [f32; 2],
    /// From 0, closed, to 1, open.
    pub weight: f32,
}

impl Radial {
    /// Share of a point that is gone, if it belongs to a blocker. Mirrors `radial` in the shader.
    pub fn opening(&self, eye: Vec3, point: Vec3) -> f32 {
        let ray = (point - eye).normalize_or_zero();
        let toward = self.torso - eye;
        let distance = match self.variant {
            Variant::Sphere => point.distance(self.torso),
            Variant::Projected => (toward - ray * toward.dot(ray)).length(),
        };
        let cover = 1.0 - smoothstep(self.radii, distance);
        let depth = (toward.length() - (point - eye).dot(toward.normalize_or_zero())).max(0.0);
        let flat = (self.torso - point).xz().dot(ray.xz().normalize_or_zero());
        let front = smoothstep(IN_FRONT, depth) * smoothstep(IN_FRONT, flat);
        self.weight * cover * front * smoothstep(ABOVE, point.y - (self.torso.y - TORSO))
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

    fn radial(variant: Variant) -> Radial {
        Radial { variant, torso: Vec3::Y * TORSO, radii: [4.0, 7.0], weight: 1.0 }
    }

    #[test]
    fn a_facade_near_the_figure_opens_in_both_variants() {
        for variant in [Variant::Sphere, Variant::Projected] {
            let open = |p: Vec3| radial(variant).opening(EYE, p);
            assert_eq!(open(Vec3::new(1.5, 2.6, 1.5)), 1.0, "in front of the torso");
            assert_eq!(open(Vec3::new(-1.5, 2.6, -1.5)), 0.0, "behind the figure");
            assert_eq!(open(Vec3::new(1.5, -1.0, 1.5)), 0.0, "below the ground in use");
            let rim = open(Vec3::new(3.9, 1.1, -3.0));
            assert!(rim < 1.0, "beside the figure: {rim}");
        }
    }

    /// The miss that the playtest is about: the sphere never reaches a facade beyond it.
    #[test]
    fn a_facade_beyond_the_sphere_only_opens_in_projection() {
        let toward = (EYE - Vec3::Y * TORSO).normalize();
        let far = Vec3::Y * TORSO + toward * 9.0;
        assert_eq!(radial(Variant::Sphere).opening(EYE, far), 0.0);
        assert_eq!(radial(Variant::Projected).opening(EYE, far), 1.0);
    }

    /// Seen at the depth of the figure, both openings have the same size.
    #[test]
    fn both_variants_have_the_same_radii_at_the_depth_of_the_figure() {
        let toward = (EYE - Vec3::Y * TORSO).normalize();
        let across = toward.cross(Vec3::Y).normalize();
        for radius in [3.0_f32, 5.0, 6.0, 7.5] {
            // A little in front, where anything may open at all.
            let at = Vec3::Y * TORSO + across * radius + toward * 0.4;
            let [a, b] = [Variant::Sphere, Variant::Projected].map(|v| radial(v).opening(EYE, at));
            assert!((a - b).abs() < 0.03, "{radius}: {a} {b}");
        }
    }
}
