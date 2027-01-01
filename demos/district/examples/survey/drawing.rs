//! Plans and sections, cut through the solids of the model.

use std::fmt::Write;

use district_demo::{CUT, District};
use glam::{Vec2, Vec3, Vec3Swizzles};
use strate_core::contract::Purpose;
use strate_core::geometry::{ConvexPolygon, OrientedBox};
use strate_core::structure::Role;

/// Pixels in a meter.
const SCALE: f32 = 11.0;
const MARGIN: f32 = 74.0;
const HEADER: f32 = 58.0;
const FOOTER: f32 = 46.0;

pub const INK: &str = "#1f2630";
pub const SOLID: &str = "#4b5563";
const LIGHT_SOLID: &str = "#94a0ae";
pub const CLOSED: &str = "#c3c9d1";
pub const WALKED: &str = "#f6c48c";
pub const INDOORS: &str = "#ee9b4b";
const RESERVED: &str = "#cfe0f3";
const SHAFT: &str = "#cdbfe6";
pub const SKY: &str = "#eef4ea";
pub const DIMENSION: &str = "#b42318";

/// A drawing in meters. `v` grows upward or southward depending on the sheet.
pub struct Sheet {
    body: String,
    low: Vec2,
    high: Vec2,
    /// Elevations grow upward, a plan shows north at the top.
    upward: bool,
}

impl Sheet {
    pub fn new(low: [f32; 2], high: [f32; 2], upward: bool) -> Self {
        Self { body: String::new(), low: low.into(), high: high.into(), upward }
    }

    fn at(&self, p: Vec2) -> Vec2 {
        let v = if self.upward { self.high.y - p.y } else { p.y - self.low.y };
        Vec2::new(MARGIN + (p.x - self.low.x) * SCALE, HEADER + v * SCALE)
    }

    fn window(&self) -> ConvexPolygon {
        ConvexPolygon::rect(self.low, self.high)
    }

