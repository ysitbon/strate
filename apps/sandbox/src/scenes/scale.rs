//! Views and walks of the section at human scale.

use std::f32::consts::FRAC_1_SQRT_2;

use bevy::prelude::*;
use district_demo::SCALE_OWNERS;

use super::scene::Action::{Along, Follow, Place, Together, Turn, Wait, Walk, Zoom};
use super::scene::{Clip, Cut, Scene, Shot, View, shot, walk};
use crate::camera::{Framing, Orbit};

pub const SCENE: Scene = Scene {
    overview: OVERVIEW,
    framings: &[Framing::Distant, Framing::Remote, Framing::P1],
    // Through both stairs of the residence and the bay of the works behind its stair.
    cut: Cut { owners: &SCALE_OWNERS, z: -17.0 },
    shots: SHOTS,
    clips: CLIPS,
    walk: &WALK,
};

const OVERVIEW: Orbit =
    Orbit { focus: Vec3::new(-8.0, 8.0, -10.0), yaw: 38.0, pitch: 34.0, distance: 170.0 };
/// From above the canal, along both streets.
const STREETS: Orbit =
    Orbit { focus: Vec3::new(0.0, 9.0, 0.0), yaw: 62.0, pitch: 28.0, distance: 100.0 };
/// Straight at the residence, once the cutaway is on.
const SECTION: Orbit =
    Orbit { focus: Vec3::new(-6.0, 11.0, -17.0), yaw: 8.0, pitch: 12.0, distance: 95.0 };

const NORTH: Vec2 = Vec2::NEG_Y;
const SOUTH: Vec2 = Vec2::Y;
const EAST: Vec2 = Vec2::X;
const WEST: Vec2 = Vec2::NEG_X;
/// Straight up the screen.
const AWAY: Vec2 = Vec2::NEG_ONE;
const UP: Vec2 = Vec2::new(-FRAC_1_SQRT_2, -FRAC_1_SQRT_2);

