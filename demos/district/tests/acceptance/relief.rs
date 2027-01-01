//! Acceptance tests for the streets on relief. No renderer is involved.

use crate::checks;
use crate::explorer::Explorer;
use district_demo::{District, Layout, STAIRS};
use strate_core::contract::{StairRule, flights, stair_faults};

fn district() -> District {
    District::of(Layout::Relief)
}

#[test]
fn contracts_hold() {
    let district = district();
    let mut all = Vec::new();
    for (name, found) in [
        ("floating", checks::floating(&district)),
        ("obstructions", checks::obstructions(&district)),
        ("promises", checks::broken_promises(&district)),
        ("overhangs", checks::overhanging(&district)),
        ("narrow", checks::narrow_ways(&district)),
        ("low", checks::low_ceilings(&district)),
        ("bare", checks::bare_edges(&district)),
    ] {
        println!("{name}: {found:#?}");
        all.extend(found);
    }
    assert!(all.is_empty());
}

#[test]
fn stairs_hold() {
    let district = district();
    let rule = StairRule { landing: 2.0, ..STAIRS };
    let found = flights(&district.structure, &district.map, &rule);
    let faults = stair_faults(&found, &rule);
    assert!(faults.is_empty(), "{faults:#?}");
}

const LOOP: [&str; 12] = [
    "street/bend",
    "lane/gully",
    "passage/mouth",
    "passage/niche",
    "court/lower",
    "court/upper",
    "mill/turn",
    "roof/north",
    "roof/south",
    "service/landing",
    "street/rest",
    "street/bend",
];

#[test]
fn the_loop_can_be_walked_both_ways() {
    let district = district();
    let mut explorer = Explorer::on(&district, LOOP[0]);
    explorer.follow(&LOOP[1..]);
    let mut back = LOOP;
    back.reverse();
    explorer.follow(&back[1..]);
}

#[test]
fn every_link_can_be_walked_both_ways() {
    checks::walk_every_link(&district());
}

#[test]
fn no_push_escapes_the_walkways_or_enters_a_solid() {
    checks::push_everywhere(&district());
}
