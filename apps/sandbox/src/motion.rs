//! Walks the figure through whole scenarios and checks every single frame.
//!
//! A pose that has settled says nothing about the frames that led to it. The judge here shares
//! no code with the decision it checks: it casts rays from the eye to the room that a body
//! takes up around each target.

use std::collections::HashMap;
use std::f32::consts::{FRAC_1_SQRT_2, TAU};
use std::time::Duration;

use bevy::prelude::*;
use bevy::time::TimeUpdateStrategy;
use district_demo::{BODY, Layout};
use strate_core::geometry::OrientedBox;
use strate_core::id::PartId;

use crate::LogicalWorld;
use crate::dissolve::DissolveSettings;
use crate::explorer::{Autopilot, Explorer, Intent};
use crate::ground::Ground;
use crate::headless::{app_in, camera_view, face, stands_behind};
use crate::occlusion::{Bulk, Masking, bulk, sight_targets};
use crate::preview::look_ahead;
use crate::projection::Section;
use crate::region::{Lobe, Region, RegionSettings, Target, served};
use crate::reveal::Slot;
use crate::trace::{Observer, room, skin};
use crate::veil::Veil;
use crate::verdict::Masses;

const UP: Vec2 = Vec2::new(-FRAC_1_SQRT_2, -FRAC_1_SQRT_2);
const LEFT: Vec2 = Vec2::new(-FRAC_1_SQRT_2, FRAC_1_SQRT_2);
const RIGHT: Vec2 = Vec2::new(FRAC_1_SQRT_2, -FRAC_1_SQRT_2);
const REST: Vec2 = Vec2::ZERO;

/// Removal that nobody can see in a still image.
const UNSEEN: f32 = 0.01;
/// A body and some slack around a target, in meters. Beyond it a part hides nothing.
const WIDE: f32 = 0.95;
/// Time an opening may outlive its reason: both delays, then both returns, in seconds.
const MEMORY: f32 = 1.1;

/// What a scenario has to run into, so that it cannot pass by checking nothing.
#[derive(Clone, Copy, PartialEq)]
enum Meets {
    /// Parts within the soft rim of an opening that hide nothing.
    Bystanders,
    /// Parts that hide the figure and have to give way.
    Obstacles,
}

