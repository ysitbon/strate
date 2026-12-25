//! Acceptance tests for the reference layout. No renderer is involved.

mod common;

use common::Explorer;
use district_demo::{CLEARANCE, District, Landmark};
use strate_core::structure::all_obstructions;

#[test]
fn every_part_reaches_a_foundation() {
    let district = District::reference();
    let floating: Vec<_> = district
        .structure
        .unsupported()
        .into_iter()
        .map(|id| district.structure.part(id).unwrap().name.clone())
        .collect();
    assert!(
        floating.is_empty(),
        "{} floating parts: {floating:#?}",
        floating.len()
    );
}

#[test]
fn walking_space_is_free_of_solids() {
    let district = District::reference();
    let blocked: Vec<_> = all_obstructions(&district.structure, &district.map, CLEARANCE)
        .into_iter()
        .map(|(surface, part)| {
            let surface = &district.map.surface(surface).unwrap().name;
            format!(
                "{surface} <- {}",
                district.structure.part(part).unwrap().name
            )
        })
        .collect();
    assert!(
        blocked.is_empty(),
        "{} obstructions: {blocked:#?}",
        blocked.len()
    );
}

#[test]
fn the_first_crossing_keeps_both_levels_apart() {
    let district = District::reference();
    let mut below = Explorer::at(&district, Landmark::LowerPlaza);
    below.follow(&["lane/forecourt", "lane/gate", "lane/foot"]);
    below.walk_to(3.0, -3.0);
    assert_eq!(
        (below.surface(), below.elevation()),
        ("lane/underpass", -2.0)
    );
    // Turn around right under the deck, then come back.
    below.walk_to(3.0, 2.0);
    below.walk_to(3.0, -3.0);
    assert_eq!(below.elevation(), -2.0);

    for (start, end) in [
        (Landmark::WestDock, Landmark::EastDock),
        (Landmark::EastDock, Landmark::WestDock),
    ] {
        let mut above = Explorer::at(&district, start);
        above.walk_to(3.0, -3.0);
        assert_eq!((above.surface(), above.elevation()), ("great-bridge", 6.0));
        above.follow(&[end.surface_name()]);
    }
}

#[test]
fn reconstruction_is_deterministic() {
    let (a, b) = (District::reference(), District::reference());
    assert!(a.structure.parts().eq(b.structure.parts()));
    assert_eq!(a.map.surfaces(), b.map.surfaces());
    assert_eq!(a.map.portals(), b.map.portals());
}
