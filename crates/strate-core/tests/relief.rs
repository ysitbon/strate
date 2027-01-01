//! Streets on relief: where a slope meets a landing, and where two streets only share a place in
//! plan.

use glam::{Vec2, Vec3, Vec3Swizzles};
use strate_core::id::SurfaceId;
use strate_core::routes::shortest_route;
use strate_core::solids::SolidIndex;
use strate_core::surface::{Footing, PlanError, Surface, WalkMap, WalkPlan};
use strate_core::walk::{Body, walk};

const BODY: Body = Body { radius: 0.35, height: 1.8, step: 0.35 };

/// A street that falls by 0.9 m while it narrows and turns, down to a landing.
fn street() -> Surface {
    let corners = [[0.0, 0.0, 0.0], [0.0, 0.0, 4.0], [8.0, -0.9, 3.0], [8.0, -0.9, 0.6]];
    Surface::sloped("street", &corners.map(Vec3::from)).expect("both ends are level and parallel")
}

fn landing(level: f32) -> Surface {
    let corners = [[8.0, 0.0], [12.0, -0.5], [12.5, 4.0], [8.0, 3.6]];
    let corners = corners.map(|[x, z]| Vec3::new(x, level, z));
    Surface::sloped("landing", &corners).expect("a level outline")
}

fn joined(level: f32) -> Result<WalkMap, PlanError> {
    let mut plan = WalkPlan::default();
    plan.add(street());
    plan.add(landing(level));
    plan.link("street", "landing");
    plan.build()
}

fn steer(map: &WalkMap, mut at: Footing, target: Vec2) -> (Footing, f32) {
    let mut jump = 0.0_f32;
    for _ in 0..1000 {
        let offset = target - at.position.xz();
        if offset.length() < 0.02 {
            break;
        }
        let step = offset.clamp_length_max(4.3 / 60.0);
        let next = walk(map, &SolidIndex::default(), &BODY, at, step).footing;
        jump = jump.max((next.position.y - at.position.y).abs());
        at = next;
    }
    (at, jump)
}

#[test]
fn a_slope_meets_a_landing_without_a_step() {
    let map = joined(-0.9).unwrap();
    let street = map.surface_named("street").unwrap();
    let start = Footing { surface: street.id, position: street.at(Vec2::new(1.0, 2.0)) };
    let (end, down) = steer(&map, start, Vec2::new(10.5, 2.0));
    assert_eq!(end.surface, SurfaceId::from_name("landing"));
    assert!((end.position.y + 0.9).abs() < 1e-4);
    let (back, up) = steer(&map, end, Vec2::new(1.0, 2.0));
    assert!((back.position - start.position).length() < 0.05);
    // No more than the slope itself gives at each frame.
    assert!(down.max(up) < 0.12 * 4.3 / 60.0, "{down} and {up}");
}

/// A landing a few centimeters too low is an error of the plan, not a small step.
#[test]
fn a_landing_at_a_wrong_elevation_is_refused() {
    for level in [-0.85, -0.95, -1.8] {
        let found = joined(level).err();
        assert!(matches!(found, Some(PlanError::NoSharedEdge(..))), "{level}: {found:?}");
    }
}

#[test]
fn a_street_over_another_one_leads_nowhere_near_it() {
    let mut plan = WalkPlan::default();
    plan.add(street());
    let over = [[3.0, 6.0, -5.0], [5.0, 6.0, -5.0], [6.0, 6.0, 9.0], [4.0, 6.0, 9.0]];
    plan.add(Surface::sloped("over", &over.map(Vec3::from)).unwrap());
    let map = plan.build().unwrap();
    let [low, high] = ["street", "over"].map(SurfaceId::from_name);
    assert!(shortest_route(&map, low, high, |_| true).is_none());
    let at = map.surface(high).unwrap().at(Vec2::new(4.6, 2.0));
    assert!(map.surface(low).unwrap().boundary.contains(at.xz(), 0.0), "the two overlap in plan");
    for turn in 0..16 {
        let heading = Vec2::from_angle(turn as f32 * std::f32::consts::TAU / 16.0);
        let from = Footing { surface: high, position: at };
        let end = walk(&map, &SolidIndex::default(), &BODY, from, heading * 30.0).footing;
        assert_eq!((end.surface, end.position.y), (high, 6.0));
    }
}

/// Linking them anyway is refused.
#[test]
fn a_link_between_two_levels_is_refused() {
    let mut plan = WalkPlan::default();
    plan.add(street());
    let over = [[8.0, 2.0, 0.6], [12.0, 2.0, 0.6], [12.0, 2.0, 3.0], [8.0, 2.0, 3.0]];
    plan.add(Surface::sloped("over", &over.map(Vec3::from)).unwrap());
    plan.link("street", "over");
    assert!(matches!(plan.build(), Err(PlanError::NoSharedEdge(..))));
}
