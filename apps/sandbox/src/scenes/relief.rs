//! Views and walks of the streets on relief.

use std::f32::consts::FRAC_1_SQRT_2;

use bevy::prelude::*;
use district_demo::RELIEF_OWNERS;

use super::scene::Action::{Follow, Place, Turn, Wait, Zoom};
use super::scene::{Clip, Cut, Scene, Shot, View, shot, walk};
use crate::camera::{Framing, Orbit};

pub const SCENE: Scene = Scene {
    overview: OVERVIEW,
    framings: &[Framing::Distant, Framing::Remote, Framing::P1],
    // Through the lane, the Sink, and the court.
    cut: Cut { owners: &RELIEF_OWNERS, z: -86.0 },
    shots: SHOTS,
    clips: CLIPS,
    walk: &WALK,
};

/// From above the hill, with the whole loop around the Sink.
const OVERVIEW: Orbit =
    Orbit { focus: Vec3::new(-21.0, -4.0, -88.0), yaw: 200.0, pitch: 58.0, distance: 110.0 };
/// From the east, over the crossing and along the lane.
const ALONG_THE_LANE: Orbit =
    Orbit { focus: Vec3::new(-20.0, -5.0, -82.0), yaw: 70.0, pitch: 62.0, distance: 58.0 };
const INTO_THE_SINK: Orbit =
    Orbit { focus: Vec3::new(-20.0, -10.0, -88.0), yaw: 70.0, pitch: 58.0, distance: 60.0 };

const NORTH: Vec2 = Vec2::NEG_Y;
const SOUTH: Vec2 = Vec2::Y;
const EAST: Vec2 = Vec2::X;
const WEST: Vec2 = Vec2::NEG_X;
const DOWN: Vec2 = Vec2::new(-FRAC_1_SQRT_2, FRAC_1_SQRT_2);

const SHOTS: &[Shot] = &[
    shot("overview", &[], View::Orbit(OVERVIEW)),
    shot("along-the-lane", &[], View::Orbit(ALONG_THE_LANE)),
    shot("into-the-sink", &[], View::Orbit(INTO_THE_SINK)),
    shot("arch-street", &[], walk("street/arch", -7.0, -56.0, NORTH)),
    shot("corner", &[], walk("street/squeeze/a", -7.4, -68.0, NORTH)),
    shot("street-bend", &[], walk("street/bend", -8.4, -79.0, WEST)),
    shot("lower-lane", &[], walk("lane/narrow", -14.6, -81.2, WEST)),
    shot("under-the-viaduct", &[], walk("lane/narrow", -19.6, -81.2, WEST)),
    shot("gully", &[], walk("lane/gully", -28.2, -81.2, WEST)),
    shot("passage-mouth", &[], walk("passage/mouth", -37.6, -81.4, WEST)),
    shot("covered-passage", &[], walk("passage/south", -38.9, -86.5, NORTH)),
    shot("niche", &[], walk("passage/niche", -37.0, -93.8, EAST)),
    shot("passage-lip", &[], walk("passage/lip", -37.0, -99.6, EAST)),
    shot("terraced-court", &[], walk("court/lower", -29.6, -102.6, EAST)),
    shot("upper-court", &[], walk("court/middle", -20.6, -100.0, EAST)),
    shot("lookout", &[], walk("court/lookout", -16.0, -96.0, DOWN)),
    shot("mill-gate", &[], walk("mill/gate", -12.4, -106.2, EAST)),
    shot("mill-stairs", &[], walk("mill/turn", -2.2, -106.2, SOUTH)),
    shot("mill-roof", &[], walk("roof/north", -10.0, -98.4, SOUTH)),
    shot("roof-crossing", &[], walk("roof/crossing", -11.2, -86.0, WEST)),
    shot("above-the-lane", &[], walk("roof/crossing", -12.0, -81.4, WEST)),
    shot("south-roof", &[], walk("roof/south", -12.2, -74.0, SOUTH)),
    shot("service-stair", &[], walk("service/second", -15.8, -65.4, WEST)),
    shot("service-landing", &[], walk("service/landing", -19.2, -71.6, NORTH)),
    shot("alley", &[], walk("service/alley", -13.4, -73.4, EAST)),
    shot("conduit", &[], walk("conduit/long", -31.6, -76.8, EAST)),
    shot("gate-open", &[], walk("conduit/short", -25.0, -76.8, EAST)),
    shot("gate-closed", &[KeyCode::F6], walk("conduit/short", -25.0, -76.8, EAST)),
    shot("gate-closed-above", &[], walk("conduit/head", -19.6, -76.6, WEST)),
    shot("section", &[KeyCode::F6, KeyCode::F7], View::Orbit(OVERVIEW)),
];

const LOOP: &[&str] = &[
    "street/bend",
    "lane/gully",
    "passage/mouth",
    "passage/niche",
    "passage/lip",
    "court/lower",
    "court/stair",
    "court/upper",
    "mill/gate",
    "mill/turn",
    "roof/north",
    "roof/crossing",
    "roof/south",
    "service/landing",
    "street/rest",
    "street/bend",
];
const BACK: &[&str] = &[
    "street/bend",
    "street/rest",
    "service/landing",
    "roof/south",
    "roof/crossing",
    "roof/north",
    "mill/turn",
    "mill/gate",
    "court/upper",
    "court/ramp",
    "court/lower",
    "passage/lip",
    "passage/niche",
    "passage/mouth",
    "lane/gully",
    "street/bend",
];

const CLIPS: &[Clip] = &[
    Clip {
        name: "the-loop",
        actions: &[Place("street/bend", -8.4, -78.6), Wait(0.8), Follow(LOOP), Wait(1.0)],
    },
    Clip {
        name: "the-loop-backward",
        actions: &[Place("street/bend", -8.4, -78.6), Wait(0.8), Follow(BACK), Wait(1.0)],
    },
    Clip {
        name: "around-the-crossing",
        actions: &[
            Place("roof/crossing", -11.4, -84.0),
            Wait(1.0),
            Turn(360.0, 12.0),
            Wait(0.5),
            Zoom(26.0, 2.0),
            Wait(3.0),
            Zoom(55.0, 3.0),
            Wait(4.0),
        ],
    },
    Clip {
        name: "the-shortcut",
        actions: &[
            Place("passage/mouth", -37.6, -81.4),
            Wait(0.6),
            Follow(&["passage/mouth", "conduit/long", "service/landing", "street/bend"]),
            Wait(0.8),
        ],
    },
];

const WALK: [&str; 7] = [
    "street/bend",
    "passage/mouth",
    "court/lower",
    "mill/turn",
    "roof/south",
    "service/landing",
    "street/bend",
];
