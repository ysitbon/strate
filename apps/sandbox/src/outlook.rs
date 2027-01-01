//! What the player sees of the lower streets and of the depth, from the streets on relief.
//!
//! Lines of sight start from the camera of the framing and stop at the first thing drawn there.

use bevy::math::Vec3Swizzles;
use bevy::prelude::*;
use district_demo::Layout;
use strate_core::surface::Footing;

use crate::camera::player_view;
use crate::coherence::{Look, Place};

/// Lines of sight across the image, and down it.
const LINES: [u32; 2] = [64, 36];

struct Outlook {
    /// Lowest point in view, as an elevation.
    lowest: f32,
    /// Share of the image that lies lower than some meters below the feet.
    deep: f32,
    /// Lines of sight that end on the lower lane.
    lane: usize,
    /// Share of the image that something right in front of the camera fills.
    close: f32,
}

/// Nearer to the camera than this, a building is no longer part of the view, in meters.
const CLOSE: f32 = 8.0;

fn outlook(place: &Place, at: Footing) -> Outlook {
    place.judge(at, &Look::default(), |scene, look| {
        let pose = player_view(at.position, place.curve.at(0.0), place.side.azimuth);
        let lens = place.curve.at(0.0).lens;
        let tall = (lens.field_of_view.to_radians() * 0.5).tan();
        let parts: Vec<_> = (0..place.masses.assembly.parts().len())
            .filter_map(|i| {
                let bounds = place.bounds(i);
                let middle = bounds.min.midpoint(bounds.max).xz();
                let top = place.top(scene, &look, i, middle)?;
                let id = place.masses.assembly.parts()[i];
                let part = place.masses.structure.part(id)?;
                // Seen from inside, a solid is not drawn.
                let inside = part.shape.rotation.inverse() * (pose.translation - part.shape.center);
                if inside.abs().cmplt(part.shape.half).all() {
                    return None;
                }
                Some((part.shape, top, part.name.starts_with("plate/lane/")))
            })
            .collect();
        let (mut hits, mut lane, mut close) = (Vec::new(), 0, 0);
        for row in 0..LINES[1] {
            for column in 0..LINES[0] {
                let x = (column as f32 + 0.5) / LINES[0] as f32 * 2.0 - 1.0;
                let y = (row as f32 + 0.5) / LINES[1] as f32 * 2.0 - 1.0;
                let way = pose.rotation * Vec3::new(x * tall * 16.0 / 9.0, y * tall, -1.0);
                let end = pose.translation + way.normalize() * 160.0;
                let first = parts.iter().filter_map(|(shape, top, lane)| {
                    let ends = shape.crossing(pose.translation, end, 0.0)?;
                    let drawn = |s: &f32| pose.translation.lerp(end, *s).y <= top + 1e-3;
                    Some((ends.into_iter().find(drawn)?, *lane))
                });
                if let Some((share, on)) = first.min_by(|a, b| a.0.total_cmp(&b.0)) {
                    close += usize::from(share * 160.0 < CLOSE);
                    hits.push(pose.translation.lerp(end, share).y);
                    lane += usize::from(on);
                }
            }
        }
        let image = (LINES[0] * LINES[1]) as f32;
        let below = hits.iter().filter(|y| **y < at.position.y - 8.0).count();
        Outlook {
            lowest: hits.iter().copied().fold(f32::MAX, f32::min),
            deep: below as f32 / image,
            lane,
            close: close as f32 / image,
        }
    })
}

/// The elevated place that has to tie the walk together: the lane one came along, seen again from
/// above, and a place much deeper that nobody reaches.
#[test]
fn the_crossing_shows_the_lane_and_the_depth_to_the_player_camera() {
    let place = Place::of(Layout::Relief);
    let seen = outlook(&place, place.at("roof/crossing", [-11.2, -86.0]));
    assert!(seen.lowest < -14.0, "down to {}", seen.lowest);
    assert!(seen.deep > 0.03, "{} of the image", seen.deep);
    assert!(seen.lane > 12, "{} lines of sight", seen.lane);
}

/// The lane has to tell where it goes, although houses stand between it and the camera.
#[test]
fn the_lower_lane_is_in_view_from_the_lane() {
    let place = Place::of(Layout::Relief);
    for (surface, at, least) in
        [("lane/narrow", [-16.0, -81.2], 20), ("lane/gully", [-28.2, -82.0], 40)]
    {
        let seen = outlook(&place, place.at(surface, at));
        assert!(seen.lane > least, "{surface}: {} lines of sight", seen.lane);
    }
}

/// The camera of the lane stands where the scale section has a house. Walking past its upper
/// storeys used to fill the image for as long as it took them to give way.
#[test]
fn no_house_passes_right_in_front_of_the_camera_of_the_lane() {
    let place = Place::of(Layout::Relief);
    for step in 0..26 {
        let x = -12.0 - step as f32 * 0.75;
        let name =
            ["lane/narrow", "lane/sill", "lane/steps", "lane/gully"].into_iter().find(|name| {
                let floor = place.district.map.surface_named(name).unwrap();
                floor.boundary.contains(Vec2::new(x, -81.2), 0.0)
            });
        let Some(name) = name else { continue };
        let seen = outlook(&place, place.at(name, [x, -81.2]));
        assert!(seen.close < 0.02, "{name} at {x}: {} of the image", seen.close);
    }
}
