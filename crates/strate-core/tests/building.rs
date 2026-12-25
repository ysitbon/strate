//! Two workshops face each other across a lane. They are merged, cut back, and rebuilt.

use glam::{Quat, Vec2, Vec3};
use strate_core::building::{Change, Intervention, Merger, Rejection, apply};
use strate_core::geometry::{Bounds, ConvexPolygon, OrientedBox};
use strate_core::id::PartId;
use strate_core::structure::{Clearance, Era, Part, Role, Structure, obstructions};
use strate_core::surface::Surface;

const CLEARANCE: Clearance = Clearance {
    step: 0.35,
    headroom: 2.6,
};

fn part(name: &str, role: Role, min: [f32; 3], max: [f32; 3]) -> Part {
    let group = name.split('/').next().unwrap();
    let shape = OrientedBox::from_bounds(Bounds::new(min.into(), max.into()));
    Part::new(name, group, Era(0), role, shape)
}

fn id(name: &str) -> PartId {
    PartId::from_name(name)
}

fn lane() -> Surface {
    let outline = ConvexPolygon::rect(Vec2::new(-2.0, -10.0), Vec2::new(2.0, 10.0));
    Surface::flat("lane", outline, 0.0)
}

fn workshops() -> Structure {
    Structure::new([
        part(
            "ground",
            Role::Foundation,
            [-20.0, -2.0, -10.0],
            [20.0, 0.0, 10.0],
        ),
        part(
            "west/hall",
            Role::Volume,
            [-10.0, 0.0, -5.0],
            [-3.0, 6.0, 5.0],
        ),
        part(
            "west/wall",
            Role::Wall,
            [-3.0, 0.0, -5.0],
            [-2.5, 12.0, 5.0],
        ),
        part(
            "east/hall",
            Role::Volume,
            [3.0, 0.0, -5.0],
            [10.0, 6.0, 5.0],
        ),
    ])
    .unwrap()
}

fn merge() -> Intervention {
    let beam = |name: &str, z: f32| part(name, Role::Beam, [-3.0, 5.0, z], [3.0, 6.0, z + 0.4]);
    Intervention {
        name: "merge".into(),
        era: Era(1),
        changes: vec![
            Change::Cut {
                part: id("west/wall"),
                region: Bounds::new(Vec3::new(-4.0, 6.0, -2.0), Vec3::new(-2.0, 9.0, 2.0)),
            },
            Change::Add(beam("link/north", -3.0)),
            Change::Add(beam("link/south", 3.0)),
            Change::Add(part(
                "link/floor",
                Role::Slab,
                [-3.0, 6.0, -4.0],
                [3.0, 6.3, 4.0],
            )),
        ],
        merger: Some(Merger {
            cores: [id("west/hall"), id("east/hall")],
            carriers: vec![id("link/north"), id("link/south")],
            floors: vec![id("link/floor")],
            opened: vec![id("west/wall")],
        }),
    }
}

fn snapshot(structure: &Structure) -> Vec<Part> {
    structure.parts().cloned().collect()
}

#[test]
fn a_merger_opens_the_wall_and_keeps_the_original_owner() {
    let mut site = workshops();
    apply(&mut site, &merge(), &[lane()], CLEARANCE).unwrap();
    assert!(site.part(id("west/wall")).is_none());
    let above = site.part_named("west/wall/above").unwrap();
    assert_eq!(above.group, site.part_named("west/hall").unwrap().group);
    assert!(site.unsupported().is_empty());
    let doorway = Vec2::new(-2.75, 0.0);
    assert!(!site.solids().blocks_body(doorway, 0.35, 6.35, 7.8));
    assert!(site.solids().blocks_body(doorway, 0.35, 0.35, 1.8));
}

#[test]
fn a_merger_needs_two_anchors_an_opening_and_a_floor() {
    let rejected = |edit: &dyn Fn(&mut Intervention)| {
        let mut site = workshops();
        let before = snapshot(&site);
        let mut merge = merge();
        edit(&mut merge);
        let result = apply(&mut site, &merge, &[lane()], CLEARANCE).unwrap_err();
        assert_eq!(snapshot(&site), before, "a rejection must change nothing");
        result
    };
    let short_beam = rejected(&|m| {
        m.changes[1] = Change::Add(part(
            "link/north",
            Role::Beam,
            [-3.0, 5.0, -3.0],
            [1.0, 6.0, -2.6],
        ));
    });
    assert_eq!(
        short_beam,
        Rejection::IncompleteMerger("a carrier misses one anchor")
    );
    let no_opening = rejected(&|m| {
        m.changes.remove(0);
    });
    assert_eq!(
        no_opening,
        Rejection::IncompleteMerger("a wall is still closed")
    );
    let beam_only = rejected(&|m| m.merger.as_mut().unwrap().floors.clear());
    assert_eq!(beam_only, Rejection::IncompleteMerger("no shared floor"));
}

