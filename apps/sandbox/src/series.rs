//! Compares images pixel by pixel, in memory, exactly as they leave the renderer.
//!
//! A patch that flickers is a tiny share of the picture. Changes are therefore grouped into
//! clusters, never reported as a share of the whole.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use bevy::prelude::*;
use bevy::render::view::screenshot::{Screenshot, ScreenshotCaptured};

/// A pixel changes when a channel varies by more than this many levels of 256.
pub const LEVELS: u8 = 4;
/// Changing pixels closer than this belong to the same cluster.
const CELL: u32 = 8;

/// Colors of one image, three bytes for each pixel.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Frame {
    pub size: UVec2,
    pub pixels: Vec<u8>,
}

/// What happened to one pixel.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Change {
    count: u16,
    most: u8,
    /// Direction of the last step, zero when it was too small to count.
    trend: i8,
    /// Steps that undid the one just before.
    reversals: u16,
}

/// Consecutive images, or pairs of images that should be equal.
#[derive(Default)]
pub struct Series {
    size: UVec2,
    compared: u32,
    /// Comparisons in which at least one pixel changed.
    stirred: u32,
    pub first: Frame,
    last: Frame,
    /// The image that differs the most from the first one.
    pub farthest: Option<Frame>,
    distance: usize,
    changes: Vec<Change>,
}

/// What a series amounts to.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Tally {
    pub pixels: usize,
    /// Largest change of one channel between two images.
    pub most: u8,
    pub clusters: usize,
    pub largest: usize,
}

impl Series {
    /// Compares an image with the one before it.
    pub fn add(&mut self, frame: Frame) {
        if self.last.pixels.is_empty() {
            self.first = frame.clone();
        } else {
            let last = std::mem::take(&mut self.last);
            self.compare(&frame, &last);
            let distance = differing(&frame, &self.first);
            if distance > self.distance {
                (self.distance, self.farthest) = (distance, Some(frame.clone()));
            }
        }
        self.last = frame;
    }

    /// Compares two images that nothing else relates to this series.
    pub fn compare(&mut self, new: &Frame, old: &Frame) {
        if self.changes.is_empty() {
            self.size = new.size;
            self.changes = vec![Change::default(); new.pixels.len() / 3];
            if self.first.pixels.is_empty() {
                self.first = old.clone();
            }
        }
        if new.size != self.size || old.size != self.size {
            // The window was resized. Nothing can be said about these images.
            return;
        }
        self.compared += 1;
        let mut stirred = false;
        let pairs = new.pixels.as_chunks::<3>().0.iter().zip(old.pixels.as_chunks::<3>().0);
        for ((new, old), change) in pairs.zip(&mut self.changes) {
            if new == old {
                change.trend = 0;
                continue;
            }
            let steps = [0, 1, 2].map(|i| i16::from(new[i]) - i16::from(old[i]));
            let widest = steps.into_iter().max_by_key(|s| s.abs()).unwrap_or(0);
            let gap = widest.unsigned_abs() as u8;
            change.most = change.most.max(gap);
            let trend = if gap > LEVELS { widest.signum() as i8 } else { 0 };
            change.count += u16::from(trend != 0);
            stirred |= trend != 0;
            change.reversals += u16::from(trend * change.trend < 0);
            change.trend = trend;
        }
        self.stirred += u32::from(stirred);
    }

    /// How many images differ from the one before. A surface without an owner changes most of
    /// them. A single one tells of an event.
    pub fn stirred(&self) -> u32 {
        self.stirred
    }

    fn at(&self, i: usize) -> UVec2 {
        UVec2::new(i as u32 % self.size.x, i as u32 / self.size.x)
    }

    /// Pixels that changed at least once.
    pub fn changing(&self) -> Tally {
        self.tally(|change| change.count > 0)
    }

    /// Pixels that went back and forth between consecutive images. While the camera creeps by
    /// a fraction of a pixel, an edge crosses each pixel once and never comes back.
    pub fn shimmering(&self) -> Tally {
        self.tally(|change| change.reversals > 0)
    }

    fn tally(&self, keep: impl Fn(&Change) -> bool) -> Tally {
        let clusters = self.group(&keep);
        let most = self.changes.iter().filter(|c| keep(c)).map(|c| c.most).max().unwrap_or(0);
        Tally {
            pixels: clusters.iter().map(Vec::len).sum(),
            most,
            clusters: clusters.len(),
            largest: clusters.first().map_or(0, Vec::len),
        }
    }

    /// Groups of nearby changing pixels, largest first.
    pub fn clusters(&self) -> Vec<Vec<UVec2>> {
        self.group(|change| change.count > 0)
    }

    /// Groups of nearby shimmering pixels, largest first.
    pub fn shimmers(&self) -> Vec<Vec<UVec2>> {
        self.group(|change| change.reversals > 0)
    }