    pub fn area(&mut self, shape: &ConvexPolygon, style: &str) {
        let Some(shape) = shape.intersection(&self.window()) else { return };
        let points = shape.points().iter().map(|p| self.at(*p));
        let points: Vec<String> = points.map(|p| format!("{:.1},{:.1}", p.x, p.y)).collect();
        let _ = writeln!(self.body, r#"<polygon points="{}" {style}/>"#, points.join(" "));
    }

    pub fn line(&mut self, a: Vec2, b: Vec2, style: &str) {
        let (a, b) = (self.at(a), self.at(b));
        let _ = writeln!(
            self.body,
            r#"<line x1="{:.1}" y1="{:.1}" x2="{:.1}" y2="{:.1}" {style}/>"#,
            a.x, a.y, b.x, b.y
        );
    }

    pub fn text(&mut self, at: Vec2, size: f32, anchor: &str, fill: &str, text: &str) {
        let p = self.at(at);
        let y = p.y + size * 0.35;
        let _ = writeln!(
            self.body,
            r##"<text x="{:.1}" y="{y:.1}" font-size="{size}" text-anchor="{anchor}" fill="{fill}" stroke="#ffffff" stroke-width="2.5" paint-order="stroke">{text}</text>"##,
            p.x
        );
    }

    /// A dimension line between two points, `off` meters away from them.
    fn dimension(&mut self, a: Vec2, b: Vec2, off: Vec2) {
        let (from, to) = (a + off, b + off);
        let style = format!(r#"stroke="{DIMENSION}" stroke-width="1""#);
        let tick = off.normalize_or(Vec2::Y) * 0.4;
        self.line(from, to, &style);
        self.line(from - tick, from + tick, &style);
        self.line(to - tick, to + tick, &style);
        let middle = from.midpoint(to);
        let label = format!("{:.2} m", a.distance(b)).replace(".00 m", " m");
        self.text(middle, 11.0, "middle", DIMENSION, &label);
    }

    fn figure(&mut self, feet: Vec2) {
        let style = r##"fill="#d9480f""##;
        let block = |x: [f32; 2], y: [f32; 2]| {
            ConvexPolygon::rect(feet + Vec2::new(x[0], y[0]), feet + Vec2::new(x[1], y[1]))
        };
        self.area(&block([-0.25, 0.25], [0.0, 1.45]), style);
        self.area(&block([-0.14, 0.14], [1.5, 1.8]), style);
    }

    pub fn finish(self, title: &str, note: &str, key: &[(&str, &str)]) -> String {
        let size = (self.high - self.low) * SCALE;
        // The key of a narrow sheet reaches further than its drawing.
        let wide = |label: &str| 34.0 + 6.6 * label.len() as f32;
        let legend: f32 = key.iter().map(|(_, label)| wide(label)).sum();
        let width = (size.x + 2.0 * MARGIN).max(legend + MARGIN);
        let height = size.y + HEADER + FOOTER;
        let mut out = format!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {width:.0} {height:.0}" font-family="system-ui, sans-serif">
<rect width="100%" height="100%" fill="#ffffff"/>
<text x="{MARGIN}" y="24" font-size="17" font-weight="600" fill="{INK}">{title}</text>
<text x="{MARGIN}" y="42" font-size="12" fill="{INK}">{note}</text>
"##
        );
        out.push_str(&self.body);
        let (mut x, y) = (MARGIN, height - 18.0);
        for (color, label) in key {
            let _ = writeln!(
                out,
                r##"<rect x="{x:.0}" y="{:.0}" width="12" height="12" fill="{color}" stroke="{INK}" stroke-width="0.5"/><text x="{:.0}" y="{y:.0}" font-size="12" fill="{INK}">{label}</text>"##,
                y - 10.0,
                x + 17.0
            );
            x += wide(label);
        }
        out.push_str("</svg>\n");
        out
    }
}

/// Section of a box by a plane perpendicular to an axis, in the two other axes.
fn slice(solid: &OrientedBox, axis: usize, at: f32) -> Option<ConvexPolygon> {
    let flat = |p: Vec3| if axis == 0 { Vec2::new(p.z, p.y) } else { Vec2::new(p.x, p.y) };
    let flat = |p: Vec3| if axis == 1 { p.xz() } else { flat(p) };
    let corners = solid.corners();
    if solid.is_axis_aligned() {
        let reach = corners.iter().map(|c| c[axis]);
        let (low, high) = reach.fold((f32::MAX, f32::MIN), |(a, b), v| (a.min(v), b.max(v)));
        let ends = corners.iter().map(|c| flat(*c));
        let ends = ends.fold((Vec2::MAX, Vec2::MIN), |(a, b), p| (a.min(p), b.max(p)));
        return (low < at && at < high).then(|| ConvexPolygon::rect(ends.0, ends.1));
    }
    let mut points = Vec::new();
    for (i, a) in corners.iter().enumerate() {
        for b in &corners[i + 1..] {
            let (from, to) = (a[axis] - at, b[axis] - at);
            if from * to < 0.0 {
                points.push(flat(a.lerp(*b, from / (from - to))));
            }
        }
    }
    ConvexPolygon::hull(points)
}

fn solids(sheet: &mut Sheet, district: &District, axis: usize, at: f32) {
    for part in district.structure.parts() {
        if axis == 1 && (part.surface.is_some() || part.role == Role::Foundation) {
            continue;
        }
        let Some(cut) = slice(&part.shape, axis, at) else { continue };
        let fill = match part.role {
            Role::Trim => LIGHT_SOLID,
            Role::Volume | Role::Foundation => CLOSED,
            _ => SOLID,
        };
        sheet.area(&cut, &format!(r#"fill="{fill}""#));
    }
}

fn short(name: &str) -> &str {
    name.split_once('/').map_or(name, |(_, rest)| rest)
}

struct Plan {
    file: &'static str,
    title: &'static str,
    floor: f32,
    /// Buildings with their outer dimensions, and where to write them: below the north face and
    /// east of the west one, in meters.
    measured: &'static [(&'static str, f32, f32)],
    /// Walkways with their clear width.
    widths: &'static [&'static str],
}

const PLANS: &[Plan] = &[
    Plan {
        file: "plan-street",
        title: "Lower street, 0.00 m",
        floor: 0.0,
        measured: &[("residence", -1.6, 1.4), ("infill", -1.6, 7.0), ("kiosk", 4.4, 5.0)],
        widths: &["low/street", "low/passage", "low/narrow", "low/yard"],
    },
    Plan {
        file: "plan-first",
        title: "First storey, +3.40 m",
        floor: 3.4,
        measured: &[("residence", -1.6, 1.4)],
        widths: &["residence/gallery", "residence/flat/living"],
    },
    Plan {
        file: "plan-wash-house",
        title: "Wash house, +10.20 m",
        floor: 10.2,
        measured: &[("residence", -1.6, 1.4)],
        widths: &["residence/wash-house"],
    },
    Plan {
        file: "plan-upper-street",
        title: "Upper street, +17.00 m",
        floor: 17.0,
        measured: &[("residence", -1.6, 1.4), ("bridge", 6.8, 12.2)],
        widths: &["high/forecourt", "high/passage", "high/south"],
    },
];

