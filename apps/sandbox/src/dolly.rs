//! Brings the camera closer to the figure and further away, with the hands of a player and then as
//! a script does, while it stands and while it walks.
//!
//! Nothing here knows a building. The checks visit the places of `turntable.rs`.

use std::collections::BTreeMap;
use std::time::Duration;

use bevy::input::mouse::{AccumulatedMouseScroll, MouseScrollUnit};
use bevy::math::Vec3Swizzles;
use bevy::prelude::*;
use bevy::time::TimeUpdateStrategy;
use district_demo::Layout;

use crate::LogicalWorld;
use crate::azimuth::{Azimuth, ORIGINAL};
use crate::camera::{Framing, Lens, Orbit, ViewMode, player_view};
use crate::clearance::Clearance;
use crate::coherence::{Look, Place, gather};
use crate::explorer::Autopilot;
use crate::headless::{
    agrees, app_in, app_with, azimuth, camera_view, face, footing, hold, mouse, place, press,
};
use crate::occlusion::{Masking, Sight};
use crate::reveal::Reveal;
use crate::turntable::{Blinks, PLACES, Table, hardly_blink, picture, sound, verdicts};
use crate::verdict::Verdicts;
use crate::zoom::{Curve, STEP, Zoom, ZoomSettings};

/// The framing of every layout, and the views that a player goes through on the way in and out.
const DISTANCES: [f32; 5] = [6.0, 10.0, 18.0, 30.0, 55.0];

fn offset(app: &App) -> f32 {
    app.world().resource::<Zoom>().offset()
}

fn distance(app: &App) -> f32 {
    app.world().resource::<Framing>().lens().distance * offset(app).exp()
}

/// Turns the wheel in one frame. Up is toward the figure.
fn wheel(app: &mut App, notches: f32) {
    scroll(app, MouseScrollUnit::Line, notches);
}

fn scroll(app: &mut App, unit: MouseScrollUnit, y: f32) {
    *app.world_mut().resource_mut::<AccumulatedMouseScroll>() =
        AccumulatedMouseScroll { unit, delta: Vec2::new(0.0, y) };
    app.update();
    app.world_mut().resource_mut::<AccumulatedMouseScroll>().delta = Vec2::ZERO;
}

fn settle(app: &mut App) {
    (0..90).for_each(|_| app.update());
}

fn middle_click(app: &mut App) {
    app.world_mut().resource_mut::<ButtonInput<MouseButton>>().press(MouseButton::Middle);
    app.update();
    app.world_mut().resource_mut::<ButtonInput<MouseButton>>().reset_all();
}

fn curve(app: &App) -> Curve {
    let lens = app.world().resource::<Framing>().lens();
    Curve::around(lens, app.world().resource::<ZoomSettings>())
}

impl Table {
    /// Goes to an offset at a steady pace.
    fn zoom(&mut self, to: f32, seconds: f32, mut check: impl FnMut(&mut App)) {
        let from = offset(&self.app);
        let frames = (seconds / self.seconds).ceil() as usize;
        for i in 1..=frames {
            let next = if i == frames { to } else { from.lerp(to, i as f32 / frames as f32) };
            let mut zoom = self.app.world_mut().resource_mut::<Zoom>();
            *zoom = zoom.at(next);
            self.app.update();
            check(&mut self.app);
        }
    }

    fn offset_of(&self, distance: f32) -> f32 {
        curve(&self.app).offset_of(distance)
    }
}

/// The wheel changes the distance and nothing else. A middle click undoes it, to the last digit.
#[test]
fn the_wheel_brings_the_camera_closer_and_a_middle_click_brings_it_back() {
    for layout in Layout::ALL {
        let mut app = app_in(layout, Masking::Hybrid);
        settle(&mut app);
        press(&mut app, KeyCode::KeyJ);
        let (start, view) = (footing(&mut app), camera_view(&mut app));
        let before = distance(&app);
        wheel(&mut app, 2.0);
        // The first frame moves already, and not by a leap.
        assert!((before * 0.9..before).contains(&distance(&app)), "{}", distance(&app));
        settle(&mut app);
        assert!((distance(&app) - before * (-0.24_f32).exp()).abs() < 1e-3);
        agrees(&mut app);
        wheel(&mut app, 40.0);
        settle(&mut app);
        assert!((distance(&app) - 6.0).abs() < 1e-3, "{}", distance(&app));
        assert_eq!((footing(&mut app), azimuth(&app)), (start, 90.0));
        middle_click(&mut app);
        assert!(distance(&app) < 12.0, "it leaves smoothly");
        settle(&mut app);
        assert_eq!((camera_view(&mut app), azimuth(&app)), (view, 90.0));
        wheel(&mut app, -40.0);
        settle(&mut app);
        assert!((distance(&app) - 55.0).abs() < 1e-3, "{}", distance(&app));
        middle_click(&mut app);
        settle(&mut app);
        assert_eq!(camera_view(&mut app), view);
    }
}

