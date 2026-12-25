//! The city around the routes. Buildings lean on one another and are carved by the paths.
//!
//! Every choice derives from the name of a building, so editing one leaves the others alone.

use strate_core::structure::Role;

use crate::district::GROUND;
use crate::site::{Site, Span, vary};

const OWNER: &str = "city/";

/// Plan center, plan size, top of the first building, and top of what was added to it.
type Lot = (&'static str, [f32; 2], [f32; 2], f32, f32);

/// Buildings that share walls with the docks. Heights stay low to the south and east,
/// where they would stand between the player camera and the paths.
const LOTS: &[Lot] = &[
    ("west/terraces", [-36.0, 7.0], [11.0, 13.0], 12.0, 22.0),
    ("west/hall", [-34.6, 18.0], [10.0, 9.0], 9.0, 15.0),
    ("west/corner", [-37.0, 29.5], [12.0, 12.0], 3.0, 10.0),
    ("inner/shed", [-15.8, 5.2], [4.6, 8.0], 8.0, 13.0),
    ("inner/slab", [-9.6, 4.0], [5.4, 9.0], 9.0, 12.0),
    ("inner/pier-house", [-7.0, 14.2], [6.0, 5.4], 1.6, 4.6),
    ("inner/pump-tower", [-2.6, -10.8], [4.2, 9.0], 8.0, 15.0),
    ("inner/yard", [7.4, -19.4], [4.0, 5.0], 0.4, 1.2),
    ("north/warehouse", [-12.0, -31.4], [11.0, 11.0], 18.0, 25.0),
    ("north/slender", [-21.6, -34.0], [7.0, 9.0], 14.0, 30.0),
    ("north/stack", [0.4, -40.6], [13.0, 9.0], 13.0, 23.0),
    ("north/tower", [11.4, -41.0], [9.0, 10.0], 19.0, 33.0),
    ("north/block", [23.0, -42.0], [14.0, 12.0], 12.0, 20.0),
    ("north/corner", [36.4, -36.6], [11.0, 14.0], 8.0, 17.0),
    ("south/warehouse", [-10.4, 29.0], [8.4, 7.0], 1.4, 5.4),
    ("south/lodge", [5.4, 25.8], [4.4, 3.4], 2.4, 5.0),
    ("south/kiosk", [-4.8, 27.0], [4.0, 4.0], 1.0, 3.4),
    ("inner/lane-house", [7.6, 0.2], [4.4, 5.0], -0.6, 1.8),
    ("inner/forecourt-house", [7.4, 13.6], [4.8, 5.2], 1.2, 4.2),
];

/// Whether a part belongs to the city. Its carved leftovers may be dropped.
pub fn owns(part: &str) -> bool {
    part.starts_with(OWNER)
}

pub fn build(site: &mut Site) {
    for lot in LOTS {
        building(site, *lot);
    }
    ledges(site);
    shaft(site);
    rim(site);
}

fn around([x, z]: [f32; 2], [w, d]: [f32; 2]) -> (Span, Span) {
    ([x - w * 0.5, x + w * 0.5], [z - d * 0.5, z + d * 0.5])
}

/// A plinth, an original building, and the later floors it carries.
fn building(site: &mut Site, (name, center, size, old, top): Lot) {
    let owner = format!("{OWNER}{name}");
    let pick = |what: &str| vary(&format!("{name}/{what}"));
    let (x, z) = around(center, size);
    let [w, d] = size;
    let foot = (old - 9.0).min(-6.0);
    site.owner(&owner, 0).mass("root", Role::Volume, x, z, [GROUND, foot]);

    let (bx, bz) = around(center, [w * 0.95, d * 0.95]);
    let storey = 3.2 + 1.2 * pick("storey");
    let bay = 1.7 + 1.1 * pick("bay");
    site.mass("body", Role::Volume, bx, bz, [foot, old]).facade(
        "skin",
        bx,
        bz,
        [foot, old],
        bay,
        storey,
    );
    // A stair core runs up one side, past the roof.
    let side = if pick("side") < 0.5 { -1.0 } else { 1.0 };
    let (cx, cz) =
        around([center[0] + side * w * 0.33, center[1] - d * 0.08], [w * 0.24, d * 0.62]);
    site.mass("core", Role::Volume, cx, cz, [foot, old + 0.9 + 1.4 * pick("core")]).mass(
        "cornice",
        Role::Slab,
        [x[0] - 0.2, x[1] + 0.35],
        [z[0] - 0.2, z[1] + 0.35],
        [old, old + 0.4],
    );
    roofscape(site, name, "roof", (bx, bz), old + 0.4, pick("clutter") * 0.6);
    if top - old < 1.5 {
        return;
    }

    // Later floors sit back from the edges, then a last addition sits off center.
    let shift = (pick("shift") - 0.5) * w * 0.18;
    let (ux, uz) = around([center[0] - shift, center[1] - d * 0.07], [w * 0.74, d * 0.72]);
    site.era(1);
    if pick("kind") < 0.24 && w.min(d) > 5.0 {
        let radius = w.min(d) * 0.4;
        site.drum("drum", Role::Volume, (center[0] - shift, center[1]), radius, [old + 0.4, top])
            .drum(
                "drum/lid",
                Role::Slab,
                (center[0] - shift, center[1]),
                radius + 0.3,
                [top, top + 0.4],
            );
        return;
    }
    site.mass("floors", Role::Volume, ux, uz, [old + 0.4, top])
        .facade("floors/skin", ux, uz, [old + 0.4, top], bay * 0.9, storey)
        .mass(
            "floors/roof",
            Role::Slab,
            [ux[0] - 0.3, ux[1] + 0.45],
            [uz[0] - 0.3, uz[1] + 0.45],
            [top, top + 0.35],
        );
    // A cantilevered bay marks the side that looks at the void.
    if top - old > 5.0 {
        let y = old + 2.2 + 2.0 * pick("oriel");
        let half = d * (0.14 + 0.08 * pick("oriel-width"));
        let oz = center[1] + (pick("oriel-place") - 0.5) * d * 0.3;
        site.mass(
            "oriel",
            Role::Volume,
            [ux[1] - 0.6, ux[1] + 1.1],
            [oz - half, oz + half],
            [y, y + 2.7],
        );
    }
    if top > 13.0 {
        site.era(3);
        let (px, pz) = around([center[0] + shift, center[1] - d * 0.1], [w * 0.5, d * 0.48]);
        let peak = top + 2.4 + 3.4 * pick("peak");
        site.mass("crown", Role::Volume, px, pz, [top + 0.35, peak]).mass(
            "crown/roof",
            Role::Slab,
            [px[0] - 0.3, px[1] + 0.3],
            [pz[0] - 0.3, pz[1] + 0.3],
            [peak, peak + 0.3],
        );
        roofscape(site, name, "summit", (px, pz), peak + 0.3, pick("summit"));
    }
    roofscape(site, name, "terrace", (ux, uz), top + 0.35, pick("terrace"));
}

/// Vents, tanks, and masts. Their presence and size depend on the building alone.
fn roofscape(site: &mut Site, name: &str, level: &str, (x, z): (Span, Span), y: f32, amount: f32) {
    let count = (amount * 5.0) as u32;
    for i in 0..count {
        let key = |what: &str| vary(&format!("{name}/{level}/{i}/{what}"));
        let (hw, hd) = (0.35 + 0.6 * key("w"), 0.35 + 0.6 * key("d"));
        let place =
            |s: Span, half: f32, t: f32| s[0] + half + (s[1] - s[0] - 2.0 * half).max(0.0) * t;
        let (cx, cz) = (place(x, hw, key("x")), place(z, hd, key("z")));
        let height = if key("mast") > 0.8 { 3.6 } else { 0.7 + 1.5 * key("h") };
        let thin = if height > 3.0 { 0.4 } else { 1.0 };
        site.trim(
            &format!("{level}/unit/{i}"),
            Role::Volume,
            [cx - hw * thin, cx + hw * thin],
            [cz - hd * thin, cz + hd * thin],
            [y, y + height],
        );
    }
}

/// Buttressed walls and shelves that make the edges of the docks look inhabited all the
/// way down.
fn ledges(site: &mut Site) {
    site.owner("city/south-wall", 0);
    for i in 0..7_u8 {
        let x = -12.0 + 4.0 * f32::from(i);
        let top = -1.8 - f32::from(i % 3);
        site.mass(
            &format!("buttress/{i}"),
            Role::Volume,
            [x - 0.7, x + 0.7],
            [33.5, 35.0],
            [GROUND, top],
        )
        .mass(
            &format!("cell/{i}"),
            Role::Volume,
            [x + 0.9, x + 3.1],
            [33.5, 35.4],
            [-17.0 - f32::from(i % 2) * 5.0, -12.0 - f32::from(i % 4)],
        );
    }
    for (i, y) in [-27.0, -15.0, -8.0, -3.0].into_iter().enumerate() {
        site.mass(&format!("course/{i}"), Role::Trim, [-14.0, 14.0], [33.5, 35.2], [y, y + 0.7]);
    }
    site.owner("city/east-wall", 1);
    for i in 0..10_u8 {
        let z = -24.0 + 5.4 * f32::from(i);
        let top = -1.0 - 1.5 * f32::from(i % 3);
        site.mass(
            &format!("buttress/{i}"),
            Role::Volume,
            [44.0, 45.6],
            [z - 0.7, z + 0.7],
            [GROUND, top],
        )
        .mass(
            &format!("cell/{i}"),
            Role::Volume,
            [44.0, 46.6],
            [z + 0.9, z + 4.3],
            [-24.0, -9.0 - 2.2 * f32::from(i % 4)],
        );
    }
    for (i, y) in [-23.0, -13.0, -6.0, -1.6].into_iter().enumerate() {
        site.mass(&format!("course/{i}"), Role::Trim, [44.0, 45.9], [-27.0, 27.0], [y, y + 0.7]);
    }
    // Shelves and pipes line the walls that face the central shaft.
    site.owner("city/shaft-wall", 0);
    for i in 0..6_u8 {
        let y = -10.0 - 6.2 * f32::from(i);
        let reach = 0.8 + 1.4 * vary(&format!("shelf/{i}"));
        let (a, b) =
            (2.0 + 3.0 * vary(&format!("shelf/{i}/a")), 11.0 + 5.0 * vary(&format!("shelf/{i}/b")));
        site.mass(&format!("shelf/east/{i}"), Role::Trim, [-reach, 0.0], [a, b], [y, y + 0.6])
            .mass(
                &format!("shelf/north/{i}"),
                Role::Trim,
                [-27.0, -8.0],
                [-3.0, -3.0 + reach],
                [y - 2.4, y - 1.9],
            )
            .mass(
                &format!("shelf/south/{i}"),
                Role::Trim,
                [-13.0, -2.0],
                [18.5 - reach, 18.5],
                [y - 1.2, y - 0.7],
            );
    }
    for (i, z) in [2.4, 6.8, 15.2].into_iter().enumerate() {
        site.mass(
            &format!("riser/{i}"),
            Role::Trim,
            [-0.7, 0.0],
            [z - 0.35, z + 0.35],
            [GROUND, -5.6],
        );
    }
    for i in 0..4_u8 {
        let x = -26.0 + 5.2 * f32::from(i);
        site.mass(
            &format!("pilaster/{i}"),
            Role::Trim,
            [x - 0.5, x + 0.5],
            [-3.0, -2.1],
            [GROUND, 3.0],
        );
    }
}

/// Older crossings far below. They keep the drop legible without closing it.
fn shaft(site: &mut Site) {
    site.owner("city/shaft", 0);
    for (i, (z, y, width)) in
        [(8.0, -19.0, 2.4), (13.6, -30.0, 3.4), (3.0, -37.0, 3.0)].into_iter().enumerate()
    {
        site.fill(
            &format!("viaduct/{i}"),
            Role::Beam,
            [-28.6, 0.0],
            [z - width * 0.5, z + width * 0.5],
            [y, y + 1.1],
        );
        for k in 0..3_u8 {
            let x = -21.0 + 7.4 * f32::from(k);
            site.fill(
                &format!("viaduct/{i}/pier/{k}"),
                Role::Column,
                [x - 0.7, x + 0.7],
                [z - 0.8, z + 0.8],
                [GROUND, y],
            );
        }
    }
    for (i, (z, y)) in [(5.6, -11.0), (11.0, -14.5)].into_iter().enumerate() {
        site.fill(
            &format!("main/{i}"),
            Role::Beam,
            [-28.6, 0.0],
            [z - 0.4, z + 0.4],
            [y - 0.4, y + 0.4],
        );
    }
    for i in 0..5_u8 {
        let key = |what: &str| vary(&format!("shaft/hut/{i}/{what}"));
        let (x, z) = (-25.0 + 5.0 * f32::from(i), 0.5 + 14.0 * key("z"));
        let half = 1.2 + 1.4 * key("size");
        site.mass(
            &format!("hut/{i}"),
            Role::Volume,
            [x - half, x + half],
            [z - half, z + half],
            [GROUND, GROUND + 5.0 + 11.0 * key("h")],
        );
    }
}

/// Large recessed masses behind the docks, and low roofs in front of them.
fn rim(site: &mut Site) {
    for i in 0..9_u8 {
        let u = -50.0 + 13.0 * f32::from(i);
        for (label, along_x) in [("north", true), ("west", false)] {
            let key = |what: &str| vary(&format!("rim/{label}/{i}/{what}"));
            let depth = -58.0 - 7.0 * key("depth");
            let (w, d) = (11.0 + 4.0 * key("w"), 10.0 + 6.0 * key("d"));
            let high = 10.0 + 28.0 * key("h");
            let (center, size) = if along_x { ([u, depth], [w, d]) } else { ([depth, u], [d, w]) };
            let (x, z) = around(center, size);
            let owner = format!("city/rim/{label}/{i}");
            // Ribs, bands, or both, so that neighbors never share one grid.
            let (bay, storey) = match (key("skin") * 4.0) as u32 {
                0 => (2.1, 17.0),
                1 => (7.0, 3.6),
                2 => (3.4, 9.0),
                _ => (4.6, 5.4),
            };
            site.owner(&owner, 0)
                .mass("mass", Role::Volume, x, z, [GROUND, high])
                .facade("skin", x, z, [-14.0, high], bay, storey)
                .mass(
                    "roof",
                    Role::Slab,
                    [x[0] - 0.4, x[1] + 0.6],
                    [z[0] - 0.4, z[1] + 0.6],
                    [high, high + 0.6],
                );
            let (sx, sz) = around(
                [center[0] + 1.6 * (key("a") - 0.5), center[1] - 1.4],
                [size[0] * 0.6, size[1] * 0.55],
            );
            let peak = high + 4.0 + 10.0 * key("peak");
            site.era(1).mass("upper", Role::Volume, sx, sz, [high + 0.6, peak]).facade(
                "upper/skin",
                sx,
                sz,
                [high + 0.6, peak],
                bay * 0.8,
                storey * 0.7,
            );
            roofscape(site, &owner, "summit", (sx, sz), peak, key("clutter"));
            // A lower wing steps toward the docks.
            let reach = 2.0 + 3.0 * key("wing");
            let half = 2.2 + 2.6 * key("wing-width");
            let shift = (key("wing-place") - 0.5) * 5.0;
            let (wx, wz) = if along_x {
                ([u + shift - half, u + shift + half], [z[1], z[1] + reach])
            } else {
                ([x[1], x[1] + reach], [u + shift - half, u + shift + half])
            };
            let wing = high * (0.35 + 0.4 * key("wing-height"));
            site.era(2).mass("wing", Role::Volume, wx, wz, [GROUND, wing]).mass(
                "wing/roof",
                Role::Slab,
                wx,
                [wz[0], wz[1] + 0.3],
                [wing, wing + 0.5],
            );
            roofscape(site, &owner, "wing", (wx, wz), wing + 0.5, key("wing-clutter"));
        }
        for (label, along_x) in [("south", true), ("east", false)] {
            let key = |what: &str| vary(&format!("rim/{label}/{i}/{what}"));
            let top = -9.0 - 17.0 * key("top");
            let (center, size) = if along_x {
                ([u, 44.0 + 3.0 * key("depth")], [12.0, 13.0])
            } else {
                ([54.5 + 3.0 * key("depth"), u], [13.0, 12.0])
            };
            let (x, z) = around(center, size);
            let owner = format!("city/rim/{label}/{i}");
            site.owner(&owner, 0).mass("mass", Role::Volume, x, z, [GROUND, top]).mass(
                "roof",
                Role::Slab,
                [x[0] - 0.3, x[1] + 0.3],
                [z[0] - 0.3, z[1] + 0.3],
                [top, top + 0.5],
            );
            roofscape(site, &owner, "roof", (x, z), top + 0.5, 0.5 + 0.5 * key("clutter"));
        }
    }
}
