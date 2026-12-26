//! The Dockside Foundry: two workshops, then three dated interventions on them.
//!
//! Every stage is derived from the previous one. Nothing here describes a finished stage.

use glam::Vec2;
use strate_core::building::{Change, Intervention, Merger};
use strate_core::geometry::{Bounds, OrientedBox};
use strate_core::id::PartId;
use strate_core::structure::{Era, Part, Role};
use strate_core::surface::Surface;

use crate::site::{Site, Span, plate};
use crate::ways::{Edging, Ways, rect};

const BAY: &str = "foundry/loading-bay";
const RECESS: &str = "foundry/rebuilt-recess";
const TERRACE: &str = "foundry-street/terrace";

/// Every owner on the foundry site.
pub const GROUPS: [&str; 6] =
    ["west-workshop", "east-workshop", "shared-wing", "west-crown", "east-homes", "roof-homes"];

/// First shared floor, then one floor every four meters.
const FIRST_FLOOR: f32 = 22.2;
const STOREY: f32 = 4.0;

/// One intervention, with the walkways it closes and opens.
pub struct Works {
    pub intervention: Intervention,
    pub closes: Vec<&'static str>,
    /// New surfaces, each linked to an existing one.
    pub opens: Vec<(Surface, &'static str)>,
}

pub fn lay_out(ways: &mut Ways) {
    // The west workshop still receives goods from the street landing.
    ways.floor(BAY, rect(-30.9, -2.0, 6.2, 3.0), 9.0, Edging::None);
    ways.plan.link(TERRACE, BAY);
}

/// Stage 01: two independent workshops on either side of an open street.
pub fn origins(site: &mut Site) {
    site.owner("west-workshop", 0)
        .fill("core", Role::Volume, [-38.0, -28.0], [-18.5, -4.2], [5.0, 19.0])
        .mass("bay", Role::Volume, [-38.0, -28.0], [-4.2, 0.5], [5.0, 19.0])
        .fill("upper", Role::Wall, [-36.5, -27.6], [-18.0, -8.0], [19.0, 25.0])
        .fill("roof", Role::Slab, [-38.2, -27.2], [-18.4, -7.6], [25.0, 25.8])
        .fill("deck", Role::Slab, [-38.4, -27.6], [-7.6, 0.9], [19.0, 19.6])
        .facade("skin", [-38.0, -28.0], [-18.5, 0.5], [5.0, 19.0], 2.4, 4.6)
        .fill("bay/lining", Role::Wall, [-34.4, -34.0], [-3.9, -0.1], [8.5, 12.2]);
    for (i, (z, top)) in [(-15.0, 24.0), (-10.0, 25.0), (-5.2, 20.0)].into_iter().enumerate() {
        // Three ducts climb the street side of the hall.
        site.fill(&format!("duct/{i}"), Role::Trim, [-28.0, -27.1], [z - 0.6, z + 0.6], [2.0, top])
            .fill(
                &format!("duct/{i}/collar"),
                Role::Trim,
                [-28.0, -26.9],
                [z - 0.8, z + 0.8],
                [13.2, 15.0],
            );
    }
    for i in 0..3_u8 {
        let (x, top) = (-36.2 + 2.7 * f32::from(i), 27.4 + 1.2 * f32::from(i));
        site.fill(
            &format!("furnace/{i}"),
            Role::Column,
            [x - 0.85, x + 0.85],
            [-4.6, -2.9],
            [19.6, top],
        )
        .fill(
            &format!("furnace/{i}/cap"),
            Role::Slab,
            [x - 1.05, x + 1.05],
            [-4.8, -2.7],
            [top, top + 0.6],
        );
    }

    site.owner("east-workshop", 0)
        .fill("core", Role::Volume, [-18.0, -8.0], [-15.6, -3.0], [5.0, 21.0])
        .fill("roof", Role::Slab, [-18.4, -7.4], [-15.8, -2.6], [21.0, 22.0])
        .mass("annex", Role::Volume, [-15.2, -6.7], [-19.4, -15.6], [5.0, 10.0])
        .mass("side", Role::Volume, [-8.0, -5.8], [-12.0, -4.5], [5.0, 14.0])
        .facade("skin", [-18.0, -8.0], [-15.6, -3.0], [5.0, 21.0], 1.65, 5.3)
        .fill("gable", Role::Wall, [-17.9, -17.4], [-16.0, -5.4], [22.0, 26.2])
        .drum("tank", Role::Volume, (-11.4, -11.6), 3.9, [22.0, 27.6])
        .drum("tank/lid", Role::Slab, (-11.4, -11.6), 4.2, [27.6, 28.2]);
    for (i, z) in [-14.6, -6.2].into_iter().enumerate() {
        site.fill(
            &format!("duct/{i}"),
            Role::Trim,
            [-18.8, -18.0],
            [z - 0.55, z + 0.55],
            [2.0, 20.4],
        );
    }
}

fn bounds(x: Span, z: Span, y: Span) -> Bounds {
    Bounds::new([x[0], y[0], z[0]].into(), [x[1], y[1], z[1]].into())
}

fn floor_level(storey: u8) -> f32 {
    FIRST_FLOOR + STOREY * f32::from(storey)
}

fn additions(site: Site) -> Vec<Change> {
    site.parts.into_iter().map(Change::Add).collect()
}

fn remove(names: &[String]) -> Vec<Change> {
    names.iter().map(|n| Change::Remove(PartId::from_name(n))).collect()
}

fn cut(part: &str, region: Bounds) -> Change {
    Change::Cut { part: PartId::from_name(part), region }
}

fn works(name: &str, era: u8, changes: Vec<Change>) -> Works {
    Works {
        intervention: Intervention { name: name.into(), era: Era(era), changes, merger: None },
        closes: Vec::new(),
        opens: Vec::new(),
    }
}

/// The three interventions, in chronological order.
pub fn interventions() -> [Works; 3] {
    [merger(), demolition(), rebuilding()]
}

/// Stage 02: a shared wing on two trusses joins the workshops above the street.
fn merger() -> Works {
    let mut site = Site::default();
    site.owner("shared-wing", 1);
    // Abutments are seated into both cores before anything spans the street.
    site.fill("abutment/west", Role::Wall, [-30.2, -27.0], [-16.4, -5.2], [15.6, 19.0])
        .fill("abutment/west/head", Role::Wall, [-28.4, -26.6], [-16.4, -5.2], [19.0, 21.2])
        .fill("abutment/east", Role::Wall, [-19.4, -15.8], [-16.4, -5.2], [15.6, 21.0]);
    let trusses = [("north", -15.8), ("south", -5.8)];
    let (low, high) = (17.6, 21.0);
    for (label, z) in trusses {
        for (chord, y) in [("bottom", low), ("top", high)] {
            site.beam(
                &format!("truss/{label}/{chord}"),
                Role::Beam,
                [-27.4, y, z],
                [-18.6, y, z],
                (0.46, 0.46),
            );
        }
        let panels = 4_u8;
        let x = |i: u8| -27.0 + 8.0 * f32::from(i) / f32::from(panels);
        for i in 0..panels {
            let (a, b) = if i % 2 == 0 { (low, high) } else { (high, low) };
            site.beam(
                &format!("truss/{label}/brace/{i}"),
                Role::Beam,
                [x(i), a, z],
                [x(i + 1), b, z],
                (0.34, 0.36),
            );
        }
    }
    site.fill("transfer", Role::Slab, [-27.6, -16.8], [-16.6, -5.2], [21.2, FIRST_FLOOR]);
    for storey in 0..3_u8 {
        let y = floor_level(storey);
        let top = y + STOREY - 0.4;
        let tag = |piece: &str| format!("{piece}/{storey}");
        site.fill(&tag("back"), Role::Volume, [-27.6, -17.4], [-16.4, -12.6], [y, top])
            .fill(&tag("floor/rear"), Role::Slab, [-29.0, -16.6], [-16.8, -10.8], [top, y + STOREY])
            .fill(&tag("floor/front"), Role::Slab, [-29.0, -16.6], [-10.8, -4.6], [top, y + STOREY])
            .fill(&tag("infill"), Role::Volume, [-26.4, -18.4], [-12.6, -6.2], [y, top]);
        for (i, x) in [-28.4, -25.6, -22.5, -19.4, -17.2].into_iter().enumerate() {
            let base = if (i == 0 || i == 4) && storey == 0 { y - 0.2 } else { y };
            site.fill(
                &format!("column/{storey}/{i}"),
                Role::Column,
                [x - 0.27, x + 0.27],
                [-5.5, -4.95],
                [base, top],
            );
        }
        site.fill(
            &tag("side/west"),
            Role::Wall,
            [-28.9, -28.4],
            [-10.6, -5.6],
            [y.max(25.8), top.max(26.0)],
        )
        .fill(&tag("side/east"), Role::Wall, [-17.4, -16.9], [-16.4, -7.0], [y, top]);
    }
    // The outer columns start on corbels built out from the old walls.
    site.fill(
        "corbel/west",
        Role::Bracket,
        [-29.4, -27.6],
        [-5.9, -4.6],
        [19.6, FIRST_FLOOR - 0.2],
    )
    .fill(
        "corbel/east",
        Role::Bracket,
        [-17.5, -16.7],
        [-5.9, -4.6],
        [21.9, FIRST_FLOOR - 0.2],
    );
    site.fill("west-addition", Role::Volume, [-35.6, -28.9], [-16.6, -8.8], [25.8, 34.2])
        .facade("west-addition/skin", [-35.6, -28.9], [-16.6, -8.8], [25.8, 34.2], 2.2, 4.0)
        .fill("penthouse", Role::Volume, [-27.4, -17.6], [-15.4, -7.4], [34.2, 38.4])
        .facade("penthouse/skin", [-27.4, -17.6], [-15.4, -7.4], [34.2, 38.4], 2.4, 4.2)
        .fill("penthouse/roof", Role::Slab, [-28.2, -16.8], [-16.0, -6.6], [38.4, 39.0]);

    let mut changes = vec![
        // Former exterior walls become doorways between the old halls and the new floors.
        cut("west-workshop/upper", bounds([-29.6, -27.0], [-12.0, -9.4], [FIRST_FLOOR, 24.6])),
        cut("east-workshop/gable", bounds([-18.4, -17.0], [-12.0, -9.4], [22.0, 24.6])),
    ];
    changes.extend(additions(site));
    let part = PartId::from_name;
    let mut works = works("Merger", 1, changes);
    works.intervention.merger = Some(Merger {
        cores: [part("west-workshop/core"), part("east-workshop/core")],
        carriers: trusses
            .iter()
            .flat_map(|(label, _)| {
                ["bottom", "top"].map(|c| part(&format!("shared-wing/truss/{label}/{c}")))
            })
            .collect(),
        floors: (0..3).map(|i| part(&format!("shared-wing/floor/rear/{i}"))).collect(),
        opened: vec![part("west-workshop/upper"), part("east-workshop/gable")],
    });
    works
}

/// Stage 03: the top floor and the front bay go. Slabs are cut back, columns become stubs.
fn demolition() -> Works {
    let wing = |piece: String| format!("shared-wing/{piece}");
    let mut gone: Vec<String> = vec![wing("penthouse/roof".into()), wing("penthouse".into())];
    gone.extend(penthouse_skin());
    gone.extend((0..3).map(|i| wing(format!("infill/{i}"))));
    for (storey, column) in
        [(0, 2), (0, 3), (1, 1), (1, 2), (1, 3), (2, 1), (2, 2), (2, 3), (2, 4), (2, 0)]
    {
        gone.push(wing(format!("column/{storey}/{column}")));
    }
    gone.push(wing("side/east/2".into()));
    let mut changes = remove(&gone);
    // Each shared floor loses a different width, so three profiles stay readable.
    for (storey, from, to) in [(0, -20.6, -17.8), (1, -24.0, -18.6), (2, -26.4, -16.0)] {
        let level = floor_level(storey);
        let region = bounds([from, to], [-10.4, -4.0], [level + 3.0, level + 5.0]);
        changes.push(cut(&format!("shared-wing/floor/front/{storey}"), region));
    }
    // The loading bay is stripped out and boarded up.
    changes.push(Change::Remove(PartId::from_name(&format!("plate/{BAY}"))));

    let mut site = Site::default();
    site.owner("shared-wing", 2);
    for (name, x, storey, height) in [
        ("stub/0", -22.5, 0, 2.3),
        ("stub/1", -25.6, 1, 2.9),
        ("stub/2", -28.4, 2, 1.7),
        ("stub/3", -17.2, 2, 1.2),
        ("stub/4", -19.4, 0, 1.1),
    ] {
        let y = floor_level(storey);
        site.fill(name, Role::Column, [x - 0.27, x + 0.27], [-5.5, -4.95], [y, y + height]);
    }
    for (i, (x, h)) in [(-26.2, 1.6), (-22.0, 0.9), (-18.6, 2.2)].into_iter().enumerate() {
        site.fill(
            &format!("ragged-wall/{i}"),
            Role::Wall,
            [x - 0.8, x + 0.8],
            [-16.2, -15.6],
            [34.2, 34.2 + h],
        );
    }
    site.owner("west-workshop", 2).fill(
        "bay/hoarding",
        Role::Wall,
        [-28.4, -27.9],
        [-3.9, -0.1],
        [5.0, 12.2],
    );
    changes.extend(additions(site));
    let mut works = works("Demolition", 2, changes);
    works.closes = vec![BAY];
    works
}

fn penthouse_skin() -> Vec<String> {
    let mut site = Site::default();
    site.owner("shared-wing", 1).facade(
        "penthouse/skin",
        [-27.4, -17.6],
        [-15.4, -7.4],
        [34.2, 38.4],
        2.4,
        4.2,
    );
    site.parts.into_iter().map(|p| p.name).collect()
}

/// Stage 04: an offset volume on the west core, homes opposite, and part of the breach kept.
fn rebuilding() -> Works {
    let mut site = Site::default();
    let turned = |center: (f32, f32), size: (f32, f32), y: Span, degrees: f32| {
        OrientedBox::upright(Vec2::from(center), size.into(), y[0], y[1], degrees.to_radians())
    };
    site.owner("west-crown", 3)
        .shape("base", Role::Slab, turned((-30.6, -11.8), (11.0, 10.6), [34.2, 35.1], -8.0))
        .shape("body", Role::Volume, turned((-31.2, -12.4), (8.6, 8.0), [35.1, 40.2], -8.0))
        .shape("roof", Role::Slab, turned((-31.0, -12.2), (9.8, 9.0), [40.2, 40.8], -8.0))
        .shape("upper", Role::Volume, turned((-32.2, -13.4), (5.8, 5.6), [40.8, 43.8], -8.0))
        .shape("upper/roof", Role::Slab, turned((-32.0, -13.2), (6.6, 6.2), [43.8, 44.2], -8.0))
        .block("flue", Role::Trim, (-34.0, -14.4), (0.9, 0.9), (44.2, 46.0));
    // The new base leans past the old wall, on brackets anchored in the first addition.
    for (i, x) in [-34.0, -32.0, -30.0].into_iter().enumerate() {
        site.beam(
            &format!("bracket/{i}"),
            Role::Bracket,
            [x, 31.0, -8.7],
            [x, 34.1, -7.2],
            (0.4, 0.5),
        );
    }
    for (i, x) in [-34.4, -32.9, -31.4, -29.9].into_iter().enumerate() {
        let y = -7.9 + 0.14 * (x + 31.0);
        site.shape(
            &format!("fin/{i}"),
            Role::Trim,
            turned((x, y), (0.34, 0.8), [35.1, 40.2], -8.0),
        );
    }

    // Homes step up the front of the east workshop, each on its own brackets.
    site.owner("east-homes", 3);
    for i in 0..3_u8 {
        let step = f32::from(i);
        let (x, y) = (-13.2 + step * 0.75, 9.2 + step * 3.7);
        let width = 8.0 - step;
        site.fill(
            &format!("home/{i}"),
            Role::Volume,
            [x - width * 0.5, x + width * 0.5],
            [-3.6, -0.9],
            [y, y + 2.9],
        )
        .fill(
            &format!("home/{i}/roof"),
            Role::Slab,
            [x - width * 0.5 - 0.3, x + width * 0.5 + 0.3],
            [-3.5, -0.5],
            [y + 2.9, y + 3.25],
        );
        for (k, dx) in [-0.36, 0.36].into_iter().enumerate() {
            let bx = x + dx * width;
            site.beam(
                &format!("home/{i}/bracket/{k}"),
                Role::Bracket,
                [bx, y - 1.7, -2.9],
                [bx, y - 0.2, -1.2],
                (0.36, 0.44),
            );
        }
        for k in 0..3_u8 {
            let mx = x - width * 0.3 + width * 0.3 * f32::from(k);
            site.fill(
                &format!("home/{i}/mullion/{k}"),
                Role::Trim,
                [mx - 0.16, mx + 0.16],
                [-0.9, -0.62],
                [y, y + 2.9],
            );
        }
    }
    site.owner("roof-homes", 3)
        .shape("lodge", Role::Volume, turned((-19.6, -13.4), (4.6, 5.0), [34.2, 37.3], 7.0))
        .shape("lodge/roof", Role::Slab, turned((-19.6, -13.3), (5.6, 5.8), [37.3, 37.7], 7.0))
        .shape("lodge/upper", Role::Volume, turned((-19.0, -13.6), (3.2, 3.4), [37.7, 40.2], 7.0))
        .fill("footbridge", Role::Slab, [-26.6, -21.4], [-14.6, -12.6], [35.1, 35.4])
        .fill("footbridge/pier", Role::Column, [-24.4, -23.8], [-13.9, -13.3], [34.2, 35.1])
        .fill("footbridge/step", Role::Column, [-26.4, -25.8], [-13.9, -13.3], [34.2, 35.1]);

    // Part of the loading bay reopens behind the hoarding.
    let recess = Surface::flat(RECESS, rect(-29.4, -2.0, 3.2, 3.0), 9.0);
    site.owner("west-workshop", 3).fill(
        "bay/lining/rebuilt",
        Role::Wall,
        [-31.4, -31.0],
        [-3.9, -0.1],
        [8.5, 12.2],
    );
    let mut changes = remove(&["west-workshop/bay/hoarding".into()]);
    changes.extend(additions(site));
    changes.push(Change::Add(Part { era: Era(3), ..plate(&recess, 0.5) }));
    let mut works = works("Rebuilding", 3, changes);
    works.opens = vec![(recess, TERRACE)];
    works
}