#[test]
fn a_pad_that_scrolls_by_pixels_zooms_as_much_as_a_wheel() {
    let ends = [(MouseScrollUnit::Line, 0.05), (MouseScrollUnit::Pixel, 5.0)].map(|(unit, y)| {
        let mut app = app_with(Masking::Hybrid);
        (0..60).for_each(|_| scroll(&mut app, unit, y));
        settle(&mut app);
        offset(&app)
    });
    assert!(ends[0] < -0.3 && (ends[0] - ends[1]).abs() < 1e-4, "{ends:?}");
}

/// Each key brings back what it is for, and only that.
#[test]
fn the_keys_of_the_view_do_not_undo_one_another() {
    let mut app = app_with(Masking::Hybrid);
    let (start, view) = (footing(&mut app), camera_view(&mut app));
    press(&mut app, KeyCode::KeyL);
    wheel(&mut app, 5.0);
    settle(&mut app);
    let close = offset(&app);
    press(&mut app, KeyCode::KeyK);
    assert_eq!((azimuth(&app), offset(&app)), (ORIGINAL, close), "K turns back and stays close");
    press(&mut app, KeyCode::KeyL);
    // Another framing is the neutral view from then on.
    hold(&mut app, KeyCode::KeyC, 1);
    assert_eq!((azimuth(&app), offset(&app)), (0.0, 0.0));
    let raised = player_view(start.position, Lens::RAISED, 0.0);
    assert_eq!(camera_view(&mut app), raised);
    wheel(&mut app, 5.0);
    settle(&mut app);
    assert_ne!(camera_view(&mut app), raised);
    middle_click(&mut app);
    settle(&mut app);
    assert_eq!(camera_view(&mut app), raised);
    // Everything at once, even in the middle of a zoom and from elsewhere.
    place(&mut app, "upper-nave", -22.0, -22.0);
    wheel(&mut app, 9.0);
    app.update();
    hold(&mut app, KeyCode::Backspace, 1);
    assert_eq!((footing(&mut app), camera_view(&mut app)), (start, view));
    settle(&mut app);
    assert_eq!((footing(&mut app), camera_view(&mut app)), (start, view));
    assert_eq!(app.world().resource::<Clearance>().lift(), 0.0);
}

#[test]
fn an_inspection_keeps_the_zoom_of_the_player_camera() {
    let mut app = app_with(Masking::Hybrid);
    press(&mut app, KeyCode::KeyJ);
    wheel(&mut app, 8.0);
    // Also time to come down again from whatever was in the way.
    (0..3).for_each(|_| settle(&mut app));
    let (view, close) = (camera_view(&mut app), offset(&app));
    hold(&mut app, KeyCode::F2, 1);
    let far = app.world().resource::<Orbit>().distance;
    wheel(&mut app, 3.0);
    middle_click(&mut app);
    settle(&mut app);
    assert!(app.world().resource::<Orbit>().distance < far, "the wheel moves the inspection");
    assert_eq!(offset(&app), close);
    hold(&mut app, KeyCode::F1, 1);
    assert_eq!(*app.world().resource::<ViewMode>(), ViewMode::Player);
    assert_eq!(camera_view(&mut app), view);
    settle(&mut app);
    assert_eq!(camera_view(&mut app), view);
}

/// Walking, turning and zooming by hand, with frames of any length: the figure, the camera and what
/// gives way read one state in each of them.
#[test]
fn walking_turning_and_zooming_at_once_agree_in_every_frame() {
    let mut app = app_with(Masking::Hybrid);
    place(&mut app, "lower-plaza", 20.0, 20.0);
    app.world_mut().resource_mut::<ButtonInput<KeyCode>>().press(KeyCode::KeyW);
    app.world_mut().resource_mut::<ButtonInput<MouseButton>>().press(MouseButton::Right);
    app.update();
    let mut range = [f32::MAX, f32::MIN];
    for update in 0..240_u32 {
        let scattered = u64::from(update.wrapping_mul(2_654_435_769) >> 16);
        let step = Duration::from_micros(3_000 + scattered);
        app.insert_resource(TimeUpdateStrategy::ManualDuration(step));
        let notches = if update % 80 < 40 { 0.6 } else { -0.7 };
        app.world_mut().resource_mut::<AccumulatedMouseScroll>().delta = Vec2::Y * notches;
        mouse(&mut app, 7.0);
        agrees(&mut app);
        range = [range[0].min(distance(&app)), range[1].max(distance(&app))];
        let side = app.world().resource::<Reveal>().side();
        let judged =
            [app.world().resource::<Azimuth>().judged(), app.world().resource::<Zoom>().judged()];
        assert_eq!([side.azimuth, side.zoom], judged, "update {update}");
    }
    assert!(range[0] < 8.0 && range[1] > 35.0, "{range:?}");
}

