//! A scripted mode that measures how steady the picture is while nothing moves.
//!
//! For each place it takes consecutive images with one part of the renderer switched off at a
//! time, compares them pixel by pixel, and names the parts under the pixels that change.
//! Images are compared in memory, exactly as they leave the renderer.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use bevy::core_pipeline::prepass::{DepthPrepass, NormalPrepass};
use bevy::pbr::ScreenSpaceAmbientOcclusion;
use bevy::prelude::*;
use bevy::render::view::screenshot::{Screenshot, ScreenshotCaptured};
use bevy::time::TimeUpdateStrategy;
use strate_core::geometry::OrientedBox;
use strate_core::id::PartId;
use strate_core::surface::Footing;

use crate::LogicalWorld;
use crate::camera::Tracking;
use crate::diagnostics::Readout;
use crate::dissolve::SectionMaterial;
use crate::explorer::{Autopilot, Explorer};
use crate::occlusion::{Masking, OcclusionSettings};
use crate::projection::Section;
use crate::scenes::Scene;
use crate::schedule::Phase;

const STEP: Duration = Duration::from_nanos(1_000_000_000 / 60);
/// Real time given to pipelines before the first image.
const WARM_UP: Duration = Duration::from_millis(2500);
/// Updates before the first image of a series. Every transition is shorter than this.
const SETTLE: u32 = 150;
/// The first use of a variant compiles its pipelines, which takes real time.
const FIRST_SETTLE: Duration = Duration::from_millis(1500);
/// Consecutive images compared with one another.
const IMAGES: u32 = 24;
/// A pixel changes when a channel varies by more than this many levels of 256.
const LEVELS: u8 = 4;
/// Changing pixels closer than this belong to the same cluster.
const CELL: u32 = 8;

/// One way to draw the same place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Variant {
    With(Masking),
    /// No masking and no movement of time: camera, figure, and transitions are frozen.
    Frozen,
    NoShadows,
    NoOcclusion,
    /// Neither ambient occlusion nor the depth and normal prepass.
    NoPrepass,
    /// Plain colors: no light, no shadow, no ambient occlusion.
    Unlit,
}

const VARIANTS: [(&str, Variant); 9] = [
    ("hybrid", Variant::With(Masking::Hybrid)),
    ("dissolve", Variant::With(Masking::Dissolve)),
    ("legacy", Variant::With(Masking::Legacy)),
    ("off", Variant::With(Masking::Off)),
    ("frozen", Variant::Frozen),
    ("no-shadows", Variant::NoShadows),
    ("no-ssao", Variant::NoOcclusion),
    ("no-prepass", Variant::NoPrepass),
    ("unlit", Variant::Unlit),
];

/// Range of each channel over a series.
#[derive(Default)]
struct Series {
    size: UVec2,
    taken: u32,
    last: Vec<u8>,
    first: Vec<u8>,
    /// How many times each pixel changed, and by how much at most.
    changes: Vec<(u16, u8)>,
}

impl Series {
    fn add(&mut self, size: UVec2, pixels: Vec<u8>) {
        if self.taken == 0 {
            self.size = size;
            self.changes = vec![(0, 0); pixels.len() / 3];
            self.first.clone_from(&pixels);
        } else {
            let pairs = pixels.as_chunks::<3>().0.iter().zip(self.last.as_chunks::<3>().0);
            for ((new, old), (count, most)) in pairs.zip(&mut self.changes) {
                let gap = (0..3).map(|i| new[i].abs_diff(old[i])).max().unwrap_or(0);
                *count += u16::from(gap > LEVELS);
                *most = (*most).max(gap);
            }
        }
        self.last = pixels;
        self.taken += 1;
    }

