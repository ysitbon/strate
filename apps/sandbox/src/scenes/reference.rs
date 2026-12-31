//! Views and walks of the P1 district.

use std::f32::consts::FRAC_1_SQRT_2;

use bevy::prelude::*;
use district_demo::FOUNDRY_GROUPS;

use super::scene::Action::{Follow, Place, Together, Turn, Wait, Walk, Zoom};
use super::scene::{Clip, Cut, Scene, Shot, View, shot, walk};
use crate::camera::{Framing, Orbit};

pub const SCENE: Scene = Scene {
    overview: OVERVIEW,
    framings: &[Framing::P1, Framing::Raised],
    cut: Cut { owners: &FOUNDRY_GROUPS, z: -9.6 },
    shots: SHOTS,
    clips: CLIPS,
    walk: &WALK,
};

const OVERVIEW: Orbit =
    Orbit { focus: Vec3::new(1.0, 6.0, 0.0), yaw: 31.0, pitch: 30.0, distance: 190.0 };

/// The four stages share this exact framing.
const FOUNDRY: Orbit =
    Orbit { focus: Vec3::new(-22.0, 22.0, -8.0), yaw: 38.0, pitch: 24.0, distance: 105.0 };
const BLOCK: Orbit =
    Orbit { focus: Vec3::new(24.0, 3.0, 0.0), yaw: 45.0, pitch: 42.0, distance: 120.0 };

const NORTH: Vec2 = Vec2::NEG_Y;
const SOUTH: Vec2 = Vec2::Y;
const EAST: Vec2 = Vec2::X;
const WEST: Vec2 = Vec2::NEG_X;
/// Straight up the screen.
const AWAY: Vec2 = Vec2::NEG_ONE;
/// Straight up, then across the screen, at full speed.
const UP: Vec2 = Vec2::new(-FRAC_1_SQRT_2, -FRAC_1_SQRT_2);
const LEFT: Vec2 = Vec2::new(-FRAC_1_SQRT_2, FRAC_1_SQRT_2);
const RIGHT: Vec2 = Vec2::new(FRAC_1_SQRT_2, -FRAC_1_SQRT_2);

const UNDER_THE_DECK: View = walk("lane/undercroft", 12.0, -20.0, NORTH);

/// Facing left on the screen, with a cornice near the way ahead and nothing hidden.
const BESIDE_A_CORNICE: View = walk("foundry-street/terrace", -27.4, -1.5, Vec2::new(-1.0, 1.0));

const IN_THE_HALL: View = walk("house/hall", 35.0, 18.0, NORTH);