const SHOTS: &[Shot] = &[
    shot("overview", &[], View::Orbit(OVERVIEW)),
    shot("streets", &[], View::Orbit(STREETS)),
    shot("lower-street", &[], walk("low/street", 9.0, 3.2, WEST)),
    shot("canal-end", &[], walk("low/east", 38.0, 3.5, WEST)),
    shot("kiosk-and-entrance", &[], walk("low/street", 12.6, 2.0, WEST)),
    shot("entrance", &[], walk("low/street", 4.5, 2.4, NORTH)),
    shot("hall", &[], walk("residence/hall", 4.6, -8.0, NORTH)),
    shot("hall-looking-back", &[], walk("residence/hall", 4.6, -10.5, SOUTH)),
    shot("stairs", &[], walk("residence/first/1", 2.2, -17.6, NORTH)),
    shot("half-landing", &[], walk("residence/first/1/half", 3.5, -22.4, NORTH)),
    shot("room", &[], walk("residence/flat/living", -2.6, -4.2, SOUTH)),
    shot("wash-house", &[], walk("residence/wash-house", -4.0, -21.6, NORTH)),
    shot("under-the-viaduct", &[], walk("low/under", -18.0, 3.5, WEST)),
    shot("passage", &[], walk("low/passage", -16.8, -12.0, NORTH)),
    shot("courtyard", &[], walk("court/floor", -3.5, -34.0, NORTH)),
    shot("works-door", &[], walk("works/floor", -25.6, 3.0, WEST)),
    shot("works-hall", &[], walk("works/floor", -30.0, 5.0, WEST)),
    shot("works-stairs", &[], walk("works/stairs/0/half", -37.7, -8.6, NORTH)),
    shot("works-catwalk", &[], walk("works/catwalk", -30.0, 1.4, EAST)),
    shot("upper-street", &[], walk("high/forecourt", -17.0, -18.0, SOUTH)),
    shot("upper-street-north", &[], walk("high/north", -16.4, -34.0, EAST)),
    shot("covered-passage", &[], walk("high/passage", -18.0, -8.0, SOUTH)),
    shot("roof-street", &[], walk("high/south", -4.0, 9.9, EAST)),
    shot("belvedere", &[], walk("high/belvedere", 13.6, 9.2, AWAY)),
    shot("yard", &[], walk("low/yard", 9.6, 10.4, SOUTH)),
    // The same places, from further and then from closer.
    shot("far-lower-street", &[KeyCode::KeyC], walk("low/street", 9.0, 3.2, WEST)),
    shot("far-entrance", &[], walk("low/street", 4.5, 2.4, NORTH)),
    shot("far-works-hall", &[], walk("works/floor", -30.0, 5.0, WEST)),
    shot("far-stairs", &[], walk("residence/first/1", 2.2, -17.6, NORTH)),
    shot("far-courtyard", &[], walk("court/floor", -3.5, -34.0, NORTH)),
    shot("far-upper-street", &[], walk("high/forecourt", -17.0, -18.0, SOUTH)),
    shot("far-belvedere", &[], walk("high/belvedere", 13.6, 9.2, AWAY)),
    shot("near-lower-street", &[KeyCode::KeyC], walk("low/street", 9.0, 3.2, WEST)),
    shot("near-entrance", &[], walk("low/street", 4.5, 2.4, NORTH)),
    shot("near-works-hall", &[], walk("works/floor", -30.0, 5.0, WEST)),
    shot("near-stairs", &[], walk("residence/first/1", 2.2, -17.6, NORTH)),
    shot("near-courtyard", &[], walk("court/floor", -3.5, -34.0, NORTH)),
    shot("near-upper-street", &[], walk("high/forecourt", -17.0, -18.0, SOUTH)),
    shot("near-belvedere", &[], walk("high/belvedere", 13.6, 9.2, AWAY)),
    shot("upper-door-open", &[KeyCode::KeyC], walk("residence/second/5", -11.0, -17.6, WEST)),
    shot("upper-door-closed", &[KeyCode::F6], walk("residence/second/5", -11.0, -17.6, WEST)),
    shot("upper-door-closed-outside", &[], walk("high/forecourt", -17.0, -18.0, EAST)),
    // Both sides of the wall between two flights.
    shot("behind-the-wall", &[], walk("residence/first/1/up", 2.2, -20.0, NORTH)),
    shot("before-the-wall", &[], walk("residence/first/1/on", 4.7, -20.0, SOUTH)),
    shot("works-before-the-wall", &[], walk("works/stairs/0/on", -37.7, -2.5, SOUTH)),
    // The gallery stands above the way to the stairs.
    shot("hall-to-the-stairs", &[], walk("residence/hall", 4.6, -10.6, NORTH)),
    // Places where a wall is close, to compare from one distance to the next.
    shot("behind-a-wall", &[], walk("residence/hall", 4.6, -3.0, NORTH)),
    shot("beside-a-wall", &[], walk("low/street", -6.0, 0.5, WEST)),
    shot("corridor", &[], walk("residence/corridor", 0.0, -14.9, WEST)),
    shot("corner-of-a-room", &[], walk("residence/flat/living", -7.6, -7.2, WEST)),
    shot("doorway", &[], walk("residence/flat/hall", -2.6, -12.6, NORTH)),
    shot("half-landing-of-the-works", &[], walk("works/stairs/1/half", -37.7, -8.6, NORTH)),
    shot("works-upper-exit", &[], walk("works/stairs/1/on", -37.7, -3.3, SOUTH)),
    shot("alley", &[], walk("low/passage", -16.5, -5.0, NORTH)),
    shot("section", &[KeyCode::F6, KeyCode::F7, KeyCode::F8], View::Orbit(SECTION)),
];