    fn unstable(&self) -> impl Iterator<Item = (UVec2, u16, u8)> + '_ {
        let changing = self.changes.iter().enumerate().filter(|(_, (count, _))| *count > 0);
        changing.map(|(i, &(count, most))| {
            (UVec2::new(i as u32 % self.size.x, i as u32 / self.size.x), count, most)
        })
    }

    /// Groups of nearby changing pixels, largest first.
    fn clusters(&self) -> Vec<Vec<UVec2>> {
        let mut cells: BTreeMap<(u32, u32), Vec<UVec2>> = BTreeMap::new();
        for (at, ..) in self.unstable() {
            cells.entry((at.x / CELL, at.y / CELL)).or_default().push(at);
        }
        let mut out = Vec::new();
        while let Some((start, pixels)) = cells.pop_first() {
            let (mut group, mut stack) = (pixels, vec![start]);
            while let Some((x, y)) = stack.pop() {
                for near in (x.saturating_sub(1)..=x + 1)
                    .flat_map(|x| (y.saturating_sub(1)..=y + 1).map(move |y| (x, y)))
                {
                    if let Some(pixels) = cells.remove(&near) {
                        group.extend(pixels);
                        stack.push(near);
                    }
                }
            }
            out.push(group);
        }
        out.sort_by_key(|group| std::cmp::Reverse(group.len()));
        out
    }

    /// The scene in dim gray, with the changing pixels from dark red to white.
    fn heat(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(self.first.len());
        for (pixel, &(count, _)) in self.first.as_chunks::<3>().0.iter().zip(&self.changes) {
            if count == 0 {
                let gray = pixel.iter().map(|c| u32::from(*c)).sum::<u32>() / 9;
                out.extend([gray as u8; 3]);
            } else {
                let share = f32::from(count) / (self.taken - 1).max(1) as f32;
                let level = |from: f32| ((share * 3.0 - from).clamp(0.0, 1.0) * 255.0) as u8;
                out.extend([level(-0.5), level(0.6), level(1.6)]);
            }
        }
        out
    }
}

#[derive(Resource)]
struct Study {
    directory: PathBuf,
    launched: Instant,
    place: usize,
    variant: usize,
    updates: u32,
    since: Instant,
    requested: u32,
    series: Arc<Mutex<Series>>,
}

pub fn plugin(directory: PathBuf) -> impl Fn(&mut App) {
    move |app| {
        app.insert_resource(Autopilot)
            .insert_resource(TimeUpdateStrategy::ManualDuration(STEP))
            .insert_resource(Study {
                directory: directory.clone(),
                launched: Instant::now(),
                place: 0,
                variant: 0,
                updates: 0,
                since: Instant::now(),
                requested: 0,
                series: Arc::default(),
            })
            .add_systems(Update, play.in_set(Phase::Edit));
        println!("| Place | Variant | Changing pixels | Largest change | Clusters | Largest |");
        println!("|---|---|---|---|---|---|");
    }
}

fn play(
    mut commands: Commands,
    world: Res<LogicalWorld>,
    mut study: ResMut<Study>,
    mut strategy: ResMut<TimeUpdateStrategy>,
    mut masking: ResMut<OcclusionSettings>,
    mut tracking: ResMut<Tracking>,
    mut materials: ResMut<Assets<SectionMaterial>>,
    mut explorer: Single<&mut Explorer>,
    mut readout: Single<&mut Visibility, With<Readout>>,
    mut suns: Query<&mut DirectionalLight>,
    camera: Single<(Entity, &Camera, &GlobalTransform)>,
    sections: Query<(&Section, &Transform)>,
    mut exit: MessageWriter<AppExit>,
) {
    let study = &mut *study;
    if study.launched.elapsed() < WARM_UP {
        return;
    }
    let Some((name, surface, at, heading)) = Scene::of(world.0.layout()).places().nth(study.place)
    else {
        exit.write(AppExit::Success);
        return;
    };
    let (label, variant) = VARIANTS[study.variant];
    let (eye, lens, view) = camera.into_inner();
    if study.updates == 0 {
        study.since = Instant::now();
        **readout = Visibility::Hidden;
        if study.variant == 0 {
            let surface = world.0.map.surface_named(surface).expect("views name real surfaces");
            explorer.footing = Footing { surface: surface.id, position: surface.at(at) };
            explorer.heading = heading;
            tracking.snap();
        }
        let chosen = if let Variant::With(chosen) = variant { chosen } else { Masking::Off };
        *masking = OcclusionSettings::starting_with(chosen);
        for (i, mut sun) in suns
            .iter_mut()
            .sort_by::<&DirectionalLight>(|a, b| b.illuminance.total_cmp(&a.illuminance))
            .enumerate()
        {
            sun.shadow_maps_enabled =
                i == 0 && !matches!(variant, Variant::NoShadows | Variant::Unlit);
        }
        let mut eye = commands.entity(eye);
        match variant {
            Variant::NoOcclusion | Variant::Unlit => {
                eye.remove::<ScreenSpaceAmbientOcclusion>();
            }
            Variant::NoPrepass => {
                eye.remove::<(ScreenSpaceAmbientOcclusion, DepthPrepass, NormalPrepass)>();
            }
            _ => {
                eye.insert(crate::camera::ambient_occlusion());
            }
        }
        for (_, material) in materials.iter_mut() {
            material.base.unlit = variant == Variant::Unlit;
        }
    }
    study.updates += 1;
    let frozen = variant == Variant::Frozen && study.updates >= SETTLE / 2;
    *strategy = TimeUpdateStrategy::ManualDuration(if frozen { Duration::ZERO } else { STEP });
    let compiled = study.place > 0 || study.since.elapsed() > FIRST_SETTLE;
    if study.updates > SETTLE && compiled && study.requested < IMAGES {
        study.requested += 1;
        let series = study.series.clone();
        commands.spawn(Screenshot::primary_window()).observe(
            move |captured: On<ScreenshotCaptured>| {
                let image = captured.image.clone().try_into_dynamic().expect("a color image");
                let image = image.to_rgb8();
                let size = UVec2::new(image.width(), image.height());
                series.lock().expect("no panic").add(size, image.into_raw());
            },
        );
    }
    if study.series.lock().expect("no panic").taken < IMAGES {
        return;
    }
    let series = std::mem::take(&mut *study.series.lock().expect("no panic"));
    let clusters = series.clusters();
    let most = series.unstable().map(|(.., most)| most).max().unwrap_or(0);
    println!(
        "| {name} | {label} | {} | {most} | {} | {} |",
        series.unstable().count(),
        clusters.len(),
        clusters.first().map_or(0, Vec::len),
    );
    for cluster in clusters.iter().take(4) {
        let pixel = cluster[cluster.len() / 2];
        if let Ok(ray) = lens.viewport_to_world(view, pixel.as_vec2() + 0.5) {
            println!("    {} px at {pixel}: {}", cluster.len(), under(&world, &sections, ray));
        }
    }
    save(study.directory.join(format!("{name}-{label}.png")), &series, series.first.clone());
    save(study.directory.join(format!("{name}-{label}-heat.png")), &series, series.heat());
    (study.updates, study.requested) = (0, 0);
    study.variant += 1;
    if study.variant == VARIANTS.len() {
        (study.variant, study.place) = (0, study.place + 1);
    }
}