#[test]
fn demolishing_the_last_support_is_rejected_without_effect() {
    let mut site = workshops();
    apply(&mut site, &merge(), &[lane()], CLEARANCE).unwrap();
    let before = snapshot(&site);
    let demolish = |parts: &[&str]| Intervention {
        name: "demolish".into(),
        era: Era(2),
        changes: parts.iter().map(|p| Change::Remove(id(p))).collect(),
        merger: None,
    };
    let result = apply(
        &mut site,
        &demolish(&["west/hall", "east/hall"]),
        &[],
        CLEARANCE,
    );
    assert!(
        matches!(result, Err(Rejection::Unsupported(_))),
        "{result:?}"
    );
    assert_eq!(snapshot(&site), before);

    let retained = ["link/floor", "link/north", "link/south"];
    apply(&mut site, &demolish(&retained), &[], CLEARANCE).unwrap();
    assert!(
        !site.solids().blocks_body(Vec2::ZERO, 0.35, 5.0, 7.0),
        "collision must go too"
    );
    let unrelated = |parts: &[Part]| {
        parts
            .iter()
            .filter(|p| p.name.starts_with("east"))
            .cloned()
            .collect::<Vec<_>>()
    };
    assert_eq!(unrelated(&snapshot(&site)), unrelated(&before));
}

#[test]
fn additions_must_leave_the_lane_clear() {
    let mut site = workshops();
    let pillar = Intervention {
        name: "pillar".into(),
        era: Era(1),
        changes: vec![Change::Add(part(
            "pillar",
            Role::Column,
            [-0.3, 0.0, 0.0],
            [0.3, 5.0, 0.6],
        ))],
        merger: None,
    };
    assert_eq!(
        apply(&mut site, &pillar, &[lane()], CLEARANCE),
        Err(Rejection::Obstructs(vec![id("pillar")]))
    );
    let low_beam = part("beam", Role::Beam, [-3.0, 2.0, 0.0], [3.0, 2.4, 0.4]);
    let mut parts = snapshot(&site);
    parts.push(low_beam);
    let site = Structure::new(parts).unwrap();
    assert!(obstructions(&site, &lane(), CLEARANCE).contains(&id("beam")));
}

#[test]
fn a_bracket_shifted_off_the_wall_carries_nothing() {
    let bracket = |gap: f32| {
        Structure::new([
            part(
                "ground",
                Role::Foundation,
                [-5.0, -1.0, -5.0],
                [5.0, 0.0, 5.0],
            ),
            part("wall", Role::Wall, [0.0, 0.0, -2.0], [0.5, 6.0, 2.0]),
            part(
                "bracket/a",
                Role::Bracket,
                [0.5 + gap, 3.0, -1.0],
                [1.5 + gap, 3.4, -0.7],
            ),
            part(
                "bracket/b",
                Role::Bracket,
                [0.5 + gap, 3.0, 0.7],
                [1.5 + gap, 3.4, 1.0],
            ),
            part(
                "landing",
                Role::Slab,
                [0.5 + gap, 3.4, -1.2],
                [1.6 + gap, 3.6, 1.2],
            ),
        ])
        .unwrap()
        .unsupported()
    };
    assert!(bracket(0.0).is_empty());
    let mut floating = vec![id("bracket/a"), id("bracket/b"), id("landing")];
    floating.sort();
    assert_eq!(bracket(0.15), floating);
}

#[test]
fn touching_bounds_are_not_contact() {
    let slanted = |x: f32| OrientedBox {
        center: Vec3::new(x, 3.0, x),
        half: Vec3::new(3.0, 0.2, 0.2),
        rotation: Quat::from_rotation_y(std::f32::consts::FRAC_PI_4),
    };
    let mut site = snapshot(&workshops());
    site.push(Part::new("a", "a", Era(0), Role::Beam, slanted(0.0)));
    site.push(Part::new("b", "b", Era(0), Role::Beam, slanted(1.5)));
    let site = Structure::new(site).unwrap();
    assert!(!site.part_named("b").unwrap().supports.contains(&id("a")));
}

#[test]
fn a_ring_of_parts_without_a_foundation_is_unsupported() {
    let mut parts = vec![
        part("ring/0", Role::Beam, [0.0, 5.0, 0.0], [4.0, 5.4, 0.4]),
        part("ring/1", Role::Beam, [3.6, 5.0, 0.4], [4.0, 5.4, 4.0]),
        part("ring/2", Role::Beam, [0.0, 5.0, 3.6], [3.6, 5.4, 4.0]),
        part("ring/3", Role::Beam, [0.0, 5.0, 0.4], [0.4, 5.4, 3.6]),
    ];
    let ring = Structure::new(parts.clone()).unwrap();
    assert!(
        ring.parts().all(|p| p.supports.len() >= 2),
        "each part leans on the others"
    );
    assert_eq!(ring.unsupported().len(), 4);
    parts.push(part(
        "post/0",
        Role::Foundation,
        [0.0, 0.0, 0.0],
        [1.0, 5.0, 0.4],
    ));
    parts.push(part(
        "post/2",
        Role::Foundation,
        [2.6, 0.0, 3.6],
        [3.6, 5.0, 4.0],
    ));
    assert!(Structure::new(parts).unwrap().unsupported().is_empty());
}

#[test]
fn a_transformation_equals_a_full_rebuild_from_its_result() {
    let mut site = workshops();
    apply(&mut site, &merge(), &[lane()], CLEARANCE).unwrap();
    let rebuilt = Structure::new(snapshot(&site)).unwrap();
    assert_eq!(snapshot(&site), snapshot(&rebuilt));
}