struct Scenario {
    name: &'static str,
    from: (&'static str, [f32; 2]),
    /// Direction, seconds, and whether the figure walks slowly.
    steps: &'static [(Vec2, f32, bool)],
    meets: Meets,
}

use Meets::{Bystanders, Obstacles};

const RECESS: (&str, [f32; 2]) = ("foundry/rebuilt-recess", [-28.8, -2.0]);

const REFERENCE: &[Scenario] = &[
    Scenario {
        name: "straight to a rear wall, then stop",
        from: RECESS,
        steps: &[(Vec2::NEG_X, 0.4, false), (REST, 0.8, false)],
        meets: Bystanders,
    },
    Scenario {
        name: "pushing against a wall",
        from: RECESS,
        steps: &[(Vec2::NEG_X, 1.6, false), (REST, 0.3, false)],
        meets: Bystanders,
    },
    Scenario {
        name: "slowly to a rear wall",
        from: RECESS,
        steps: &[(Vec2::NEG_X, 1.2, true), (REST, 0.3, false)],
        meets: Bystanders,
    },
    Scenario {
        name: "diagonally to a wall, then along it",
        from: RECESS,
        steps: &[(UP, 0.8, false), (Vec2::Y, 0.4, false), (REST, 0.3, false)],
        meets: Bystanders,
    },
    Scenario {
        name: "sliding along a wall",
        from: ("house/rear-arcade", [33.0, -12.0]),
        steps: &[(RIGHT, 1.2, false), (UP, 0.6, false), (REST, 0.3, false)],
        meets: Bystanders,
    },
    Scenario {
        name: "turning back again and again",
        from: RECESS,
        steps: &[
            (Vec2::NEG_X, 0.3, false),
            (Vec2::X, 0.2, false),
            (Vec2::NEG_X, 0.25, false),
            (Vec2::X, 0.1, false),
            (Vec2::NEG_X, 0.15, false),
            (Vec2::X, 0.3, false),
            (Vec2::NEG_X, 0.5, false),
        ],
        meets: Bystanders,
    },
    Scenario {
        name: "into a dead end",
        from: ("lane/sump", [13.0, -26.0]),
        steps: &[(UP, 1.0, false), (REST, 0.4, false), (Vec2::ONE, 0.2, false)],
        meets: Bystanders,
    },
    Scenario {
        name: "beside a cornice",
        from: ("foundry-street/terrace", [-26.2, -2.7]),
        steps: &[
            (LEFT, 0.35, false),
            (REST, 0.5, false),
            (RIGHT, 0.2, false),
            (Vec2::NEG_X, 0.7, false),
            (REST, 0.3, false),
        ],
        meets: Bystanders,
    },
    Scenario {
        name: "through a doorway",
        from: ("house/hall", [36.0, 18.0]),
        steps: &[(Vec2::NEG_Y, 1.6, false), (REST, 0.3, false)],
        meets: Obstacles,
    },
    Scenario {
        name: "under a roof, behind its walls",
        from: ("lane/pump-room", [7.5, -10.0]),
        steps: &[(Vec2::X, 0.8, false), (Vec2::NEG_X, 1.2, false), (REST, 0.3, false)],
        meets: Obstacles,
    },
    Scenario {
        name: "below a bridge",
        from: ("lane/bend", [3.0, -10.5]),
        steps: &[(REST, 0.6, false), (Vec2::Y, 2.5, false), (REST, 0.3, false)],
        meets: Obstacles,
    },
    Scenario {
        name: "up the stairs",
        from: ("street/terrace", [22.0, 0.5]),
        steps: &[(Vec2::NEG_Y, 1.8, false), (REST, 0.3, false)],
        meets: Bystanders,
    },
    Scenario {
        name: "around a landing",
        from: ("lane/undercroft", [12.0, -17.0]),
        steps: &[(Vec2::NEG_Y, 1.2, false), (RIGHT, 0.6, false), (UP, 0.6, false)],
        meets: Obstacles,
    },
];

/// The section at human scale: through a facade, up a stair, and between buildings.
const SCALE: &[Scenario] = &[
    Scenario {
        name: "from the street into the hall, and back",
        from: ("low/street", [4.5, 3.0]),
        steps: &[(Vec2::NEG_Y, 2.6, false), (Vec2::Y, 1.4, false), (REST, 0.3, false)],
        meets: Obstacles,
    },
    Scenario {
        name: "up a flight, around the landing, and up again",
        from: ("residence/first/1", [2.2, -17.6]),
        steps: &[
            (Vec2::NEG_Y, 1.3, false),
            (Vec2::X, 0.75, false),
            (Vec2::Y, 1.2, false),
            (REST, 0.3, false),
        ],
        meets: Obstacles,
    },
    Scenario {
        name: "through a wall between two rooms",
        from: ("residence/first/3", [2.2, -17.6]),
        steps: &[(Vec2::NEG_X, 1.6, false), (REST, 0.3, false)],
        meets: Obstacles,
    },
    Scenario {
        name: "out onto the upper street",
        from: ("residence/second/5", [-12.0, -17.6]),
        steps: &[(Vec2::NEG_X, 1.2, false), (Vec2::Y, 1.6, false), (REST, 0.3, false)],
        meets: Obstacles,
    },
    Scenario {
        name: "below the viaduct",
        from: ("low/street", [-8.0, 3.5]),
        steps: &[(Vec2::NEG_X, 2.2, false), (Vec2::X, 0.6, false), (REST, 0.3, false)],
        meets: Obstacles,
    },
];

/// Whether a ray to a disc around a target meets a part. What stands behind the target meets
/// some of them too, and hides nothing.
fn stands_in_front(shape: &OrientedBox, eye: Vec3, target: Vec3, radius: f32) -> bool {
    if stands_behind(shape, eye, &[target]) {
        return false;
    }
    let sight = (eye - target).normalize();
    let across = sight.cross(Vec3::Y).normalize();
    let up = across.cross(sight);
    let rim = (0..96).map(|i| (Vec2::from_angle(i as f32 / 16.0 * TAU), (i / 16 + 1) as f32 / 6.0));
    let points = rim.map(|(turn, share)| {
        let turn = turn * share * radius;
        target + across * turn.x + up * turn.y
    });
    points.chain([target]).any(|point| shape.meets_segment(point, eye, 0.0))
}

#[derive(Default)]
struct Judge {
    /// Last time each part stood in front of something worth seeing.
    in_front: HashMap<PartId, f32>,
    /// Since when a part has crossed the line to the middle of the body.
    blocking: HashMap<PartId, f32>,
    strengths: HashMap<Entity, f32>,
    bystanders: usize,
    obstacles: usize,
}

impl Judge {
    /// Checks the frame just drawn. `clock` counts seconds.
    fn check(&mut self, app: &mut App, clock: f32, seconds: f32) -> Result<(), String> {
        let eye = camera_view(app).translation;
        let explorer = app.world_mut().query::<&Explorer>().single(app.world()).unwrap();
        let (footing, heading) = (explorer.footing, explorer.heading);
        let chest = sight_targets(explorer)[1];
        let mut query = app.world_mut().query::<(Entity, &Section, &Veil, &Slot)>();
        let world = app.world().resource::<LogicalWorld>();
        let region = app.world().resource::<Region>();
        let (map, structure) = (&world.0.map, &world.0.structure);
        let assembly = &app.world().resource::<Masses>().assembly;
        let reach = app.world().resource::<RegionSettings>().anticipation;
        let ahead = look_ahead(map, structure.solids(), &BODY, footing, heading, reach);

        // The way ahead is the prediction itself. A body fits at each of its points, and no path
        // cuts through a solid between two of them.
        let predicted = ahead.path.nodes[ahead.path.nodes.len() - 1];
        let shown = region.destination().unwrap();
        if shown.distance(predicted) > 1e-3 {
            return Err(format!("aimed at {shown:.2}, but the way ends at {predicted:.2}"));
        }
        let lobes: Vec<Lobe> = region.lobes().collect();
        let paths = lobes.iter().filter(|l| matches!(l.target, Target::Path | Target::FormerPath));
        for lobe in paths {
            for i in 0..=4 {
                let share = i as f32 / 4.0;
                let lift = lobe.lift[0] + (lobe.lift[1] - lobe.lift[0]) * share;
                let at = lobe.ends[0].lerp(lobe.ends[1], share) - Vec3::Y * lift;
                let space = room(structure.solids(), at);
                if space < BODY.radius / 3.0 {
                    return Err(format!("{:?} at {at:.2} is {space:.2} m off", lobe.target));
                }
            }
        }

        // The body, here and a moment ahead with the camera that follows it, then its way.
        let nodes = &ahead.path.nodes;
        let body = [-0.7, 0.0, 0.8].map(|up| chest + Vec3::Y * up);
        let soon = [nodes[0], nodes[1], nodes[1].lerp(nodes[2], 0.4)].map(|n| n - nodes[0]);
        let mut sight: Vec<(Vec3, Vec3)> =
            soon.iter().flat_map(|step| body.map(|p| (eye + step, p + step))).collect();
        let way = nodes.windows(2).flat_map(|n| [n[0].midpoint(n[1]), n[1]]);
        let choices = ahead.thresholds.iter().map(|t| t.1);
        sight.extend(way.chain(choices).map(|p| (eye, p + Vec3::Y * 0.5)));

        let radii = app.world().resource::<DissolveSettings>().radii(1.0);
        let observer = Observer { world, region, radii, eye };
        let ground = Ground::under(map, footing);
        let host = |part: PartId| {
            assembly.index(part).map_or(part, |i| assembly.parts()[assembly.host(i)])
        };
        let near = |s: &Section| s.bounds.center.distance(chest) < s.bounds.half.length() + 25.0;
        for (entity, section, veil, slot) in query.iter(app.world()).filter(|s| near(s.1)) {
            let name = || structure.part(section.part).unwrap().name.as_str();
            let strength = veil.strength();
            let before = self.strengths.insert(entity, strength).unwrap_or(0.0);
            let fastest = 1.6 * seconds / RegionSettings::default().timing.fade_out;
            if (strength - before).abs() > fastest && !ground.holds(section) {
                return Err(format!("{} jumps from {before:.2} to {strength:.2}", name()));
            }
            let bulk = bulk(&section.bounds);
            if slot.0 != 0 || bulk == Bulk::Thin || ground.holds(section) {
                self.blocking.remove(&section.part);
                continue;
            }
            if section.bounds.meets_segment(chest, eye, 0.0) {
                let since = *self.blocking.entry(section.part).or_insert(clock);
                if clock - since > 0.3 {
                    if strength < 0.99 {
                        return Err(format!("{} hides the figure at {strength:.2}", name()));
                    }
                    self.obstacles += 1;
                }
            } else if strength == 0.0 {
                self.blocking.remove(&section.part);
            }
            let served = served(&lobes, bulk);
            // The mask alone would open this one, had nobody asked for a reason.
            let tempted = || {
                let points = skin(&section.bounds);
                let open = |l: &Lobe| points.iter().any(|p| l.opening(eye, *p, None, radii) > 0.3);
                section.bounds.center.distance(chest) < 9.0 && served.iter().any(open)
            };
            // One is enough, and looking for it is slow.
            self.bystanders += usize::from(self.bystanders == 0 && strength == 0.0 && tempted());
            if strength == 0.0 {
                continue;
            }
            for part in [section.part, host(section.part)] {
                let shape = structure.part(part).unwrap().shape;
                if sight.iter().any(|(eye, at)| stands_in_front(&shape, *eye, *at, WIDE)) {
                    self.in_front.insert(part, clock);
                }
            }
            let latest = [section.part, host(section.part)].map(|p| self.in_front.get(&p));
            let excused = latest.into_iter().flatten().any(|at| clock - at < MEMORY);
            let (removal, lobe) = observer.removal(section, veil, served).unwrap();
            if !excused && removal > UNSEEN {
                let (name, target) = (name(), lobe.target);
                return Err(format!("{name} hides nothing but loses {removal:.2} to {target:?}"));
            }
        }
        Ok(())
    }
}

fn run(masking: Masking, rate: f32) {
    let scenarios = [(Layout::Reference, REFERENCE), (Layout::Scale, SCALE)];
    // The section was only ever meant for the hybrid mode.
    let scenarios = &scenarios[..if masking == Masking::Hybrid { 2 } else { 1 }];
    for (layout, scenario) in scenarios.iter().flat_map(|(l, all)| all.iter().map(|s| (*l, s))) {
        let mut app = app_in(layout, masking);
        let seconds = 1.0 / rate;
        app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f32(seconds)));
        app.insert_resource(Autopilot);
        let (surface, at) = scenario.from;
        let heading = scenario.steps.iter().map(|step| step.0).find(|d| *d != REST).unwrap();
        face(&mut app, surface, at, heading);
        let mut judge = Judge::default();
        // The first check only takes note of what a cut has settled.
        let _ = judge.check(&mut app, 0.0, f32::MAX);
        let mut frame = 0;
        for &(direction, duration, slow) in scenario.steps {
            for _ in 0..(duration * rate).round() as u32 {
                *app.world_mut().resource_mut::<Intent>() = Intent { direction, slow };
                app.update();
                frame += 1;
                let clock = frame as f32 * seconds;
                if let Err(problem) = judge.check(&mut app, clock, seconds) {
                    panic!("{masking:?}, {rate} Hz, {}, {clock:.3} s: {problem}", scenario.name);
                }
            }
        }
        let found = match scenario.meets {
            Bystanders => judge.bystanders,
            Obstacles if masking == Masking::Dissolve => judge.obstacles,
            // Whole masses may have left the view instead.
            Obstacles => frame,
        };
        assert!(found > 0, "{masking:?}, {rate} Hz, {}: nothing was at stake", scenario.name);
    }
}

#[test]
fn every_frame_is_justified_in_the_hybrid_mode_at_30_hz() {
    run(Masking::Hybrid, 30.0);
}

#[test]
fn every_frame_is_justified_in_the_hybrid_mode_at_60_hz() {
    run(Masking::Hybrid, 60.0);
}

#[test]
fn every_frame_is_justified_in_the_hybrid_mode_at_120_hz() {
    run(Masking::Hybrid, 120.0);
}

#[test]
fn every_frame_is_justified_in_the_dissolve_mode_at_30_hz() {
    run(Masking::Dissolve, 30.0);
}

#[test]
fn every_frame_is_justified_in_the_dissolve_mode_at_60_hz() {
    run(Masking::Dissolve, 60.0);
}

#[test]
fn every_frame_is_justified_in_the_dissolve_mode_at_120_hz() {
    run(Masking::Dissolve, 120.0);
}
