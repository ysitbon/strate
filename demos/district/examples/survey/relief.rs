//! The streets on relief: a plan by elevation, the profile of the real walk, and two sections.

use std::fmt::Write;

use district_demo::{BODY, District, PUBLIC, STAIRS};
use glam::{Vec2, Vec3, Vec3Swizzles};
use strate_core::contract::{clear_opening, flights, headroom};
use strate_core::id::SurfaceId;
use strate_core::routes::shortest_route;
use strate_core::structure::Role;
use strate_core::surface::Surface;

use crate::drawing::{CLOSED, Cut, DIMENSION, INDOORS, INK, SKY, SOLID, Sheet, section};

/// The places of the graph in Plan V5, in the order of the walk.
const PLACES: [(&str, &str); 7] = [
    ("Street bend", "street/bend"),
    ("Lower lane", "lane/gully"),
    ("Covered passage", "passage/south"),
    ("Terraced court", "court/lower"),
    ("Roof crossing", "roof/crossing"),
    ("Service stair", "service/landing"),
    ("Street bend", "street/bend"),
];

const SHORTCUT: [&str; 2] = ["passage/mouth", "service/landing"];

/// Owners whose walkways are part of these streets.
const STREETS: [&str; 8] =
    ["street/", "lane/", "passage/", "court/", "mill/", "roof/", "service/", "conduit/"];
/// Nothing of the scale section lies further north than this.
const NORTH_OF: f32 = -59.0;

const CUTS: &[Cut] = &[
    Cut {
        file: "section-crossing",
        title: "Through the crossing, the lane below it, and the Sink, x = −11.2 m, looking west",
        axis: 0,
        at: -11.2,
        span: [-114.0, -56.0],
        height: [-30.0, 18.0],
        figures: &[(-81.0, "lane/head"), (-81.0, "roof/crossing"), (-98.0, "roof/north")],
    },
    Cut {
        file: "section-lane",
        title: "Along the lane, from the street to the tannery, z = −81.2 m, looking north",
        axis: 2,
        at: -81.2,
        span: [-46.0, 4.0],
        height: [-30.0, 22.0],
        figures: &[
            (-8.4, "street/bend"),
            (-12.0, "roof/crossing"),
            (-18.0, "lane/narrow"),
            (-28.2, "lane/gully"),
            (-38.0, "passage/mouth"),
        ],
    },
];

fn ours(surface: &Surface) -> bool {
    STREETS.iter().any(|s| surface.name.starts_with(s)) && surface.boundary.center().y < NORTH_OF
}

/// The walk as the controller takes it. Between two thresholds it is straight, and so is the floor.
pub struct Walk {
    points: Vec<Vec3>,
    /// Distance from the start to each place.
    places: Vec<(&'static str, f32)>,
}

impl Walk {
    fn around(district: &District) -> Self {
        let map = &district.map;
        let start = map.surface_named(PLACES[0].1).unwrap().center();
        let (mut points, mut places) = (vec![start], vec![(PLACES[0].0, 0.0)]);
        for pair in PLACES.windows(2) {
            let ids = [pair[0].1, pair[1].1].map(SurfaceId::from_name);
            // The crossing is the only way on from the court that is not the way back.
            let onward = |p: &strate_core::surface::Portal| {
                let name = |id| map.surface(id).unwrap().name.as_str();
                pair[0].0 != "Terraced court" || !name(p.a).starts_with("passage/")
            };
            let route = shortest_route(map, ids[0], ids[1], onward).expect("the loop is closed");
            points.extend(route.waypoints[1..].iter().copied());
            places.push((pair[1].0, length(&points)));
        }
        Self { points, places }
    }

    fn at(&self, distance: f32) -> Vec3 {
        let mut left = distance;
        for pair in self.points.windows(2) {
            let step = pair[0].xz().distance(pair[1].xz());
            if left <= step && step > 0.0 {
                return pair[0].lerp(pair[1], left / step);
            }
            left -= step;
        }
        *self.points.last().unwrap()
    }