    fn group(&self, keep: impl Fn(&Change) -> bool) -> Vec<Vec<UVec2>> {
        let mut cells: BTreeMap<(u32, u32), Vec<UVec2>> = BTreeMap::new();
        for (i, _) in self.changes.iter().enumerate().filter(|(_, c)| keep(c)) {
            let at = self.at(i);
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
    pub fn heat(&self) -> Frame {
        self.paint(|change| change.count)
    }

    /// The same for shimmering pixels.
    pub fn shimmer_heat(&self) -> Frame {
        self.paint(|change| change.reversals)
    }

    fn paint(&self, count: impl Fn(&Change) -> u16) -> Frame {
        let mut pixels = Vec::with_capacity(self.first.pixels.len());
        for (pixel, change) in self.first.pixels.as_chunks::<3>().0.iter().zip(&self.changes) {
            let count = count(change);
            if count == 0 {
                let gray = pixel.iter().map(|c| u32::from(*c)).sum::<u32>() / 9;
                pixels.extend([gray as u8; 3]);
            } else {
                let share = f32::from(count) / self.compared.max(1) as f32;
                let level = |from: f32| ((share * 3.0 - from).clamp(0.0, 1.0) * 255.0) as u8;
                pixels.extend([level(-0.5), level(0.6), level(1.6)]);
            }
        }
        Frame { size: self.size, pixels }
    }
}

fn differing(a: &Frame, b: &Frame) -> usize {
    let pairs = a.pixels.as_chunks::<3>().0.iter().zip(b.pixels.as_chunks::<3>().0);
    pairs.filter(|(a, b)| a != b && (0..3).any(|i| a[i].abs_diff(b[i]) > LEVELS)).count()
}

/// Images on their way back from the renderer, in the order they were asked for.
#[derive(Clone, Default)]
pub struct Shots(Arc<Mutex<BTreeMap<usize, Frame>>>);

impl Shots {
    /// Asks for the image of the frame being prepared.
    pub fn take(&self, commands: &mut Commands, number: usize) {
        let frames = self.0.clone();
        commands.spawn(Screenshot::primary_window()).observe(
            move |captured: On<ScreenshotCaptured>| {
                let image = captured.image.clone().try_into_dynamic().expect("a color image");
                let image = image.to_rgb8();
                let size = UVec2::new(image.width(), image.height());
                let frame = Frame { size, pixels: image.into_raw() };
                frames.lock().expect("no panic").insert(number, frame);
            },
        );
    }

    /// The image with this number, once it is back.
    pub fn collect(&self, number: usize) -> Option<Frame> {
        self.0.lock().expect("no panic").remove(&number)
    }
}

/// Writes an image, and logs what went wrong instead of stopping a study.
pub fn save(path: PathBuf, frame: &Frame) {
    use bevy::asset::RenderAssetUsages;
    use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
    let rgba =
        frame.pixels.as_chunks::<3>().0.iter().flat_map(|&[r, g, b]| [r, g, b, 255]).collect();
    let size = Extent3d { width: frame.size.x, height: frame.size.y, depth_or_array_layers: 1 };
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

#[cfg(test)]
mod tests {
    use super::*;

    /// A row of gray pixels.
    fn row(levels: &[u8]) -> Frame {
        let pixels = levels.iter().flat_map(|&level| [level; 3]).collect();
        Frame { size: UVec2::new(levels.len() as u32, 1), pixels }
    }

    fn series(rows: &[&[u8]]) -> Series {
        let mut series = Series::default();
        for levels in rows {
            series.add(row(levels));
        }
        series
    }

    #[test]
    fn small_steps_are_ignored_and_clusters_are_counted() {
        let mut rows = [[100_u8; 40]; 3];
        rows[1][2] = 104;
        rows[1][9] = 120;
        rows[1][10] = 90;
        rows[2][39] = 0;
        let seen = series(&[&rows[0], &rows[1], &rows[2]]);
        assert_eq!(seen.changing(), Tally { pixels: 3, most: 100, clusters: 2, largest: 2 });
        assert_eq!(seen.farthest, Some(row(&rows[1])));
    }

    #[test]
    fn an_edge_that_passes_is_not_a_shimmer() {
        // The first pixel goes one way. The second one comes back at once. The third rests
        // between two steps, as a thin line that crosses it slowly does.
        let seen =
            series(&[&[0, 50, 50], &[50, 90, 90], &[90, 50, 90], &[130, 90, 90], &[130, 90, 50]]);
        assert_eq!(seen.shimmering(), Tally { pixels: 1, most: 40, clusters: 1, largest: 1 });
        assert_eq!(seen.shimmers(), [[UVec2::new(1, 0)]]);
    }

    #[test]
    fn a_resized_window_compares_nothing() {
        let seen = series(&[&[0, 0], &[200, 200, 200]]);
        assert_eq!(seen.changing(), Tally::default());
    }

    #[test]
    fn heat_shows_where_and_how_often() {
        let seen = series(&[&[90, 0], &[90, 50], &[90, 0]]);
        let heat = seen.heat();
        assert_eq!(heat.pixels[..3], [30, 30, 30]);
        assert_eq!(heat.pixels[3..], [255, 255, 255]);
    }
}