/// All the way in, all the way out, and back to the framing, at two frame rates: the camera, the
/// decisions and the picture are the ones it began with.
#[test]
fn a_zoom_ends_where_it_began() {
    gather(&PLACES, |place| {
        for rate in [60.0, 144.0] {
            let mut table = Table::at(*place, rate);
            let name = format!("{} at {:?}, {rate} Hz", place.1, place.2);
            let start = (camera_view(&mut table.app), verdicts(&table.app));
            let shown = picture(&mut table.app);
            let [nearest, farthest] = curve(&table.app).range();
            for (to, seconds) in [(nearest, 1.1), (farthest, 1.7), (0.0, 0.6)] {
                table.zoom(to, seconds, |app| sound(app, &name));
            }
            assert!((camera_view(&mut table.app), verdicts(&table.app)) == start, "{name}");
            table.rest(1.2, |app| sound(app, &name));
            assert!((camera_view(&mut table.app), verdicts(&table.app)) == start, "{name}");
            assert!(picture(&mut table.app) == shown, "{name}");
        }
        Vec::<()>::new()
    });
}

/// Nothing but the distance changes, and what gives way follows it within the frame. From one step
/// to the next, it is the same whichever way one came.
#[test]
fn each_step_of_the_zoom_has_one_view() {
    let changes = gather(&PLACES, |place| {
        let mut table = Table::at(*place, 60.0);
        let mut steps: BTreeMap<u32, Verdicts> = BTreeMap::new();
        let [nearest, farthest] = curve(&table.app).range();
        for to in [nearest, farthest, nearest, 0.0] {
            table.zoom(to, 1.5, |app| {
                let step = app.world().resource::<Zoom>().judged();
                let now = verdicts(app);
                let known = steps.entry(step.to_bits()).or_insert_with(|| now.clone());
                assert!(*known == now, "{} at {:?}: another view from {step}", place.1, place.2);
            });
        }
        assert!(steps.len() as f32 > 0.8 * (farthest - nearest) / STEP, "{} steps", steps.len());
        let neutral = steps[&0.0_f32.to_bits()].clone();
        vec![steps.values().any(|step| *step != neutral)]
    });
    let changed = changes.iter().filter(|changed| **changed).count();
    assert!(changed > PLACES.len() / 2, "the zoom changes what gives way in {changed} places");
}

/// At every distance and from odd sides, with frames of any length, a view that stopped stands
/// still.
#[test]
fn a_view_that_stopped_zooming_stands_still() {
    gather(&PLACES, |place| {
        let mut table = Table::at(*place, 60.0);
        for (i, distance) in DISTANCES.into_iter().enumerate() {
            let offset = table.offset_of(distance);
            table.turn(73.0, 300.0, |_| ());
            // Past it and back, as a hand does.
            table.zoom(offset - 0.05, 0.4, |_| ());
            table.zoom(offset, 0.1, |_| ());
            table.rest(3.0, |_| ());
            let settled = (camera_view(&mut table.app), picture(&mut table.app));
            for update in 0..40_u32 {
                let millis = 5 + u64::from(update * 7 % 29);
                let step = TimeUpdateStrategy::ManualDuration(Duration::from_millis(millis));
                table.app.insert_resource(step);
                table.app.update();
                let now = (camera_view(&mut table.app), picture(&mut table.app));
                assert!(now == settled, "{} at {:?}, view {i}", place.1, place.2);
            }
            let step = TimeUpdateStrategy::ManualDuration(Duration::from_secs_f32(table.seconds));
            table.app.insert_resource(step);
        }
        Vec::<()>::new()
    });
}