    /// Meters climbed and meters descended.
    fn climbs(&self) -> [f32; 2] {
        let rises = self.points.windows(2).map(|p| p[1].y - p[0].y);
        rises.fold([0.0; 2], |[up, down], r| [up + r.max(0.0), down + (-r).max(0.0)])
    }
}

fn length(points: &[Vec3]) -> f32 {
    points.windows(2).map(|p| p[0].xz().distance(p[1].xz())).sum()
}

/// Lowest solid over a point of the ground, within reach of a tall passage.
fn ceiling(district: &District, feet: Vec3, reach: f32) -> Option<f32> {
    let (from, to) = (feet + Vec3::Y * BODY.step, feet + Vec3::Y * reach);
    let hits = district.structure.parts().filter_map(|p| p.shape.crossing(from, to, 0.0));
    hits.map(|ends| from.lerp(to, ends[0]).y).reduce(f32::min)
}

pub fn sheets(district: &District) -> Vec<(&'static str, String)> {
    let walk = Walk::around(district);
    let mut out =
        vec![("relief-plan", plan(district, &walk)), ("relief-profile", profile(district, &walk))];
    out.extend(CUTS.iter().map(|cut| (cut.file, section(district, cut))));
    out
}

/// From deep blue to warm sand, by elevation.
fn tint(level: f32) -> String {
    let t = ((level + 7.2) / 10.8).clamp(0.0, 1.0);
    let mix = |a: f32, b: f32| (a + (b - a) * t).round() as u8;
    format!("#{:02x}{:02x}{:02x}", mix(92.0, 250.0), mix(140.0, 206.0), mix(186.0, 140.0))
}

fn plan(district: &District, walk: &Walk) -> String {
    let mut sheet = Sheet::new([-46.0, -113.0], [4.0, -58.0], false);
    for part in district.structure.parts() {
        // Ground and decks high above would cover everything.
        let bounds = part.shape.bounds();
        let wall = matches!(part.role, Role::Volume | Role::Column) && bounds.max.y > -8.0;
        let Some(outline) = part.shape.footprint().filter(|_| wall) else { continue };
        let fill = if part.role == Role::Column { SOLID } else { CLOSED };
        sheet.area(&outline, &format!(r#"fill="{fill}""#));
    }
    let mut floors: Vec<&Surface> = district.map.surfaces().iter().filter(|s| ours(s)).collect();
    floors.sort_by(|a, b| a.elevation_range().1.total_cmp(&b.elevation_range().1));
    for floor in &floors {
        let (low, high) = floor.elevation_range();
        let fill = tint(low.midpoint(high));
        let style = format!(r#"fill="{fill}" stroke="{INK}" stroke-width="0.7""#);
        sheet.area(&floor.boundary, &style);
        // Steps, across the way down.
        let gradient = floor.gradient();
        if gradient.length() > STAIRS.gradient {
            let steps = ((high - low) / 0.17).round();
            let center = floor.boundary.center();
            for k in 1..steps as u32 {
                let along = gradient.normalize();
                let level = low + (high - low) * k as f32 / steps;
                let middle = center + along * (level - floor.height_at(center)) / gradient.length();
                let half = along.perp() * 1.1;
                let line = format!(r#"stroke="{INK}" stroke-width="0.5""#);
                sheet.line(middle - half, middle + half, &line);
            }
        }
    }
    let conduit = SHORTCUT.map(SurfaceId::from_name);
    let short = shortest_route(&district.map, conduit[0], conduit[1], |_| true).unwrap();
    let red = format!(r#"stroke="{DIMENSION}" stroke-width="2.2""#);
    for pair in short.waypoints.windows(2) {
        sheet.line(pair[0].xz(), pair[1].xz(), &format!(r#"{red} stroke-dasharray="5 4""#));
    }
    for pair in walk.points.windows(2) {
        sheet.line(pair[0].xz(), pair[1].xz(), &red);
    }
    let mut written: Vec<Vec2> = Vec::new();
    for floor in floors.iter().rev().filter(|f| f.is_flat()) {
        let center = floor.boundary.center();
        if written.iter().all(|other| other.distance(center) > 2.4) {
            let level = format!("{:+.2}", floor.elevation_range().0);
            sheet.text(center, 10.0, "middle", INK, &level);
            written.push(center);
        }
    }
    for (label, name) in &PLACES[..6] {
        let center = district.map.surface_named(name).unwrap().boundary.center();
        sheet.text(center - Vec2::Y * 1.3, 12.0, "middle", DIMENSION, label);
    }
    for (label, at) in [("The Sink, −27", [-22.0, -88.0]), ("Conduit", [-30.0, -74.4])] {
        sheet.text(at.into(), 12.0, "middle", INK, label);
    }
    let note = "Floors by elevation, higher ones on top. North is up. Solid red: the walk. Dashed: \
                the shortcut.";
    let (low, high) = (tint(-7.2), tint(3.6));
    let key =
        [(low.as_str(), "−7.2 m"), (high.as_str(), "+3.6 m"), (CLOSED, "masses"), (SOLID, "piers")];
    sheet.finish("Streets on relief", note, &key)
}

fn profile(district: &District, walk: &Walk) -> String {
    const STEP: f32 = 0.1;
    const REACH: f32 = 9.0;
    let total = length(&walk.points);
    // Distances are drawn at half of their size, so that the whole walk fits on a sheet.
    let flat = |d: f32, y: f32| Vec2::new(d * 0.5, y);
    let mut sheet = Sheet::new([0.0, -10.0], [total * 0.5, 16.0], true);
    let count = (total / STEP) as u32;
    for i in 0..count {
        let d = i as f32 * STEP;
        let feet = walk.at(d + STEP * 0.5);
        let block = |low: f32, high: f32| {
            strate_core::geometry::ConvexPolygon::rect(flat(d, low), flat(d + STEP * 1.1, high))
        };
        let over = ceiling(district, feet, REACH);
        let (top, fill) = over.map_or((feet.y + REACH, SKY), |y| (y, INDOORS));
        sheet.area(&block(feet.y, top), &format!(r#"fill="{fill}" fill-opacity="0.55""#));
        if over.is_some() {
            sheet.area(&block(top, feet.y + REACH), &format!(r#"fill="{CLOSED}""#));
        }
        sheet.area(&block(-10.0, feet.y), &format!(r#"fill="{SOLID}""#));
    }
    let (mut from, mut labeled) = (0.0, (-10.0, String::new()));
    for pair in walk.points.windows(2) {
        let run = pair[0].xz().distance(pair[1].xz());
        let grade = (pair[1].y - pair[0].y) / run.max(1e-3);
        let to = from + run;
        let style = r##"stroke="#d9480f" stroke-width="2.4""##;
        sheet.line(flat(from, pair[0].y), flat(to, pair[1].y), style);
        if grade.abs() > 0.02 && run > 1.6 {
            let middle = flat(from + run * 0.5, pair[0].y.midpoint(pair[1].y) - 0.9);
            let label = format!("{:.0} %", grade.abs() * 100.0);
            // A turn cuts a slope in two. One label is enough for both.
            if label != labeled.1 || middle.x - labeled.0 > 6.0 {
                sheet.text(middle, 9.0, "middle", INK, &label);
                labeled = (middle.x, label);
            }
        }
        from = to;
    }
    for (i, &(label, d)) in walk.places.iter().enumerate() {
        let feet = walk.at(d);
        let high = 13.4 + (i % 2) as f32 * 1.3;
        let style = format!(r#"stroke="{DIMENSION}" stroke-width="0.8" stroke-dasharray="3 3""#);
        sheet.line(flat(d, feet.y), flat(d, high - 0.5), &style);
        let anchor = if i == 0 {
            "start"
        } else if i == 6 {
            "end"
        } else {
            "middle"
        };
        let text = format!("{label} {:+.2}", feet.y);
        sheet.text(flat(d, high), 11.0, anchor, DIMENSION, &text);
    }
    let [up, down] = walk.climbs();
    let note = format!(
        "{total:.0} m around, {up:.1} m up and {down:.1} m down. Lengths at half scale. Open way drawn \
         {REACH:.0} m high."
    );
    let key = [(SKY, "open"), (INDOORS, "covered"), (CLOSED, "overhead")];
    sheet.finish("Profile of the walk, from the street bend and back", &note, &key)
}

pub fn report(district: &District) -> String {
    let District { map, structure, .. } = district;
    let walk = Walk::around(district);
    let mut out = String::from("## Walk\n\n");
    let [up, down] = walk.climbs();
    let heights = walk.points.iter().map(|p| p.y);
    let low = heights.clone().fold(f32::MAX, f32::min);
    let high = heights.fold(f32::MIN, f32::max);
    let tops = structure.parts().filter(|p| p.shape.center.z < NORTH_OF).map(|p| p.shape.bounds());
    let (bottom, top) =
        tops.fold((f32::MAX, f32::MIN), |(a, b), p| (a.min(p.min.y), b.max(p.max.y)));
    let _ = writeln!(out, "- {:.0} m around", length(&walk.points));
    let _ = writeln!(out, "- walkable range {:.2} m, from {low:.2} to {high:.2}", high - low);
    let _ = writeln!(out, "- {up:.2} m climbed and {down:.2} m descended");
    let _ = writeln!(out, "- solids from {bottom:.1} to {top:.1}");
    let way = |names: [&str; 2], open: bool| {
        let ids = names.map(SurfaceId::from_name);
        let gate = [id("conduit/third"), id("conduit/head")];
        let through = |p: &strate_core::surface::Portal| {
            open || ![[gate[0], gate[1]], [gate[1], gate[0]]].contains(&[p.a, p.b])
        };
        shortest_route(map, ids[0], ids[1], through).unwrap().length
    };
    let _ = writeln!(
        out,
        "- shortcut: {:.0} m from the passage to the service stair, {:.0} m with its gate closed",
        way(SHORTCUT, true),
        way(SHORTCUT, false)
    );
    let _ = writeln!(out, "\n## Places\n\n| Place | Along the walk | Elevation |\n|---|---|---|");
    for &(label, d) in &walk.places {
        let _ = writeln!(out, "| {label} | {d:.0} m | {:+.2} |", walk.at(d).y);
    }
    let _ = writeln!(
        out,
        "\n## Ways\n\n| Floor | From | To | Grade | Width | Headroom |\n|---|---|---|---|---|---|"
    );
    for floor in map.surfaces().iter().filter(|s| ours(s)) {
        let (low, high) = floor.elevation_range();
        let width =
            map.exits(floor.id).map(|p| clear_opening(structure, p, PUBLIC.height, BODY.step));
        let width = width.map(|w| w.width).fold(f32::MAX, f32::min);
        let over = headroom(structure, map, floor, BODY.step, STAIRS.edging);
        let over = if over < 12.0 { format!("{over:.2}") } else { "open".into() };
        let grade = floor.gradient().length() * 100.0;
        let _ = writeln!(
            out,
            "| {} | {high:+.2} | {low:+.2} | {grade:.0} % | {width:.2} | {over} |",
            floor.name
        );
    }
    let _ = writeln!(
        out,
        "\n## Flights\n\n| Flight | Rise | Risers | Tread | Width | Headroom |\n|---|---|---|---|---|---|"
    );
    for f in flights(structure, map, &STAIRS) {
        if map.surface_named(&f.name).is_some_and(ours) {
            let _ = writeln!(
                out,
                "| {} | {:.2} | {} | {:.2} | {:.2} | {:.2} |",
                f.name, f.rise, f.risers, f.tread, f.width, f.headroom
            );
        }
    }
    let _ = writeln!(out, "\n{} parts, {} floors", structure.parts().count(), map.surfaces().len());
    out
}

fn id(name: &str) -> SurfaceId {
    SurfaceId::from_name(name)
}
