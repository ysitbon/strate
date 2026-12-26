//! Measures how far a part is from hiding a target.

use bevy::prelude::*;
use strate_core::geometry::OrientedBox;

/// Distance between a box and a line of sight, in meters at the depth of the target.
pub fn gap(shape: &OrientedBox, eye: Vec3, target: Vec3) -> f32 {
    if shape.meets_segment(target, eye, 0.0) {
        return 0.0;
    }
    let inverse = shape.rotation.inverse();
    let (start, sight) = (inverse * (target - shape.center), inverse * (eye - target));
    // What stands closer to the eye covers more.
    let at = |t: f32| {
        let outside = (start + sight * t).abs() - shape.half;
        outside.max(Vec3::ZERO).length() / (1.0 - t)
    };
    // The distance has a single valley along the line.
    let (mut low, mut high) = (0.0, 0.98);
    for _ in 0..20 {
        let third = (high - low) / 3.0;
        if at(low + third) <= at(high - third) {
            high -= third;
        } else {
            low += third;
        }
    }
    at(low).min(at(high))
}

#[cfg(test)]
mod tests {
    use super::*;

    const EYE: Vec3 = Vec3::new(16.0, 20.0, 16.0);

    #[test]
    fn a_gap_is_measured_where_the_target_stands() {
        let target = Vec3::Y;
        let along = (EYE - target).normalize();
        let side = along.cross(Vec3::Y).normalize();
        for depth in [0.0, 5.0, 14.0] {
            let cube = |offset: f32| OrientedBox {
                center: target + along * depth + side * offset,
                half: Vec3::splat(0.01),
                rotation: Quat::IDENTITY,
            };
            let closer = EYE.distance(target) / (EYE.distance(target) - depth);
            assert_eq!(gap(&cube(0.0), EYE, target), 0.0);
            let seen = gap(&cube(1.0), EYE, target);
            assert!((seen - closer).abs() < 0.05, "{depth} m in front: {seen}, not {closer}");
        }
    }
}