const SHOTS: &[Shot] = &[
    shot("overview", &[], View::Orbit(OVERVIEW)),
    shot("plaza", &[], walk("lower-plaza", 20.0, 20.0, Vec2::NEG_ONE)),
    shot("under-the-bridge", &[], walk("lane/underpass", 3.0, -3.0, NORTH)),
    shot("on-the-bridge", &[], walk("great-bridge", 3.0, -3.0, Vec2::new(0.7, -0.7))),
    shot("three-thresholds", &[], View::Orbit(BLOCK)),
    shot("street-terrace", &[], walk("street/terrace", 22.0, 0.5, NORTH)),
    shot("gallery", &[], walk("gallery", 27.0, 0.0, EAST)),
    shot("toll-hall", &[], IN_THE_HALL),
    shot("courtyard", &[], walk("house/courtyard", 35.5, -5.5, NORTH)),
    shot("porch", &[], walk("porch", 17.5, 11.6, EAST)),
    shot("pump-room", &[], walk("lane/pump-room", 7.5, -10.0, EAST)),
    shot("second-crossing", &[], UNDER_THE_DECK),
    shot("back-stairs", &[], walk("lane/back-stairs", 13.0, -33.0, EAST)),
    shot("east-dock", &[], walk("east-dock", 21.0, -21.0, WEST)),
    shot("quay", &[], walk("quay/overlook", 1.0, 21.5, WEST)),
    shot("west-dock", &[], walk("west-dock", -22.0, 21.0, NORTH)),
    shot("under-the-foundry", &[], walk("foundry-street/upper-flight", -22.0, -9.0, NORTH)),
    shot("nave", &[], walk("upper-nave", -21.0, -21.0, EAST)),
    shot("raised-second-crossing", &[KeyCode::KeyC], UNDER_THE_DECK),
    shot("raised-gallery", &[], walk("gallery", 27.0, 0.0, EAST)),
    shot("raised-foundry", &[], walk("foundry-street/upper-flight", -22.0, -9.0, NORTH)),
    shot("raised-nave", &[], walk("upper-nave", -21.0, -21.0, EAST)),
    // Walls that hide nothing, however the figure faces them.
    shot("facing-lodge", &[KeyCode::KeyC], walk("house/recess", 30.0, 21.0, WEST)),
    shot("facing-sump", &[], walk("lane/sump", 12.0, -27.0, AWAY)),
    shot("leaving-sump", &[], walk("lane/sump", 12.0, -27.0, Vec2::ONE)),
    shot("facing-arcade", &[], walk("house/rear-arcade", 33.0, -12.0, AWAY)),
    shot("facing-court", &[], walk("house/courtyard", 33.0, -3.0, AWAY)),
    shot("facing-workshop", &[], walk("upper-nave", -27.0, -18.0, AWAY)),
    shot("facing-recess", &[], walk("foundry/rebuilt-recess", -30.0, -2.0, WEST)),
    shot("beside-cornice", &[], BESIDE_A_CORNICE),
    shot("tuning", &[KeyCode::KeyC, KeyCode::KeyT], UNDER_THE_DECK),
    shot("view-region", &[KeyCode::KeyT, KeyCode::KeyV], UNDER_THE_DECK),
    shot("view-region-cornice", &[], BESIDE_A_CORNICE),
    shot("view-mask", &[KeyCode::KeyV], UNDER_THE_DECK),
    shot("view-protected", &[KeyCode::KeyV], UNDER_THE_DECK),
    shot("view-candidates", &[KeyCode::KeyV], UNDER_THE_DECK),
    shot("view-targets", &[KeyCode::KeyV], walk("house/courtyard", 33.0, -3.0, AWAY)),
    shot("view-reasons", &[KeyCode::KeyV], IN_THE_HALL),
    shot("view-masses", &[KeyCode::KeyV], IN_THE_HALL),
    shot("view-spaces", &[KeyCode::KeyV], IN_THE_HALL),
    shot("foundry-1", &[KeyCode::KeyV, KeyCode::Digit7], View::Orbit(FOUNDRY)),
    shot("foundry-2", &[KeyCode::Digit8], View::Orbit(FOUNDRY)),
    shot("foundry-3", &[KeyCode::Digit9], View::Orbit(FOUNDRY)),
    shot("foundry-4", &[KeyCode::Digit0], View::Orbit(FOUNDRY)),
    shot("foundry-section", &[KeyCode::F7, KeyCode::F8], View::Orbit(FOUNDRY)),
    shot(
        "closed-stairs",
        &[KeyCode::F7, KeyCode::F8, KeyCode::F6],
        walk("street/terrace", 22.0, 0.5, NORTH),
    ),
    shot("routes", &[KeyCode::F6, KeyCode::F5], View::Orbit(BLOCK)),
    shot("structure", &[KeyCode::F5, KeyCode::F3], View::Orbit(BLOCK)),
];

