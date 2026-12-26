//! Areas are measured, not counted in cells, and every kind of area keeps its own meaning.

mod common;

use common::{part, rect, turned};
use glam::{Quat, Vec3};
use strate_core::contract::{Account, Envelope, Purpose, Reserve, Tier, account, measure};
use strate_core::structure::{Part, Role, Structure};
use strate_core::surface::{Surface, WalkPlan};

/// Areas here stay below 200 m², where one step of an `f32` is 1.5e-5. A few dozen
/// cuts add up to less than this.
const ROUNDING: f32 = 1e-3;

/// A house of 12 x 10 m with outer walls of 40 cm, moved as a whole by `at`.
struct House {
    envelope: Envelope,
    rooms: Vec<Reserve>,
    parts: Vec<Part>,
    walks: WalkPlan,
}

fn house(at: f32) -> House {
    let wide = |span: [f32; 2]| [span[0] + at, span[1] + at];
    let wall = |name: &str, x, z| part(name, Role::Wall, wide(x), wide(z), [0.0, 3.0]);
    let room = |name: &str, purpose, x, z| Reserve {
        name: name.into(),
        owner: Some("house".into()),
        purpose,
        outline: rect(wide(x), wide(z)),
        base: 0.0,
        height: 3.0,
        admits: vec![],
    };
    let mut walks = WalkPlan::default();
    walks.add(Surface::flat("hall", rect(wide([0.4, 5.0]), wide([5.0, 9.6])), 0.0));
    House {
        envelope: Envelope {
            name: "house".into(),
            tiers: vec![Tier {
                outline: rect(wide([0.0, 12.0]), wide([0.0, 10.0])),
                base: -0.4,
                top: 3.4,
            }],
        },
        rooms: vec![
            room("north", Purpose::Interior, [0.4, 11.6], [0.4, 4.6]),
            room("south", Purpose::Interior, [7.4, 11.6], [5.0, 9.6]),
            room("duct", Purpose::Shaft, [5.4, 7.0], [5.0, 7.0]),
            room("light", Purpose::Void, [5.4, 7.0], [7.4, 9.6]),
        ],
        parts: vec![
            wall("west", [0.0, 0.4], [0.0, 10.0]),
            wall("east", [11.6, 12.0], [0.0, 10.0]),
            wall("back", [0.4, 11.6], [0.0, 0.4]),
            wall("front", [0.4, 11.6], [9.6, 10.0]),
            wall("middle", [0.4, 11.6], [4.6, 5.0]),
        ],
        walks,
    }
}

impl House {
    fn account(&self) -> Account {
        let structure = Structure::new(self.parts.clone()).unwrap();
        let map = self.walks.clone().build().unwrap();
        account(&self.envelope, (0.0, 3.4), 1.2, &structure, &map, &self.rooms)
    }

    fn usable(&self) -> f32 {
        let structure = Structure::new(self.parts.clone()).unwrap();
        let interiors = self.rooms.iter().filter(|r| r.purpose == Purpose::Interior);
        interiors.map(|r| measure(&structure, r).usable).sum()
    }
}

fn close(a: f32, b: f32) -> bool {
    (a - b).abs() < ROUNDING
}

/// Cells of 25 cm made these walls half a meter thick, and moved 4.4 m² from the rooms to them.
#[test]
fn a_wall_is_no_thicker_in_the_account_than_in_the_model() {
    for at in [0.0, 0.07, 0.13, 0.19, 3.31] {
        let found = house(at).account();
        let walls = 2.0 * 0.4 * 10.0 + 3.0 * 0.4 * 11.2;
        let expected = [120.0, 4.6 * 4.6, walls, 11.2 * 4.2 + 4.2 * 4.6, 3.2, 1.6 * 2.2];
        let measured = [
            found.gross,
            found.walkable,
            found.structure,
            found.reserved,
            found.shafts,
            found.voids,
        ];
        for (a, b) in measured.into_iter().zip(expected) {
            assert!(close(a, b), "moved by {at}: {a} instead of {b} in {found:?}");
        }
        assert!(close(found.divided(), found.gross), "{found:?}");
        assert!(close(house(at).usable(), found.reserved), "one room, one area");
    }
}

#[test]
fn turned_solids_and_volumes_that_overlap_are_counted_once() {
    let mut house = house(0.0);
    let (center, size) = (Vec3::new(4.0, 1.5, 2.5), Vec3::new(3.0, 3.0, 0.2));
    house.parts.push(turned("screen", Role::Wall, center, size, Quat::from_rotation_y(0.7)));
    let before = house.account();
    let twice = Reserve { name: "twice".into(), ..house.rooms[0].clone() };
    house.rooms.push(twice);
    let after = house.account();
    assert!(close(before.structure, 21.44 + 0.6) && close(before.divided(), 120.0), "{before:?}");
    assert_eq!(before, after, "a second claim on the same place adds nothing");
}

/// The usable area of a room and its share of the plan answer different questions.
#[test]
fn a_low_bench_takes_usable_area_but_is_not_in_the_plan() {
    let mut house = house(0.0);
    let (usable, plan) = (house.usable(), house.account());
    house.parts.push(part("bench", Role::Volume, [2.0, 4.0], [0.4, 1.0], [0.0, 0.5]));
    assert!(close(usable - house.usable(), 1.2));
    assert_eq!(house.account(), plan);
    // A cabinet as high as a person counts in both.
    house.parts.push(part("cabinet", Role::Volume, [6.0, 8.0], [0.4, 1.0], [0.0, 2.0]));
    assert!(close(usable - house.usable(), 2.4));
    assert!(close(plan.reserved - house.account().reserved, 1.2));
}