/// The first parts met by a view ray, then the first two drawn in one plane, if any. The
/// second one may be hidden by a mass that gave way.
fn under(world: &LogicalWorld, sections: &Query<(&Section, &Transform)>, ray: Ray3d) -> String {
    let met = |(section, at): (&Section, &Transform)| {
        // Floors carry their own mesh. Everything else is a scaled unit box.
        let drawn =
            OrientedBox { center: at.translation, half: at.scale * 0.5, rotation: at.rotation };
        let shape = if section.surface.is_some() { section.bounds } else { drawn };
        Some((entry(&shape, ray)?, section.part))
    };
    let mut hits: Vec<_> = sections.iter().filter_map(met).collect();
    hits.sort_by(|a, b| a.0.total_cmp(&b.0));
    let name = |(at, part): &(f32, PartId)| {
        format!("{} {at:.3}", world.0.structure.part(*part).map_or("?", |p| p.name.as_str()))
    };
    let mut out = hits.iter().take(2).map(name).collect::<Vec<_>>().join(" | ");
    if let Some(tie) = hits.windows(2).find(|two| two[1].0 - two[0].0 < 5e-4) {
        out.push_str(&format!(" || one plane: {} = {}", name(&tie[0]), name(&tie[1])));
    }
    out
}

/// Distance at which a ray enters a box.
fn entry(shape: &OrientedBox, ray: Ray3d) -> Option<f32> {
    let back = shape.rotation.inverse();
    let (from, along) = (back * (ray.origin - shape.center), back * *ray.direction);
    let (a, b) = ((-shape.half - from) / along, (shape.half - from) / along);
    let (enter, leave) = (a.min(b).max_element(), a.max(b).min_element());
    (enter <= leave && enter > 0.0).then_some(enter)
}

fn save(path: PathBuf, series: &Series, pixels: Vec<u8>) {
    use bevy::asset::RenderAssetUsages;
    use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
    let rgba = pixels.as_chunks::<3>().0.iter().flat_map(|&[r, g, b]| [r, g, b, 255]).collect();
    let size = Extent3d { width: series.size.x, height: series.size.y, depth_or_array_layers: 1 };
    let image = Image::new(
        size,
        TextureDimension::D2,
        rgba,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::MAIN_WORLD,
    );
    let write = || -> Result<(), Box<dyn std::error::Error>> {
        std::fs::create_dir_all(path.parent().expect("images live in a directory"))?;
        Ok(image.try_into_dynamic()?.to_rgb8().save(&path)?)
    };
    if let Err(problem) = write() {
        error!("an image was not saved: {problem}");
    }
}
