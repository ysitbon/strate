//! What may stand in a doorway of 1.20 m, with the answers expected for each.

use glam::DVec2;

use crate::scene::{Blocker, corner, cuboid, leaning, post};

pub struct Case {
    pub name: &'static str,
    pub blockers: Vec<Blocker>,
    /// Widest free stretch on the south side and on the north side.
    pub width: [f64; 2],
    /// Where a body that walks straight on can get through, as `(x, passes)`.
    pub lanes: Vec<(f32, bool)>,
}

fn case(
    name: &'static str,
    blockers: Vec<Blocker>,
    width: impl Into<Width>,
    lanes: &[(f32, bool)],
) -> Case {
    Case { name, blockers, width: width.into().0, lanes: lanes.to_vec() }
}

struct Width([f64; 2]);

impl From<f64> for Width {
    fn from(both: f64) -> Self {
        Self([both; 2])
    }
}

impl From<[f64; 2]> for Width {
    fn from(sides: [f64; 2]) -> Self {
        Self(sides)
    }
}

/// Both jambs lined so that `width` is left in the middle.
pub fn lined(width: f64) -> Vec<Blocker> {
    let side = |x: [f64; 2]| cuboid(x, [-0.1, 0.1], [0.0, 2.6]);
    vec![side([-0.6, -width * 0.5]), side([width * 0.5, 0.6])]
}

const SHUT: [(f32, bool); 3] = [(0.0, false), (-0.3, false), (0.3, false)];
const OPEN: [(f32, bool); 3] = [(0.0, true), (-0.2, true), (0.2, true)];

/// The body needs 0.70 m. Every number below follows from the dimensions beside it.
pub fn cases() -> Vec<Case> {
    let bar = |y: [f64; 2]| cuboid([-0.6, 0.6], [-0.02, 0.02], y);
    vec![
        case("nothing", vec![], 1.2, &OPEN),
        case("a centered post of 1 mm", vec![post(0.0, 0.001)], 0.5995, &SHUT),
        case("a centered post of 5 mm", vec![post(0.0, 0.005)], 0.5975, &SHUT),
        case("a centered post of 10 mm", vec![post(0.0, 0.010)], 0.595, &SHUT),
        case("a centered post of 11 mm", vec![post(0.0, 0.011)], 0.5945, &SHUT),
        case("a post of 5 mm against the jamb", vec![post(-0.5975, 0.005)], 1.195, &OPEN),
        // 0.0975 m on one side, 1.0975 m on the other.
        case(
            "a post of 5 mm near the jamb",
            vec![post(-0.5, 0.005)],
            1.0975,
            &[(0.1, true), (0.25, true)],
        ),
        // The axis moves by 0.1 m per meter: from -0.065 at the step to 0.08 at the head.
        case(
            "a leaning post of 5 mm",
            vec![leaning(-0.1, 0.16, 0.005)],
            0.6 - 0.065 - 0.0025 * 1.01_f64.sqrt(),
            &SHUT,
        ),
        case(
            "two posts of 5 mm with a gap too narrow",
            vec![post(-0.2, 0.005), post(0.2, 0.005)],
            0.3975,
            &[(0.0, false), (-0.4, false), (0.4, false)],
        ),
        case(
            "two posts of 5 mm with room between them",
            vec![post(-0.45, 0.005), post(0.3, 0.005)],
            0.745,
            &[(-0.075, true), (-0.15, true), (0.0, true)],
        ),
        case(
            "posts that overlap along the threshold",
            vec![
                cuboid([-0.05, 0.02], [-0.06, -0.055], [0.0, 2.6]),
                cuboid([-0.01, 0.06], [0.055, 0.06], [0.0, 2.6]),
            ],
            0.55,
            &SHUT,
        ),
        // The assessment of the south side ends 0.24 m north of the middle of the wall. It sees
        // the last 3 mm of the corner, 6 mm wide. The north side sees 0.203 m of it.
        case(
            "the corner of a crate",
            vec![corner(DVec2::new(0.0, 0.237))],
            [0.597, 0.397],
            &[(0.0, false), (-0.25, false), (0.25, false)],
        ),
        case(
            "a thick wall that covers 5 mm of the opening",
            vec![cuboid([0.595, 1.5], [-0.3, 0.3], [0.0, 2.6])],
            1.195,
            &OPEN,
        ),
        case("a curb below the step", vec![bar([0.0, 0.34])], 1.2, &OPEN),
        case(
            "a thin post below the step",
            vec![cuboid([-0.0025, 0.0025], [-0.0025, 0.0025], [0.0, 0.34])],
            1.2,
            &OPEN,
        ),
        case("a bar over the head", vec![bar([1.81, 1.85])], 1.2, &OPEN),
        case(
            "a thin bar at the waist",
            vec![cuboid([-0.6, 0.6], [-0.001, 0.001], [1.0, 1.002])],
            0.0,
            &SHUT,
        ),
        case("1 cm narrower than the body", lined(0.69), 0.69, &[(0.0, false)]),
        case("as wide as the body", lined(0.70), 0.70, &[(0.0, true)]),
        case("1 cm wider than the body", lined(0.71), 0.71, &[(0.0, true)]),
    ]
}
