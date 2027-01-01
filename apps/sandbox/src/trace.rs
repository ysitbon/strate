//! What the openings do, one line for each image. For recordings and tests.
//!
//! The prediction is made again from the feet, so that a trace shows any difference between
//! what the figure can reach and what the openings are aimed at.

use bevy::math::Vec3Swizzles;
use bevy::prelude::*;
use district_demo::BODY;
use strate_core::geometry::{Bounds, OrientedBox};
use strate_core::solids::SolidIndex;

use crate::LogicalWorld;
use crate::clearance::Clearance;
use crate::dissolve::{DissolveSettings, TIGHT};
use crate::evidence::gap;
use crate::explorer::Explorer;
use crate::occlusion::{OcclusionSettings, bulk};
use crate::preview::look_ahead;
use crate::projection::Section;
use crate::region::{Lobe, Region, RegionSettings, Target, clearance, served};
use crate::reveal::Slot;
use crate::veil::Veil;
use crate::zoom::Viewpoint;

pub const HEADER: &str = "frame,time,feet_x,feet_y,feet_z,predicted_x,predicted_y,predicted_z,\
    shown_x,shown_y,shown_z,room,former,part,target,clearance,gap,removal,\
    distance,pitch,lift\n";

/// The part that the shader opens the most, and why.
#[derive(Clone, Debug)]
pub struct Opened {
    pub part: String,
    pub target: Target,
    /// How far that target stands on the same side of the part as the eye.
    pub clearance: f32,
    /// Distance from the part to the closest line of sight.
    pub gap: f32,
    pub removal: f32,
}

pub struct Observer<'a> {
    pub world: &'a LogicalWorld,
    pub region: &'a Region,
    pub radii: [f32; 2],
    pub eye: Vec3,
}

impl Observer<'_> {
    /// The strongest opening among the given sections. Masses that give way are left out.
    pub fn widest<'s>(
        &self,
        sections: impl Iterator<Item = (&'s Section, &'s Veil, &'s Slot)>,
    ) -> Option<Opened> {
        let lobes: Vec<Lobe> = self.region.lobes().collect();
        let mut widest: Option<Opened> = None;
        for (section, veil, _) in sections.filter(|(_, v, s)| v.strength() > 0.0 && s.0 == 0) {
            let lobes = served(&lobes, bulk(&section.bounds));
            let Some((removal, lobe)) = self.removal(section, veil, lobes) else { continue };
            if widest.as_ref().is_some_and(|w| w.removal >= removal) {
                continue;
            }
            let Some(part) = self.world.0.structure.part(section.part) else { continue };
            let points = [lobe.ends[0], lobe.ends[0].midpoint(lobe.ends[1]), lobe.ends[1]];
            let least = |measure: &dyn Fn(Vec3) -> f32| {
                points.iter().map(|p| measure(*p)).fold(f32::MAX, f32::min)
            };
            widest = Some(Opened {
                part: part.name.clone(),
                target: lobe.target,
                clearance: least(&|p| clearance(&part.shape, self.eye, p)),
                gap: least(&|p| gap(&part.shape, self.eye, p)),
                removal,
            });
        }
        widest
    }

    /// Largest share removed from a section, and the lobe that causes it.
    pub fn removal(&self, section: &Section, veil: &Veil, lobes: &[Lobe]) -> Option<(f32, Lobe)> {
        let solid = self
            .world
            .0
            .structure
            .part(section.part)
            .filter(|p| p.surface.is_none())
            .map(|p| p.shape);
        let radii = self.radii.map(|r| r * (1.0 + (TIGHT - 1.0) * veil.tightness()));
        let points = skin(&section.bounds);
        let largest = |lobe: &Lobe| {
            let open = |p: &Vec3| lobe.opening(self.eye, *p, solid.as_ref(), radii);
            points.iter().map(open).fold(0.0, f32::max) * veil.strength()
        };
        lobes.iter().map(|l| (largest(l), *l)).max_by(|a, b| a.0.total_cmp(&b.0))
    }
}