const CLIPS: &[Clip] = &[
    // All the way in, all the way out, and back to the framing.
    Clip {
        name: "zooming-on-the-plaza",
        actions: &[
            Place("lower-plaza", 24.0, 20.0),
            Wait(0.4),
            Zoom(6.0, 4.0),
            Wait(0.8),
            Zoom(55.0, 5.0),
            Wait(0.8),
            Zoom(0.0, 2.0),
            Wait(0.8),
        ],
    },
    Clip {
        name: "zooming-under-the-gallery",
        actions: &[
            Place("gallery", 30.0, 0.0),
            Zoom(6.0, 1.5),
            Turn(360.0, 8.0),
            Zoom(0.0, 1.5),
            Wait(0.6),
        ],
    },
    Clip {
        name: "zooming-through-the-toll-house",
        actions: &[
            Place("lower-plaza", 24.0, 20.0),
            Together(&[
                Follow(&["lower-plaza", "house/hall", "house/stair-lobby"]),
                Zoom(6.0, 3.0),
            ]),
            Together(&[Follow(&["house/stair-lobby", "house/upper-landing"]), Zoom(15.0, 1.0)]),
            Together(&[
                Follow(&["house/upper-landing", "house/courtyard", "house/rear-arcade"]),
                Zoom(6.0, 1.5),
            ]),
            Zoom(0.0, 1.5),
            Wait(0.6),
        ],
    },
    // All the way around without a step.
    Clip {
        name: "turning-under-the-gallery",
        actions: &[Place("gallery", 30.0, 0.0), Wait(0.4), Turn(360.0, 8.0), Wait(0.8)],
    },
    Clip {
        name: "turning-on-the-great-bridge",
        actions: &[Place("great-bridge", 3.0, -3.0), Wait(0.4), Turn(-360.0, 8.0), Wait(0.8)],
    },
    Clip {
        name: "under-the-bridge",
        actions: &[Place("lane/bend", 3.0, -10.5), Wait(0.4), Walk(SOUTH, 3.0), Wait(0.8)],
    },
    Clip {
        name: "onto-a-hidden-deck",
        actions: &[
            Place("lane/underpass", 3.0, -3.0),
            Wait(1.0),
            Place("great-bridge", 3.0, -3.0),
            Wait(1.0),
            Walk(EAST, 1.5),
        ],
    },
    Clip {
        name: "in-and-out",
        actions: &[
            Place("lane/forecourt", 11.0, 11.0),
            Follow(&["lane/forecourt", "porch", "gallery", "porch", "lane/forecourt"]),
            Wait(0.4),
        ],
    },
    Clip {
        name: "gallery",
        actions: &[
            Place("street/terrace", 22.0, 0.5),
            Follow(&["street/terrace", "gallery", "house/crossing", "house/courtyard"]),
            Wait(0.4),
        ],
    },
    Clip {
        name: "overlapping-structures",
        actions: &[
            Place("lane/undercroft", 12.0, -14.0),
            Follow(&["lane/undercroft", "lane/back-stairs"]),
            Wait(0.4),
        ],
    },
    Clip {
        name: "reversing",
        actions: &[
            Place("lane/underpass", 3.0, -3.0),
            Walk(SOUTH, 0.7),
            Walk(NORTH, 0.7),
            Walk(SOUTH, 0.25),
            Walk(NORTH, 0.25),
            Walk(SOUTH, 0.25),
            Walk(NORTH, 0.7),
            Walk(Vec2::new(-0.6, 0.8), 0.6),
            Walk(Vec2::new(0.6, -0.8), 0.6),
            Wait(0.6),
        ],
    },
    Clip {
        name: "still-at-a-boundary",
        actions: &[
            Place("street/terrace", 23.5, 0.5),
            Wait(1.2),
            Walk(EAST, 0.07),
            Wait(0.8),
            Walk(WEST, 0.07),
            Wait(1.2),
        ],
    },
    Clip {
        // Taps toward the wall at the back, as a person does.
        name: "toward-a-rear-wall",
        actions: &[
            Place("foundry/rebuilt-recess", -29.0, -2.0),
            Walk(WEST, 0.4),
            Wait(0.7),
            Walk(EAST, 0.35),
            Walk(WEST, 0.9),
            Wait(0.7),
            Walk(UP, 0.5),
            Wait(0.5),
        ],
    },
    Clip {
        name: "beside-a-cornice",
        actions: &[
            Place("foundry-street/terrace", -26.2, -2.7),
            Walk(LEFT, 0.35),
            Wait(0.8),
            Walk(RIGHT, 0.2),
            Walk(WEST, 0.7),
            Wait(0.8),
        ],
    },
    Clip {
        name: "foundry-street",
        actions: &[
            Place("foundry-street/upper-flight", -22.0, -5.0),
            Follow(&["foundry-street/upper-flight", "upper-nave"]),
            Wait(0.4),
        ],
    },
    Clip {
        name: "toll-house",
        actions: &[
            Place("lower-plaza", 24.0, 20.0),
            Follow(&[
                "lower-plaza",
                "house/hall",
                "house/stair-lobby",
                "house/upper-landing",
                "house/courtyard",
                "house/rear-arcade",
            ]),
            Wait(0.4),
        ],
    },
    Clip {
        name: "hesitating-at-a-door",
        actions: &[
            Place("house/hall", 36.0, 18.0),
            Wait(0.6),
            Walk(NORTH, 0.9),
            Walk(SOUTH, 0.3),
            Walk(NORTH, 0.3),
            Walk(SOUTH, 0.9),
            Wait(1.2),
        ],
    },
];

/// From the lane, through the porch, the gallery, and the courtyard.
const WALK: [&str; 7] = [
    "lane/foot",
    "lane/forecourt",
    "street/foot",
    "street/terrace",
    "house/crossing",
    "house/courtyard",
    "house/rear-arcade",
];
