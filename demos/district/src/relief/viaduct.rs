//! The viaduct goes on over the Sink. Its piers came before every street here, and the streets
//! go around them.

use strate_core::structure::Role;

use super::levels::{DEEP, ROCK, ROOF};
use crate::scale::draft::{Draft, PAVING};
use crate::scale::streets::{HIGH, LINE};

/// Rows of piers, from the end of the scale section to the tower where the line goes in.
const PIERS: [f32; 6] = [-57.0, -68.0, -79.0, -91.0, -103.7, -115.6];
const START: f32 = -46.0;
const END: f32 = -122.0;

pub fn build(draft: &mut Draft) {
    draft.owner("viaduct-north", 0).envelope(&[(LINE, [END, START], [ROCK, HIGH + 1.1])]);
    let sides = [[LINE[0], LINE[0] + 1.2], [LINE[1] - 1.2, LINE[1]]];
    for (i, z) in PIERS.into_iter().enumerate() {
        let depth = [z - 0.6, z + 0.6];
        for (side, x) in ["west", "east"].into_iter().zip(sides) {
            let name = format!("pier/{side}/{i}");
            // The first row stands on the ground of the scale section.
            let foot = if z > -60.0 { PAVING } else { ROCK };
            draft.site.fill(&name, Role::Column, x, depth, [foot, HIGH - 2.1]);
        }
        let head = [HIGH - 2.1, HIGH - 1.1];
        draft.site.fill(&format!("crosshead/{i}"), Role::Beam, LINE, depth, head);
        // Over the Sink a pier is too tall to stand alone.
        if z > -94.0 && z < -84.0 {
            for (k, y) in [-20.0, -11.0, -3.4, 7.0].into_iter().enumerate() {
                let across = [LINE[0] + 1.2, LINE[1] - 1.2];
                let name = format!("tie/{k}");
                draft.site.fill(&name, Role::Beam, across, [z - 0.4, z + 0.4], [y, y + 0.9]);
            }
            for (side, x) in ["west", "east"].into_iter().zip(sides) {
                let foot = [x[0] - 0.5, x[1] + 0.5];
                let name = format!("foot/{side}");
                draft.site.fill(&name, Role::Volume, foot, [z - 1.1, z + 1.1], [DEEP, -18.0]);
            }
        }
    }
    let stops: Vec<f32> = [START].into_iter().chain(PIERS).chain([END]).collect();
    for (i, ends) in stops.windows(2).enumerate() {
        for (k, x) in [-21.4, -18.0, -14.6].into_iter().enumerate() {
            let (across, y) = ([x - 0.3, x + 0.3], [HIGH - 1.1, HIGH - 0.5]);
            let along = [ends[1], ends[0]];
            draft.site.fill(&format!("girder/{i}/{k}"), Role::Beam, across, along, y);
        }
        let deck = format!("deck/{i}");
        draft.site.fill(&deck, Role::Slab, LINE, [ends[1], ends[0]], [HIGH - 0.5, HIGH]);
        for (k, x) in [[LINE[0], LINE[0] + 0.2], [LINE[1] - 0.2, LINE[1]]].into_iter().enumerate() {
            let name = format!("parapet/{i}/{k}");
            draft.site.fill(&name, Role::Trim, x, [ends[1], ends[0]], [HIGH, HIGH + 1.0]);
        }
    }
    flume(draft);
}

/// The trough that brought water to the mill. People walk on its lid.
fn flume(draft: &mut Draft) {
    // It is older than both houses, which were built against its abutments. One more pier goes down
    // to the floor of the Sink.
    let (north, south) = ([-10.1, -95.6], [-12.33, -77.25]);
    let side = 1.15;
    let site = &mut draft.owner("flume", 0).site;
    let y = ROOF - 0.5;
    for (k, off) in [-side, side].into_iter().enumerate() {
        let at = |[x, z]: [f32; 2]| [x + off, y - 0.6, z];
        site.beam(&format!("cheek/{k}"), Role::Beam, at(north), at(south), (0.5, 1.2));
    }
    site.fill("abutment/north", Role::Volume, [-11.9, -8.3], [-95.9, -94.6], [ROCK, y - 1.2]).fill(
        "abutment/south",
        Role::Volume,
        [-14.0, -10.4],
        [-78.0, -77.0],
        [ROCK, y - 1.2],
    );
    let bed = |[x, z]: [f32; 2]| [x, y - 1.05, z];
    site.beam("bed", Role::Beam, bed(north), bed(south), (1.8, 0.3));
    let [x, z] = [(north[0] + south[0]) * 0.5, -88.0];
    let along = glam::Vec2::new(south[0] - north[0], south[1] - north[1]).normalize();
    let foot = glam::Vec3::new(x + 0.1, DEEP, z);
    site.post("pier", Role::Column, foot, y - 1.2, (1.6, 2.4), along)
        .post("pier/base", Role::Volume, foot, -17.5, (2.8, 3.4), along)
        .post("pier/collar", Role::Volume, foot, -8.0, (2.1, 2.9), along);
}
