//! The four dated states of the foundry, from section 5.2 of the plan.

use std::collections::BTreeSet;

use crate::explorer::Explorer;
use district_demo::{BODY, CLEARANCE, District, FOUNDRY_GROUPS, Landmark, Stage, UPPER_ASCENT};
use glam::Vec3;
use strate_core::geometry::Bounds;
use strate_core::id::{GroupId, PartId, PassageId};
use strate_core::structure::{Era, all_obstructions};
use strate_core::surface::Access;

const BAY: &str = "foundry/loading-bay";

fn at(stage: Stage) -> District {
    let mut district = District::reference();
    district.set_stage(stage);
    district
}

fn names(district: &District) -> BTreeSet<&str> {
    district.structure.parts().map(|p| p.name.as_str()).collect()
}

fn solid(district: &District, x: f32, y: f32, z: f32) -> bool {
    district.structure.solids().blocks_body(glam::Vec2::new(x, z), 0.3, y, y + 0.3)
}

#[test]
fn every_stage_is_supported_and_clear() {
    for stage in Stage::ALL {
        let district = at(stage);
        assert_eq!(district.structure.unsupported(), [], "{stage:?}");
        let blocked = all_obstructions(&district.structure, &district.map, CLEARANCE);
        assert_eq!(blocked, [], "{stage:?}");
    }
}

#[test]
fn only_the_foundry_changes_between_stages() {
    let outside = |district: &District| -> Vec<_> {
        let site = FOUNDRY_GROUPS.map(GroupId::from_name);
        let bays = |name: &str| name.contains("foundry/");
        let parts = district.structure.parts();
        parts.filter(|p| !site.contains(&p.group) && !bays(&p.name)).cloned().collect()
    };
    let reference = outside(&at(Stage::Origins));
    for stage in Stage::ALL {
        let differs: Vec<_> = outside(&at(stage))
            .iter()
            .zip(&reference)
            .filter(|(a, b)| (a.id, &a.shape) != (b.id, &b.shape))
            .map(|(a, _)| a.name.clone())
            .collect();
        assert!(differs.is_empty(), "{stage:?}: {differs:?}");
    }
}

#[test]
fn the_merger_covers_the_street_and_demolition_reopens_it() {
    // Middle of the second shared floor, above the front of the street.
    let (x, y, z) = (-21.5, 30.0, -8.5);
    assert!(!solid(&at(Stage::Origins), x, y, z));
    assert!(solid(&at(Stage::Merger), x, y, z));
    assert!(!solid(&at(Stage::Demolition), x, y, z));
    assert!(!solid(&at(Stage::Rebuilding), x, y, z), "a gap must survive the rebuilding");
}

#[test]
fn demolition_cuts_each_floor_by_a_different_amount() {
    let district = at(Stage::Demolition);
    let widths: BTreeSet<_> = (0..3)
        .map(|storey| {
            let whole = format!("shared-wing/floor/front/{storey}");
            assert!(district.structure.part_named(&whole).is_none());
            let left: f32 = district
                .structure
                .parts()
                .filter(|p| p.name.starts_with(&whole))
                .map(|p| p.shape.half.x * p.shape.half.z * 4.0)
                .sum();
            (left * 100.0) as u32
        })
        .collect();
    assert_eq!(widths.len(), 3);
}

#[test]
fn later_stages_keep_recognizable_origins() {
    let (first, last) = (at(Stage::Origins), at(Stage::Rebuilding));
    for name in ["west-workshop/duct/0", "west-workshop/duct/2", "east-workshop/tank/0"] {
        let shape = |d: &District| d.structure.part_named(name).map(|p| p.shape);
        assert!(shape(&first).is_some());
        assert_eq!(shape(&first), shape(&last), "{name}");
    }
    // Fragments of a cut wall still belong to its first owner and era.
    let fragment = last
        .structure
        .parts()
        .find(|p| p.name.starts_with("west-workshop/upper/"))
        .expect("the opened wall leaves fragments");
    assert_eq!((fragment.group, fragment.era), (GroupId::from_name("west-workshop"), Era(0)));
    let eras: BTreeSet<_> = last.structure.parts().map(|p| p.era).collect();
    assert_eq!(eras, [0, 1, 2, 3].map(Era).into());
}

#[test]
fn stages_do_not_depend_on_the_order_of_visits() {
    let direct = at(Stage::Demolition);
    let mut wandering = District::reference();
    for stage in [Stage::Merger, Stage::Rebuilding, Stage::Origins, Stage::Demolition] {
        wandering.set_stage(stage);
    }
    assert!(direct.structure.parts().eq(wandering.structure.parts()));
    assert_eq!(direct.map.surfaces(), wandering.map.surfaces());
    assert_eq!(names(&direct), names(&wandering));
}

#[test]
fn a_removed_floor_takes_its_plate_portal_and_occupant_with_it() {
    let mut district = at(Stage::Merger);
    let inside = {
        let mut explorer = Explorer::at(&district, Landmark::WestDock);
        explorer.follow(&[BAY]);
        explorer.footing
    };
    let elsewhere = district.landmark(Landmark::EastDock);
    district.set_stage(Stage::Demolition);
    assert!(district.map.surface(inside.surface).is_none());
    assert!(district.structure.part(PartId::from_name(&format!("plate/{BAY}"))).is_none());
    let mentions =
        |p: &&strate_core::surface::Portal| p.a == inside.surface || p.b == inside.surface;
    assert_eq!(district.map.portals().iter().find(mentions), None);
    assert_eq!(district.footing_or_dock(inside), district.landmark(Landmark::WestDock));
    assert_eq!(district.footing_or_dock(elsewhere), elsewhere);
}

#[test]
fn closures_survive_a_change_of_stage() {
    let mut district = District::reference();
    let gate = PassageId::from_name(UPPER_ASCENT);
    district.map.set_access(gate, Access::Closed, &[], BODY.radius).unwrap();
    district.set_stage(Stage::Origins);
    assert_eq!(district.map.passage_access(gate), Some(Access::Closed));
}

#[test]
fn the_street_stays_walkable_under_every_stage() {
    for stage in Stage::ALL {
        let district = at(stage);
        let mut explorer = Explorer::at(&district, Landmark::WestDock);
        explorer.follow(&["upper-nave", "west-dock"]);
    }
}

#[test]
fn the_silhouette_matches_the_authored_heights() {
    let top = |stage| {
        let site = FOUNDRY_GROUPS.map(GroupId::from_name);
        let district = at(stage);
        let parts = district.structure.parts().filter(|p| site.contains(&p.group));
        parts.map(|p| p.shape.bounds().max.y).fold(f32::MIN, f32::max)
    };
    let [origins, merger, demolition, rebuilding] = Stage::ALL.map(top);
    assert!(origins < merger && demolition < merger && merger < rebuilding);
    assert!((43.0..47.0).contains(&rebuilding), "{rebuilding}");
    // Nothing hangs between the street and the trusses.
    let district = at(Stage::Rebuilding);
    let sky = Bounds::new(Vec3::new(-24.0, 15.5, -14.0), Vec3::new(-20.0, 17.3, -7.0));
    assert_eq!(district.structure.solids().parts_near(&sky, 0.0), []);
}