/// Points spread over the faces of a box.
pub fn skin(shape: &OrientedBox) -> Vec<Vec3> {
    let step = |i: usize| i as f32 * 0.5 - 1.0;
    let cube = (0..125).map(|i| Vec3::new(step(i % 5), step(i / 5 % 5), step(i / 25)));
    cube.filter(|p| p.abs().max_element() == 1.0)
        .map(|p| shape.center + shape.rotation * (p * shape.half))
        .collect()
}

/// Distance in plan from a point on the ground to what would stop a body there, up to 2 m.
pub fn room(solids: &SolidIndex, at: Vec3) -> f32 {
    let (low, high) = (at.y + BODY.step, at.y + BODY.height);
    let around = Bounds::new(at.with_y(low), at.with_y(high));
    let mut room = 2.0_f32;
    solids.for_each_near(&around, room, |solid| {
        if let Some(print) = solid.shape.footprint_between(low, high) {
            room = room.min(print.distance(at.xz()));
        }
    });
    room
}

/// One line of the trace.
pub fn line(
    frame: usize,
    time: f32,
    explorer: &Explorer,
    observer: &Observer,
    settings: &RegionSettings,
    opened: Option<&Opened>,
    [distance, pitch, lift]: [f32; 3],
) -> String {
    let world = &observer.world.0;
    let solids = world.structure.solids();
    let reach = settings.anticipation;
    let ahead = look_ahead(&world.map, solids, &BODY, explorer.footing, explorer.heading, reach);
    let predicted = ahead.path.nodes[ahead.path.nodes.len() - 1];
    let shown = observer.region.destination().unwrap_or(explorer.footing.position);
    let former = observer.region.lobes().filter(|l| l.target == Target::FormerPath);
    let former = former.map(|l| l.weight).fold(0.0, f32::max);
    let at = |p: Vec3| format!("{:.3},{:.3},{:.3}", p.x, p.y, p.z);
    let opened = opened.map_or(",,,,0".into(), |o| {
        format!("{},{:?},{:.3},{:.3},{:.3}", o.part, o.target, o.clearance, o.gap, o.removal)
    });
    format!(
        "{frame},{time:.3},{},{},{},{:.3},{former:.3},{opened},\
         {distance:.3},{pitch:.3},{lift:.3}\n",
        at(explorer.footing.position),
        at(predicted),
        at(shown),
        room(solids, shown),
    )
}

/// Everything a trace reads.
#[derive(bevy::ecs::system::SystemParam)]
pub struct Seen<'w, 's> {
    region: Res<'w, Region>,
    settings: Res<'w, RegionSettings>,
    shape: Res<'w, DissolveSettings>,
    camera: Single<'w, 's, &'static Transform, With<Camera3d>>,
    viewpoint: Viewpoint<'w>,
    clearance: Res<'w, Clearance>,
    masking: Res<'w, OcclusionSettings>,
    sections: Query<'w, 's, (&'static Section, &'static Veil, &'static Slot)>,
}

impl Seen<'_, '_> {
    /// The line for the frame just drawn.
    pub fn line(
        &self,
        world: &LogicalWorld,
        explorer: &Explorer,
        frame: usize,
        time: f32,
    ) -> String {
        let eye = self.camera.translation;
        let observer = Observer {
            world,
            region: &self.region,
            radii: self.shape.radii(self.viewpoint.zoom().opening()),
            eye,
        };
        let local = self.masking.masking().opens_locally();
        let opened = local.then(|| observer.widest(self.sections.iter())).flatten();
        let (asked, lift) = (self.viewpoint.asked().lens, self.clearance.lift());
        let view = [asked.distance, asked.pitch + lift, lift];
        line(frame, time, explorer, &observer, &self.settings, opened.as_ref(), view)
    }
}
