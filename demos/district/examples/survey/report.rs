//! What the section holds, in tables.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;

use district_demo::{BODY, District, PUBLIC, STAIRS};
use strate_core::contract::{
    Account, Envelope, Purpose, account, clear_opening, flights, headroom, measure,
};
use strate_core::routes::{reachable, shortest_route};
use strate_core::structure::Role;
use strate_core::surface::Surface;

use crate::drawing::CUT;

const SPACING: f32 = 0.25;

/// Finished floors of a building: its reserved rooms, and every flat room one can enter.
fn floors(district: &District, envelope: &Envelope) -> Vec<f32> {
    let kept = district.program.reserves.iter().filter(|r| {
        r.purpose == Purpose::Interior && r.owner.as_deref() == Some(envelope.name.as_str())
    });
    // Landings and catwalks are no storeys.
    let least = 0.03 * envelope.tiers[0].outline.area();
    let rooms = district.map.surfaces().iter().filter(|s| {
        let landing = s.name.ends_with("/half");
        s.is_flat() && !landing && s.boundary.area() > least && inside(envelope, s)
    });
    let mut out: Vec<f32> =
        kept.map(|r| r.base).chain(rooms.map(|s| s.elevation_range().0)).collect();
    out.sort_by(f32::total_cmp);
    out.dedup_by(|a, b| (*a - *b).abs() < 0.5);
    out
}

fn inside(envelope: &Envelope, surface: &Surface) -> bool {
    let level = surface.center().y + 0.5;
    let shared = |outline| surface.boundary.intersection(outline).map_or(0.0, |s| s.area());
    envelope.plan_at(level).map(shared).sum::<f32>() > 0.5 * surface.boundary.area().min(40.0)
}

fn sum(parts: &[Account]) -> Account {
    parts.iter().fold(Account::default(), |a, b| Account {
        gross: a.gross + b.gross,
        structure: a.structure + b.structure,
        walkable: a.walkable + b.walkable,
        reserved: a.reserved + b.reserved,
        shafts: a.shafts + b.shafts,
        voids: a.voids + b.voids,
        unassigned: a.unassigned + b.unassigned,
    })
}

fn row(out: &mut String, label: &str, a: &Account) {
    let _ = writeln!(
        out,
        "| {label} | {:.0} | {:.0} | {:.0} | {:.0} | {:.0} | {:.0} | {:.0} |",
        a.gross, a.structure, a.walkable, a.reserved, a.shafts, a.voids, a.unassigned
    );
}