/// Every walkway of both layouts, from close and from far, and from a few sides each.
#[test]
fn nothing_hangs_in_the_air_from_any_distance() {
    for layout in Layout::ALL {
        let spots: Vec<_> = Place::of(layout).spots(6.0).into_iter().enumerate().collect();
        let problems = gather(&spots, |(n, spot)| {
            let mut place = Place::of(layout);
            let seat = place.look(*spot, &Look::default());
            let mut out = Vec::new();
            for (i, distance) in DISTANCES.into_iter().enumerate() {
                place.side.zoom = (place.curve.offset_of(distance) / STEP).round() * STEP;
                for k in 0..4 {
                    let odd = (*n + i) as f32 * 7.5;
                    place.side.azimuth = (k as f32 * 90.0 + odd).rem_euclid(360.0);
                    let found =
                        place.judge(*spot, &seat, |scene, look| place.incoherent(scene, &look));
                    // A low kerb may stand on what is left of its wall. It hangs nowhere.
                    let loose = found.into_iter().filter(|what| !what.contains(" ends at "));
                    let from = place.side;
                    out.extend(loose.map(|what| format!("{what} from {from:?} at {spot:?}")));
                }
            }
            out
        });
        let first = &problems[..problems.len().min(8)];
        assert!(problems.is_empty(), "{layout:?}: {}, first {first:#?}", problems.len());
    }
}

/// The camera rises above what it would go through, and comes down again, without a jolt and without
/// rocking. The zoom that was asked for goes on meanwhile.
#[test]
fn getting_around_an_obstacle_is_one_smooth_move() {
    let lifts = gather(&PLACES, |place| {
        let mut table = Table::at(*place, 60.0);
        let nearest = curve(&table.app).range()[0];
        table.zoom(nearest, 1.0, |_| ());
        table.rest(2.0, |_| ());
        let lift = |app: &App| app.world().resource::<Clearance>().lift();
        let (mut former, mut way, mut turns, mut most) = (lift(&table.app), 0.0_f32, 0, 0.0_f32);
        table.turn(360.0, 60.0, |app| {
            let now = lift(app);
            let step = now - former;
            // 120 degrees per second at most.
            assert!(step.abs() < 2.0, "{} at {:?}: {step} in a frame", place.1, place.2);
            if step.abs() > 1e-3 {
                turns += u32::from(step.signum() == -way);
                way = step.signum();
            }
            (former, most) = (now, most.max(now));
            assert_eq!(offset(app), nearest);
        });
        // Up and down for each obstacle on the way around.
        assert!(turns <= 16, "{} at {:?}: {turns} turns", place.1, place.2);
        vec![most]
    });
    assert!(lifts.iter().any(|most| *most > 10.0), "{lifts:?}");
    assert!(lifts.iter().all(|most| (0.0..=28.1).contains(most)), "{lifts:?}");
}

/// A figure that is seen from the framing is seen from close as well, but for a few places.
#[test]
fn no_distance_hides_the_figure_much_more_than_the_framing() {
    let shares: Vec<_> =
        Layout::ALL.iter().flat_map(|layout| (0..4).map(move |k| (*layout, k))).collect();
    let lost = gather(&shares, |&(layout, k)| {
        let spots = Place::of(layout).spots(6.0);
        // Long frames, so that a view settles in a few of them.
        let mut app = app_in(layout, Masking::Hybrid);
        let second = TimeUpdateStrategy::ManualDuration(Duration::from_secs(1));
        app.insert_resource(second).insert_resource(Autopilot);
        let mut out = Vec::new();
        for (n, spot) in spots.iter().enumerate().skip(k).step_by(4) {
            let map = &app.world().resource::<LogicalWorld>().0.map;
            let floor = map.surface(spot.surface).unwrap().name.clone();
            face(&mut app, &floor, spot.position.xz().to_array(), Vec2::NEG_Y);
            for (i, distance) in DISTANCES.into_iter().enumerate() {
                let offset = curve(&app).offset_of(distance);
                *app.world_mut().resource_mut::<Zoom>() = Zoom::default().at(offset);
                for side in 0..4 {
                    let side = side as f32 * 90.0 + n as f32 * 7.5;
                    *app.world_mut().resource_mut::<Azimuth>() = Azimuth::default().at(side);
                    (0..4).for_each(|_| app.update());
                    out.push((i, app.world().resource::<Sight>().lost));
                }
            }
        }
        out
    });
    let mut hidden = [0; DISTANCES.len()];
    lost.iter().for_each(|(i, lost)| hidden[*i] += usize::from(*lost));
    let views = lost.len() / DISTANCES.len();
    println!("{hidden:?} of {views}");
    assert!(views > 800 && hidden.iter().all(|h| h * 20 < views), "{hidden:?} of {views}");
}

/// No wall slides or blinks while the camera goes in and out at the pace of a hand.
#[test]
fn few_things_come_back_right_after_they_left() {
    let counts = gather(&PLACES, |place| {
        let mut table = Table::at(*place, 60.0);
        let [nearest, farthest] = curve(&table.app).range();
        let mut blinks = Blinks::default();
        for to in [nearest, farthest, 0.0] {
            table.zoom(to, 2.5, |app| blinks.read(app));
        }
        vec![blinks]
    });
    hardly_blink(&counts, 2_000, 0.01);
}