const WEST: f32 = -46.0;
const EAST: f32 = 48.0;
const NORTH: f32 = -50.0;
const SOUTH: f32 = 28.0;

fn plan(district: &District, plan: &Plan) -> String {
    let mut sheet = Sheet::new([WEST, NORTH], [EAST, SOUTH], false);
    let level = plan.floor + CUT;
    // The same storey, however its floor steps.
    let same = |y: f32| (y - plan.floor).abs() < 1.75;
    for reserve in &district.program.reserves {
        if reserve.base <= level && level < reserve.top() {
            let fill = match reserve.purpose {
                Purpose::Interior => RESERVED,
                Purpose::Shaft => SHAFT,
                Purpose::Void => SKY,
            };
            sheet.area(&reserve.outline, &format!(r#"fill="{fill}""#));
        }
    }
    for surface in district.map.surfaces() {
        let (low, high) = surface.elevation_range();
        if !same(low) || high > level + 0.6 {
            continue;
        }
        let indoors = district.spaces.of_floor(surface.id).is_some_and(|s| s.height.is_finite());
        let fill = if indoors { INDOORS } else { WALKED };
        let style = format!(r##"fill="{fill}" stroke="#ffffff" stroke-width="0.6""##);
        sheet.area(&surface.boundary, &style);
    }
    solids(&mut sheet, district, 1, level);
    for reserve in &district.program.reserves {
        let inside = reserve.base <= level && level < reserve.top();
        let center = reserve.outline.center();
        let drawn = sheet.window().contains(center, 0.0) && reserve.outline.area() > 30.0;
        if inside && reserve.purpose == Purpose::Interior && drawn {
            let area = format!("{:.0} m²", reserve.outline.area());
            sheet.text(center, 10.0, "middle", "#3b5b80", &area);
        }
    }
    for space in district.spaces.iter() {
        let center = space.outline.center();
        let level = space.floor_at(&district.map, center).map(|(_, y)| y);
        if level.is_some_and(same) && space.outline.area() > 26.0 {
            let name = short(&space.name);
            sheet.text(center - Vec2::Y * 1.4, 10.0, "middle", INK, name);
        }
    }
    for envelope in &district.program.envelopes {
        for outline in envelope.plan_at(level) {
            let style = format!(r#"fill="none" stroke="{INK}" stroke-width="1.6""#);
            sheet.area(outline, &style);
            let measured = plan.measured.iter().find(|m| m.0 == envelope.name);
            if let Some(&(_, south, east)) = measured {
                let (low, high) = outline.bounds();
                sheet.dimension(low, Vec2::new(high.x, low.y), Vec2::Y * south);
                sheet.dimension(low, Vec2::new(low.x, high.y), Vec2::X * east);
            }
        }
    }
    for name in plan.widths {
        let surface = district.map.surface_named(name).expect("a floor of the layout");
        let (low, high) = surface.boundary.bounds();
        let (center, size) = (low.midpoint(high), high - low);
        let (a, b) = if size.x < size.y {
            (Vec2::new(low.x, center.y), Vec2::new(high.x, center.y))
        } else {
            (Vec2::new(center.x, low.y), Vec2::new(center.x, high.y))
        };
        sheet.dimension(a, b, Vec2::ZERO);
        if district.spaces.of_floor(surface.id).is_none() {
            sheet.text(center + Vec2::Y * 1.7, 10.0, "middle", INK, short(name));
        }
    }
    let note = format!("Cut {CUT} m above the floor. North is up. x from {WEST} to {EAST} m.");
    sheet.finish(plan.title, &note, KEY)
}

const KEY: &[(&str, &str)] = &[
    (WALKED, "open ground"),
    (INDOORS, "accessible room"),
    (RESERVED, "reserved interior"),
    (SHAFT, "shaft"),
    (SKY, "protected void"),
    (SOLID, "structure"),
    (LIGHT_SOLID, "infill and trim"),
    (CLOSED, "closed volume or ground"),
];

pub struct Cut {
    pub file: &'static str,
    pub title: &'static str,
    /// Axis perpendicular to the cut, and its position.
    pub axis: usize,
    pub at: f32,
    pub span: [f32; 2],
    pub height: [f32; 2],
    /// Positions of a person for scale, and the floor each stands on.
    pub figures: &'static [(f32, &'static str)],
}

const CUTS: &[Cut] = &[
    Cut {
        file: "section-north-south",
        title: "Through the entrance hall and the first stair, x = 3 m, looking west",
        axis: 0,
        at: 3.0,
        span: [-48.0, 30.0],
        height: [-3.0, 40.0],
        figures: &[
            (-36.0, "court/floor"),
            (-10.0, "residence/hall"),
            (-17.6, "residence/first/2"),
            (3.4, "low/street"),
            (9.6, "high/south"),
        ],
    },
    Cut {
        file: "section-east-west",
        title: "Through both stairs, the upper street and the works, z = −17.6 m, looking north",
        axis: 2,
        at: -17.6,
        span: [-84.0, 36.0],
        height: [-3.0, 40.0],
        figures: &[
            (-34.0, "works/floor"),
            (-16.6, "low/passage"),
            (-17.0, "high/forecourt"),
            (-4.0, "residence/wash-house"),
            (3.4, "residence/first/1"),
        ],
    },
];

pub fn section(district: &District, cut: &Cut) -> String {
    let mut sheet = Sheet::new([cut.span[0], cut.height[0]], [cut.span[1], cut.height[1]], true);
    // Where a plan outline meets the cut.
    let extent = |outline: &ConvexPolygon| {
        let across = if cut.axis == 0 { 0 } else { 1 };
        let crossings = outline.edges().filter_map(|(a, b)| {
            let (from, to) = (a[across] - cut.at, b[across] - cut.at);
            (from * to < 0.0).then(|| a.lerp(b, from / (from - to))[1 - across])
        });
        let ends = crossings.fold([f32::MAX, f32::MIN], |[a, b], v| [a.min(v), b.max(v)]);
        (ends[0] < ends[1]).then_some(ends)
    };
    for reserve in &district.program.reserves {
        let fill = match reserve.purpose {
            Purpose::Interior => RESERVED,
            Purpose::Shaft => SHAFT,
            Purpose::Void => SKY,
        };
        if let Some([a, b]) = extent(&reserve.outline) {
            let block =
                ConvexPolygon::rect(Vec2::new(a, reserve.base), Vec2::new(b, reserve.top()));
            sheet.area(&block, &format!(r#"fill="{fill}""#));
        }
    }
    for space in district.spaces.iter().filter(|s| s.height.is_finite()) {
        for surface in space.floors.iter().filter_map(|id| district.map.surface(*id)) {
            if let Some([a, b]) = extent(&surface.boundary) {
                let (low, _) = surface.elevation_range();
                let top = low + space.height;
                let block = ConvexPolygon::rect(Vec2::new(a, low), Vec2::new(b, top));
                sheet.area(&block, &format!(r#"fill="{INDOORS}" fill-opacity="0.45""#));
            }
        }
    }
    solids(&mut sheet, district, cut.axis, cut.at);
    let mut levels: Vec<f32> = Vec::new();
    for surface in district.map.surfaces() {
        let Some([a, b]) = extent(&surface.boundary) else { continue };
        let height = |v: f32| {
            let p = if cut.axis == 0 { Vec2::new(cut.at, v) } else { Vec2::new(v, cut.at) };
            surface.height_at(p)
        };
        let (from, to) = (Vec2::new(a, height(a)), Vec2::new(b, height(b)));
        sheet.line(from, to, r##"stroke="#d9480f" stroke-width="2.6""##);
        if surface.is_flat() && b - a > 1.0 {
            levels.push(height(a));
        }
    }
    levels.sort_by(f32::total_cmp);
    levels.dedup_by(|a, b| (*a - *b).abs() < 0.3);
    for level in levels {
        let edge = Vec2::new(cut.span[0], level);
        let style = r##"stroke="#d9480f" stroke-width="0.6" stroke-dasharray="3 4""##;
        sheet.line(edge, Vec2::new(cut.span[1], level), style);
        sheet.text(edge - Vec2::X * 0.4, 11.0, "end", INK, &format!("{level:+.2}"));
    }
    for &(v, name) in cut.figures {
        let floor = district.map.surface_named(name).expect("a floor of the layout");
        let p = if cut.axis == 0 { Vec2::new(cut.at, v) } else { Vec2::new(v, cut.at) };
        sheet.figure(Vec2::new(v, floor.height_at(p)));
    }
    let note =
        "Orange lines are walkways, with their elevation on the left. Figures are 1.80 m tall.";
    let key = [&[(INDOORS, "accessible room")], &KEY[2..]].concat();
    sheet.finish(cut.title, note, &key)
}

/// File names and contents.
pub fn sheets(district: &District) -> Vec<(&'static str, String)> {
    let plans = PLANS.iter().map(|p| (p.file, plan(district, p)));
    plans.chain(CUTS.iter().map(|c| (c.file, section(district, c)))).collect()
}