const CLIPS: &[Clip] = &[
    // Reported by the project owner during the review of P1.6.2.
    Clip {
        name: "passing-the-houses",
        actions: &[
            Place("low/east", 38.5, 4.0),
            Wait(0.4),
            Along(&[[34.2, 4.0]]),
            Wait(0.8),
            Along(&[[38.5, 4.0]]),
            Wait(0.8),
            Along(&[[34.2, 4.0], [36.2, 4.0], [34.2, 4.0]]),
            Wait(0.5),
        ],
    },
    Clip {
        name: "at-the-shop-door",
        actions: &[
            Place("infill/shop", 18.2, -3.0),
            Wait(0.5),
            Along(&[[17.2, -0.9]]),
            Wait(0.8),
            Along(&[[19.2, -1.0]]),
            Wait(0.8),
        ],
    },
    Clip {
        name: "hesitating-at-the-stairs",
        actions: &[
            Place("residence/corridor", 3.4, -15.4),
            Wait(0.6),
            Along(&[[3.0, -17.2], [3.4, -15.9], [2.6, -17.2], [3.4, -16.2], [3.0, -17.2]]),
            Wait(0.6),
            Along(&[[3.4, -16.3], [3.2, -16.8], [3.4, -16.3], [3.2, -16.8]]),
            Wait(0.8),
        ],
    },
    Clip {
        name: "stopping-at-the-turn",
        actions: &[
            Place("residence/first/0/up", 2.1, -20.6),
            Along(&[[2.1, -22.5]]),
            Wait(1.4),
            Along(&[[4.8, -22.5]]),
            Wait(1.4),
            Along(&[[4.8, -20.8], [4.8, -22.4], [2.1, -22.4]]),
            Wait(1.0),
            Along(&[[4.8, -22.4], [4.8, -20.8]]),
            Wait(0.8),
        ],
    },
    Clip {
        name: "on-the-upper-flight",
        actions: &[
            Place("residence/first/1/half", 2.1, -22.4),
            Along(&[[4.7, -22.4], [4.7, -20.8]]),
            Wait(1.2),
            Along(&[[4.7, -17.6]]),
            Wait(1.0),
            Along(&[[4.7, -20.8]]),
            Wait(1.2),
        ],
    },
    Clip {
        name: "in-the-works",
        actions: &[
            Place("low/under", -18.0, 3.0),
            Wait(0.4),
            Along(&[[-22.7, 3.0], [-25.7, -5.2]]),
            Wait(1.0),
            Along(&[[-27.0, 3.0]]),
            Wait(0.8),
        ],
    },
    // From the works to the passage, then back and forth between the viaduct and the street.
    Clip {
        name: "under-the-viaduct",
        actions: &[
            Place("works/floor", -25.6, 3.0),
            Wait(0.5),
            Along(&[[-22.7, 3.0], [-19.6, 1.6]]),
            Wait(0.8),
            Along(&[[-16.8, 1.2], [-16.8, -6.0]]),
            Wait(0.6),
            Along(&[[-16.8, 1.6], [-12.4, 2.6]]),
            Wait(1.0),
            Along(&[[-16.0, 2.0]]),
            Wait(1.0),
            Along(&[[-12.4, 2.6], [-10.0, 3.4]]),
            Wait(1.2),
        ],
    },
    Clip {
        name: "from-the-street",
        actions: &[Place("low/street", 4.0, 3.4), Wait(0.4), Along(&[[-10.0, 3.4]]), Wait(1.2)],
    },
    // The interiors, the stairs and the terrace of the fourth review.
    // A stair does not follow whoever uses it.
    Clip {
        name: "along-the-first-stair-and-back",
        actions: &[
            Place("residence/first/2", 3.4, -17.4),
            Wait(0.5),
            Along(&[[2.2, -17.6], [2.2, -22.5], [4.7, -22.5], [4.7, -20.6]]),
            Wait(0.4),
            Along(&[[4.7, -22.5], [2.2, -22.5], [2.2, -17.6], [4.7, -17.6]]),
            Along(&[[4.7, -22.5], [2.2, -22.5], [2.2, -17.6], [3.4, -15.4]]),
            Wait(0.6),
        ],
    },
    Clip {
        name: "along-the-stairs-of-the-works-and-back",
        actions: &[
            Place("works/aisle", -38.0, 4.6),
            Wait(0.4),
            Along(&[[-40.2, 1.2], [-40.2, -7.8], [-37.7, -7.8], [-37.7, 1.3], [-40.2, 1.3]]),
            Along(&[[-40.2, -3.0], [-40.2, 1.3], [-37.7, 1.3], [-37.7, -7.8], [-40.2, -7.8]]),
            Along(&[[-40.2, 1.2]]),
            Wait(0.4),
        ],
    },
    // All the way around, one way and back, without a step.
    Clip {
        name: "turning-in-the-street",
        actions: &[Place("low/street", -11.0, 3.0), Wait(0.4), Turn(360.0, 8.0), Wait(0.8)],
    },
    Clip {
        name: "turning-on-the-stairs-of-the-works",
        actions: &[
            Place("works/stairs/0/on", -37.7, -2.66),
            Wait(0.4),
            Turn(360.0, 8.0),
            Wait(0.8),
            Place("works/stairs/1/on", -37.7, -3.29),
            Wait(0.4),
            Turn(-360.0, 8.0),
            Wait(0.8),
        ],
    },
    Clip {
        name: "turning-in-the-residence",
        actions: &[
            Place("residence/corridor", 3.4, -15.4),
            Wait(0.4),
            Turn(360.0, 8.0),
            Wait(0.8),
            Place("residence/first/0/up", 2.1, -20.0),
            Wait(0.4),
            Turn(-360.0, 8.0),
            Wait(0.8),
        ],
    },
    Clip {
        name: "turning-in-the-nave",
        actions: &[Place("works/floor", -27.0, 1.0), Wait(0.4), Turn(360.0, 8.0), Wait(0.8)],
    },
    // All the way in, all the way out, and back to the framing.
    Clip {
        name: "zooming-in-the-street",
        actions: &[
            Place("low/street", 4.0, 3.4),
            Wait(0.4),
            Zoom(6.0, 5.0),
            Wait(1.0),
            Zoom(55.0, 6.0),
            Wait(1.0),
            Zoom(0.0, 2.5),
            Wait(1.0),
        ],
    },
    // Each change comes before the one before it is over.
    Clip {
        name: "zooming-back-and-forth",
        actions: &[
            Place("low/street", -11.0, 3.0),
            Wait(0.4),
            Zoom(10.0, 0.4),
            Zoom(30.0, 0.3),
            Zoom(8.0, 0.4),
            Zoom(20.0, 0.2),
            Zoom(6.0, 0.5),
            Zoom(0.0, 0.5),
            Wait(1.0),
        ],
    },
    Clip {
        name: "zooming-then-turning",
        actions: &[
            Place("low/street", -11.0, 3.0),
            Zoom(6.0, 1.5),
            Turn(360.0, 8.0),
            Place("residence/corridor", 3.4, -15.4),
            Wait(0.6),
            Turn(-360.0, 8.0),
            Place("works/floor", -27.0, 1.0),
            Wait(0.6),
            Turn(360.0, 8.0),
            Zoom(0.0, 1.5),
            Wait(0.6),
        ],
    },
    // Into a building, up close, and out again.
    Clip {
        name: "zooming-into-the-residence",
        actions: &[
            Place("low/street", 9.0, 3.2),
            Wait(0.4),
            Together(&[
                Follow(&["low/street", "residence/porch", "residence/hall"]),
                Zoom(6.0, 3.0),
            ]),
            Wait(0.8),
            Follow(&["residence/hall", "residence/porch", "low/street"]),
            Together(&[Along(&[[-10.0, 3.4]]), Zoom(0.0, 2.0)]),
            Wait(0.6),
        ],
    },
    Clip {
        name: "zooming-on-the-stairs-of-the-works",
        actions: &[
            Place("works/aisle", -40.2, 1.2),
            Together(&[Along(&[[-40.2, -7.8], [-37.7, -7.8], [-37.7, -2.66]]), Zoom(6.0, 4.0)]),
            Wait(0.8),
            Together(&[
                Along(&[[-37.7, 1.3], [-40.2, 1.3], [-40.2, -7.8], [-37.7, -7.8]]),
                Zoom(20.0, 3.0),
            ]),
            Together(&[Along(&[[-37.7, -3.29]]), Zoom(6.0, 2.0)]),
            Wait(0.8),
            Zoom(0.0, 2.0),
            Wait(0.8),
        ],
    },
    // Out of the nave and under the viaduct, all at once.
    Clip {
        name: "zooming-while-walking-and-turning",
        actions: &[
            Place("works/floor", -25.6, 3.0),
            Wait(0.4),
            Together(&[
                Along(&[[-22.7, 3.0], [-19.6, 1.6], [-16.8, 1.2], [-12.4, 2.6], [-2.0, 3.4]]),
                Zoom(7.0, 3.0),
                Turn(180.0, 6.0),
            ]),
            Together(&[Along(&[[-10.0, 3.4]]), Zoom(0.0, 2.0), Turn(-180.0, 3.0)]),
            Wait(0.6),
        ],
    },
    Clip {
        name: "zooming-on-the-catwalk",
        actions: &[
            Place("works/catwalk", -30.0, 1.4),
            Zoom(6.0, 1.5),
            Turn(360.0, 6.0),
            Walk(EAST, 1.5),
            Walk(WEST, 1.5),
            Zoom(0.0, 1.5),
            Wait(0.6),
        ],
    },
    // Stops where the wall between two flights is behind the figure, 6.7 and 14.8 m up.
    Clip {
        name: "past-the-wall-of-the-works",
        actions: &[
            Place("works/aisle", -40.2, 1.2),
            Wait(0.4),
            Along(&[[-40.2, -7.8], [-37.7, -7.8], [-37.7, -2.66]]),
            Wait(0.8),
            Along(&[[-37.7, 1.3], [-40.2, 1.3], [-40.2, -7.8], [-37.7, -7.8], [-37.7, -3.29]]),
            Wait(0.8),
            Along(&[[-37.7, 1.3], [-37.7, -7.8], [-40.2, -7.8], [-40.2, 1.3], [-37.7, 1.3]]),
            Along(&[[-37.7, -7.8], [-40.2, -7.8], [-40.2, 1.2]]),
            Wait(0.4),
        ],
    },
    // The same in the residence, 2.3 m up, then one storey higher and back down.
    Clip {
        name: "past-the-wall-of-the-residence",
        actions: &[
            Place("residence/first/0", 2.2, -17.6),
            Wait(0.4),
            Along(&[[2.2, -22.5], [4.7, -22.5], [4.7, -20.4]]),
            Wait(0.8),
            Along(&[[4.7, -17.6], [2.2, -17.6], [2.2, -22.5], [4.7, -22.5], [4.7, -20.4]]),
            Wait(0.8),
            Along(&[[4.7, -22.5], [2.2, -22.5], [2.2, -17.6], [4.7, -17.6]]),
            Along(&[[4.7, -22.5], [2.2, -22.5], [2.2, -17.6]]),
            Wait(0.4),
        ],
    },
    Clip {
        name: "up-the-second-stair",
        actions: &[
            Place("residence/second/4", -10.4, -17.4),
            Wait(0.5),
            Along(&[[-12.3, -18.4]]),
            Wait(1.0),
            Along(&[[-12.4, -22.4]]),
            Wait(1.0),
            Along(&[[-12.3, -18.4]]),
            Wait(1.0),
            Along(&[[-12.4, -22.4]]),
            Wait(0.6),
        ],
    },
    Clip {
        name: "around-the-wash-house",
        actions: &[
            Place("residence/first/2/half", 4.7, -22.4),
            Wait(0.4),
            Along(&[[4.7, -17.6], [2.4, -17.7]]),
            Wait(1.2),
            Along(&[[-7.0, -17.6]]),
            Wait(0.8),
            Along(&[[2.4, -17.7]]),
            Wait(1.0),
        ],
    },
    Clip {
        name: "from-the-hall-to-the-stairs",
        actions: &[
            Place("residence/hall", 4.6, -4.0),
            Wait(0.4),
            Along(&[[4.2, -8.0]]),
            Wait(1.2),
            Along(&[[3.8, -14.8]]),
            Wait(1.0),
            Along(&[[3.0, -17.2]]),
            Wait(1.2),
            Along(&[[3.8, -14.8], [4.2, -8.0]]),
            Wait(1.0),
        ],
    },
    Clip {
        name: "along-the-terrace",
        actions: &[
            Place("court/terrace", -12.0, -25.6),
            Wait(0.4),
            Along(&[[-4.6, -25.4]]),
            Wait(1.2),
            Along(&[[-3.4, -29.0]]),
            Wait(0.8),
            Along(&[[-4.6, -25.4], [-0.6, -25.4], [-0.6, -21.0]]),
            Wait(0.8),
            Along(&[[-0.6, -25.4], [-4.6, -25.4]]),
            Wait(1.0),
        ],
    },
    Clip {
        name: "entering-the-building",
        actions: &[
            Place("low/street", 11.0, 3.0),
            Follow(&["low/street", "residence/porch", "residence/hall"]),
            Wait(0.5),
        ],
    },
    Clip {
        name: "climbing-the-stairs",
        actions: &[
            Place("residence/first/0", 2.2, -17.6),
            Follow(&[
                "residence/first/0",
                "residence/first/0/half",
                "residence/first/1",
                "residence/first/1/half",
                "residence/first/2",
            ]),
            Wait(0.4),
        ],
    },
    Clip {
        name: "down-and-back-up",
        actions: &[
            Place("residence/first/2", 5.4, -18.4),
            Follow(&["residence/first/2", "residence/first/1/half"]),
            Walk(NORTH, 0.5),
            Wait(0.8),
            Follow(&["residence/first/1/half", "residence/first/1"]),
            Wait(0.8),
            Follow(&["residence/first/1", "residence/first/1/half"]),
            Wait(0.8),
        ],
    },
    // Against the outer walls of the stairwell, then against the wall between the flights.
    Clip {
        name: "climbing-along-the-walls",
        actions: &[
            Place("residence/first/0", 1.4, -17.0),
            Along(&[[1.4, -23.2], [5.5, -23.2], [5.5, -16.9], [1.4, -16.9]]),
            Along(&[[1.4, -23.2], [5.5, -23.2], [5.5, -16.9]]),
            Wait(0.4),
        ],
    },
    Clip {
        name: "climbing-along-the-spine",
        actions: &[
            Place("residence/first/0", 2.9, -17.0),
            Along(&[[2.9, -21.8], [4.0, -21.8], [4.0, -18.3], [2.9, -18.3]]),
            Along(&[[2.9, -21.8], [4.0, -21.8], [4.0, -18.3]]),
            Wait(0.4),
        ],
    },
    Clip {
        name: "coming-down-along-the-walls",
        actions: &[
            Place("residence/first/2", 5.5, -17.0),
            Along(&[[5.5, -23.2], [1.4, -23.2], [1.4, -16.9], [5.5, -16.9]]),
            Along(&[[5.5, -23.2], [1.4, -23.2], [1.4, -16.9]]),
            Wait(0.4),
        ],
    },
    Clip {
        name: "crossing-the-interior",
        actions: &[
            Place("residence/first/3", 2.2, -17.6),
            Follow(&["residence/first/3", "residence/wash-house", "residence/second/3"]),
            Wait(0.4),
        ],
    },
    Clip {
        name: "reaching-the-upper-street",
        actions: &[
            Place("residence/second/4", -10.0, -17.6),
            Follow(&["residence/second/4", "residence/second/5", "high/forecourt", "high/passage"]),
            Wait(0.4),
        ],
    },
    Clip {
        name: "along-the-upper-street",
        actions: &[
            Place("high/passage", -18.0, -8.0),
            Follow(&["high/passage", "high/crossing", "high/south", "high/belvedere"]),
            Wait(0.6),
        ],
    },
    Clip {
        name: "through-the-works",
        actions: &[
            Place("low/under", -18.0, 3.5),
            Follow(&["low/under", "works/floor", "works/aisle", "works/stairs/0/half"]),
            Wait(0.4),
        ],
    },
    Clip {
        name: "hesitating-in-the-hall",
        actions: &[
            Place("residence/hall", 4.6, -10.0),
            Wait(0.6),
            Walk(NORTH, 1.1),
            Walk(SOUTH, 0.3),
            Walk(NORTH, 0.3),
            Walk(SOUTH, 0.9),
            Walk(UP, 0.5),
            Wait(1.0),
        ],
    },
    // Along the walls between rooms, to compare the policies of `partitions`.
    Clip {
        name: "on-both-sides-of-the-corridor",
        actions: &[
            Place("residence/corridor", 7.4, -15.7),
            Wait(0.6),
            Along(&[[-1.0, -15.7]]),
            Wait(0.5),
            Along(&[[-1.0, -14.1], [7.4, -14.1]]),
            Wait(0.8),
        ],
    },
    Clip {
        name: "in-and-out-of-the-flat",
        actions: &[
            Place("residence/gallery", 1.0, -14.9),
            Wait(0.5),
            Along(&[[-2.6, -14.9], [-2.6, -10.5]]),
            Wait(0.7),
            Along(&[[-5.2, -9.0], [-2.6, -9.0], [-2.6, -4.0]]),
            Wait(0.7),
            Along(&[[-2.6, -14.9], [1.0, -14.9]]),
            Wait(0.5),
        ],
    },
    Clip {
        name: "from-the-hall-around-the-corner",
        actions: &[
            Place("residence/hall", 6.8, -4.0),
            Wait(0.5),
            Along(&[[4.6, -12.8], [4.0, -14.9], [-0.6, -14.9], [-0.6, -21.0]]),
            Wait(0.7),
            Along(&[[-0.6, -14.9], [4.0, -14.9], [2.1, -17.4]]),
            Wait(0.8),
        ],
    },
    // The seven places reported once every cut shared one height, and the ways between them.
    Clip {
        name: "from-the-door-to-the-rear-room",
        actions: &[
            Place("residence/door", 4.45, -2.1),
            Wait(1.0),
            Along(&[[4.2, -8.0], [3.6, -14.6], [0.98, -15.08]]),
            Wait(1.0),
            Along(&[[-0.6, -15.4], [-0.97, -21.05]]),
            Wait(1.0),
            Along(&[[-0.6, -15.4], [0.98, -15.08], [2.1, -17.0], [2.1, -21.0]]),
            Wait(0.8),
        ],
    },
    Clip {
        name: "from-the-kiosk-to-the-works",
        actions: &[
            Place("low/east", 20.83, 2.47),
            Wait(1.0),
            Along(&[[9.0, 3.0], [-18.0, 3.0], [-22.4, 3.0], [-27.1, 1.7]]),
            Wait(1.0),
        ],
    },
    Clip {
        name: "up-the-stairs-of-the-works",
        actions: &[
            Place("works/stairs/0/up", -40.2, -0.4),
            Wait(0.6),
            Along(&[[-40.2, -7.8], [-37.7, -7.8], [-38.15, -0.8]]),
            Wait(1.0),
            Along(&[[-38.15, 1.4], [-40.2, 1.4], [-40.2, -4.0]]),
            Wait(0.8),
        ],
    },
    Clip {
        name: "through-the-high-passage",
        actions: &[
            Place("high/forecourt", -18.0, -17.0),
            Wait(0.6),
            Along(&[[-18.9, -5.97]]),
            Wait(1.0),
            Along(&[[-16.0, -5.97], [-16.0, -10.0], [-18.0, -2.0]]),
            Wait(0.8),
        ],
    },
    // Up to a facade that is cut, along it, and away: its height must not follow the figure.
    Clip {
        name: "up-to-a-facade-and-back",
        actions: &[
            Place("low/street", -10.0, 3.0),
            Wait(0.6),
            Along(&[[-10.0, 6.6]]),
            Wait(0.5),
            Along(&[[-10.0, 3.0], [-10.0, 6.6], [-7.5, 6.6], [-10.0, 3.0]]),
            Wait(0.6),
        ],
    },
];

/// From the lower street to the upper one, through the building.
const WALK: [&str; 9] = [
    "low/narrow",
    "low/street",
    "residence/hall",
    "residence/first/1",
    "residence/first/3",
    "residence/second/3",
    "residence/second/5",
    "high/passage",
    "high/belvedere",
];