pub fn write(district: &District) -> String {
    let District { map, structure, spaces, program, .. } = district;
    let mut out = String::new();
    let open = reachable(map, district.spawn().surface, |_| true);

    // Buildings that can be entered, then those that only keep room.
    let entered = |e: &Envelope| {
        spaces.iter().any(|s| {
            let floor = |id| map.surface(id).is_some_and(|f| open.contains(&f.id) && inside(e, f));
            s.height.is_finite() && s.floors.iter().any(|id| floor(*id))
        })
    };
    let doors: BTreeSet<&str> = program.entrances.iter().map(|e| e.owner.as_str()).collect();
    let visitable: Vec<&Envelope> = program
        .envelopes
        .iter()
        .filter(|e| doors.contains(e.name.as_str()) && entered(e))
        .collect();
    let interiors: Vec<_> =
        program.reserves.iter().filter(|r| r.purpose == Purpose::Interior).collect();
    let usable: f32 = interiors.iter().map(|r| measure(structure, r, SPACING).usable).sum();
    let lowest = interiors.iter().map(|r| measure(structure, r, SPACING).clear_height);
    let lowest = lowest.fold(f32::INFINITY, f32::min);
    let stairs = |name: &str| name.contains("/first/") || name.contains("/second/");
    let stairs = |name: &str| stairs(name) || name.contains("/stairs/");
    let rooms: Vec<&str> = spaces
        .iter()
        .filter(|s| s.height.is_finite() && s.outline.area() > 8.0 && !stairs(&s.name))
        .filter(|s| {
            let floor =
                |id| map.surface(id).is_some_and(|f| visitable.iter().any(|e| inside(e, f)));
            s.floors.iter().any(|id| floor(*id))
        })
        .map(|s| s.name.as_str())
        .collect();
    let names: Vec<&str> = visitable.iter().map(|e| e.name.as_str()).collect();
    let mut roles: BTreeMap<String, usize> = BTreeMap::new();
    for part in structure.parts() {
        *roles.entry(format!("{:?}", part.role)).or_default() += 1;
    }
    let voids = program.reserves.iter().filter(|r| r.purpose == Purpose::Void).count();
    let shafts = program.reserves.iter().filter(|r| r.purpose == Purpose::Shaft).count();
    let closed = structure.parts().filter(|p| p.role == Role::Volume).count();
    let _ = writeln!(out, "## Inventory\n");
    let _ = writeln!(out, "| Kind | Count | Detail |\n|---|---|---|");
    let _ = writeln!(out, "| Buildings with an envelope | {} | |", program.envelopes.len());
    let _ = writeln!(out, "| Visitable buildings | {} | {} |", visitable.len(), names.join(", "));
    let _ = writeln!(
        out,
        "| Accessible rooms, stairs aside | {} | {} |",
        rooms.len(),
        rooms.join(", ")
    );
    let _ = writeln!(
        out,
        "| Reserved interiors | {} | {usable:.0} m² usable, {lowest:.2} m clear at least |",
        interiors.len()
    );
    let _ = writeln!(out, "| Reserved shafts | {shafts} | |");
    let _ = writeln!(out, "| Protected voids | {voids} | |");
    let _ = writeln!(out, "| Closed volumes, inaccessible | {closed} | of {roles:?} |");

    let head = "| Storey | Gross m² | Structure | Walkable | Reserved | Shafts | Voids | Unassigned |\n|---|---|---|---|---|---|---|---|";
    let _ = writeln!(
        out,
        "\n## Areas by building\n\n{}",
        head.replace("Storey", "Building and floors")
    );
    let mut details = String::new();
    let mut all = Vec::new();
    for envelope in &program.envelopes {
        let levels = floors(district, envelope);
        // A bridge has no storey of its own.
        if levels.is_empty() || envelope.name == "bridge" {
            continue;
        }
        let top = envelope.tiers.iter().map(|t| t.top).fold(f32::MIN, f32::max);
        let accounts: Vec<Account> = levels
            .iter()
            .enumerate()
            .map(|(i, floor)| {
                let next = levels.get(i + 1).copied().unwrap_or(top);
                account(envelope, (*floor, next), CUT, structure, map, &program.reserves, SPACING)
            })
            .collect();
        let total = sum(&accounts);
        let list: Vec<String> = levels.iter().map(|l| format!("{l:.1}")).collect();
        row(&mut out, &format!("{}: {}", envelope.name, list.join(", ")), &total);
        all.push(total);
        if visitable.iter().any(|e| e.name == envelope.name) {
            let _ = writeln!(details, "\n### {}\n\n{head}", envelope.name);
            for (level, a) in levels.iter().zip(&accounts) {
                row(&mut details, &format!("{level:+.2} m"), a);
            }
        }
    }
    row(&mut out, "**Total**", &sum(&all));
    out.push_str(&details);

    let elevations = map.surfaces().iter().map(Surface::elevation_range);
    let low = elevations.clone().map(|e| e.0).fold(f32::MAX, f32::min);
    let high = elevations.map(|e| e.1).fold(f32::MIN, f32::max);
    let _ = writeln!(out, "\n## Walkways\n");
    let _ = writeln!(out, "- {} of {} walkways can be reached", open.len(), map.surfaces().len());
    let _ = writeln!(out, "- playable relief {:.2} m, from {low:.2} to {high:.2}", high - low);
    let ends = ["low/street", "high/belvedere"].map(|n| map.surface_named(n).unwrap().id);
    let route = shortest_route(map, ends[0], ends[1], |_| true).unwrap();
    let _ = writeln!(out, "- {:.0} m from the lower street to the belvedere", route.length);
    let area: f32 = map.surfaces().iter().map(|s| s.boundary.area()).sum();
    let _ = writeln!(out, "- {area:.0} m² of walkways");
    let private: BTreeSet<_> = program
        .entrances
        .iter()
        .filter(|e| e.required != PUBLIC)
        .map(|e| strate_core::id::SurfaceId::from_name(&e.between[1]))
        .collect();
    let public = |s: &&Surface| !private.contains(&s.id);
    let least = |values: Vec<(f32, String)>| {
        let (value, name) = values.into_iter().min_by(|a, b| a.0.total_cmp(&b.0)).unwrap();
        format!("{value:.2} m, {name}")
    };
    let room = |s: &Surface| (headroom(structure, s, BODY.step, 0.2), s.name.clone());
    let tall = map.surfaces().iter().filter(public).map(room).collect();
    let _ = writeln!(out, "- lowest public headroom: {}", least(tall));
    let wide = map.portals().iter().filter(|p| !private.contains(&p.a) && !private.contains(&p.b));
    let wide = wide.map(|p| {
        let name = |id| map.surface(id).unwrap().name.clone();
        let label = format!("{} to {}", name(p.a), name(p.b));
        (clear_opening(structure, p, PUBLIC.height, BODY.step).width, label)
    });
    let _ = writeln!(out, "- narrowest public opening: {}", least(wide.collect()));

    let _ = writeln!(
        out,
        "\n## Stairs\n\n| Flight | Rise | Risers | Tread | Run | Width | Headroom |\n|---|---|---|---|---|---|---|"
    );
    for f in flights(structure, map, &STAIRS) {
        let _ = writeln!(
            out,
            "| {} | {:.2} | {} | {:.2} | {:.2} | {:.2} | {:.2} |",
            f.name, f.rise, f.risers, f.tread, f.run, f.width, f.headroom
        );
    }
    out
}
