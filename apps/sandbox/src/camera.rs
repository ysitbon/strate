//! Three-quarter player camera that turns around the figure and comes closer, and a free orbit for
//! inspection.

use bevy::anti_alias::smaa::{Smaa, SmaaPreset};
use bevy::core_pipeline::tonemapping::Tonemapping;
use bevy::input::mouse::{AccumulatedMouseMotion, AccumulatedMouseScroll};
use bevy::pbr::{DistanceFog, FogFalloff, ScreenSpaceAmbientOcclusion};
use bevy::prelude::*;
use bevy::render::view::NoIndirectDrawing;

use crate::LogicalWorld;
use crate::azimuth::Azimuth;
use crate::clearance::Clearance;
use crate::explorer::{Autopilot, Explorer};
use crate::lighting::HAZE;
use crate::reveal;
use crate::scenes::Scene;
use crate::schedule::Phase;
use crate::zoom::{Viewpoint, notches};

/// Vertical field of view of the inspection camera, in degrees.
const FIELD_OF_VIEW: f32 = Lens::P1.field_of_view;
/// The camera aims at the middle of the body.
pub const AIM_HEIGHT: f32 = 0.9;
/// The camera draws nothing closer than this, in meters. A solid that reaches there is seen cut open.
pub const NEAR: f32 = 0.5;
/// Room around that place that has to be free, in meters. The corners of the near plane are that far
/// from its middle.
pub const ROOM: f32 = 0.26;
/// Time constant of the tracking filter, in seconds.
const TRACKING: f32 = 0.12;
/// The camera has arrived once it is this close, in meters. Less than a hundredth of a pixel.
const ARRIVED: f32 = 1e-4;

/// How the player camera frames the figure. Angles are in degrees.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lens {
    pub distance: f32,
    pub pitch: f32,
    pub field_of_view: f32,
}

impl Lens {
    /// The framing of P1, kept as the reference for every comparison.
    pub const P1: Self = Self { distance: 30.7, pitch: 40.0, field_of_view: 28.0 };
    /// Looks further down, so that foreground buildings cover less ground.
    pub const RAISED: Self = Self { distance: 33.0, pitch: 48.0, field_of_view: 28.0 };
    /// The direction of P1 from further away. More of the city, a smaller figure.
    pub const DISTANT: Self = Self { distance: 40.0, ..Self::P1 };
    pub const REMOTE: Self = Self { distance: 50.0, ..Self::P1 };
}

impl Default for Lens {
    fn default() -> Self {
        Self::P1
    }
}

/// Middle of the near plane of a camera that looks at a point.
pub fn near_plane(at: Vec3, eye: Vec3) -> Vec3 {
    eye + (at - eye).normalize_or_zero() * NEAR
}

/// A lens, and how far above the middle of the body it aims, in meters. The figure stands lower on
/// screen for it, and stays on the axis around which the view turns.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    pub lens: Lens,
    pub raise: f32,
}

impl From<Lens> for Look {
    fn from(lens: Lens) -> Self {
        Self { lens, raise: 0.0 }
    }
}

#[derive(Resource, Clone, Copy, Debug, PartialEq)]
pub enum Framing {
    P1,
    Raised,
    Distant,
    Remote,
    /// Set from the tuning panel.
    Custom(Lens),
}

impl Framing {
    pub fn lens(self) -> Lens {
        match self {
            Self::P1 => Lens::P1,
            Self::Raised => Lens::RAISED,
            Self::Distant => Lens::DISTANT,
            Self::Remote => Lens::REMOTE,
            Self::Custom(lens) => lens,
        }
    }

    /// The preset with this lens, or a custom framing.
    pub fn of(lens: Lens) -> Self {
        let presets = [Self::P1, Self::Raised, Self::Distant, Self::Remote];
        presets.into_iter().find(|f| f.lens() == lens).unwrap_or(Self::Custom(lens))
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::P1 => "P1",
            Self::Raised => "raised",
            Self::Distant => "40 m",
            Self::Remote => "50 m",
            Self::Custom(_) => "custom",
        }
    }
}

impl FromWorld for Framing {
    /// The first framing of the layout.
    fn from_world(world: &mut World) -> Self {
        Scene::of(world.resource::<LogicalWorld>().0.layout()).framings[0]
    }
}

/// The last custom framing, so that the preset key can come back to it.
#[derive(Resource, Default)]
pub struct LastCustom(Option<Lens>);

#[derive(Resource, Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum ViewMode {
    #[default]
    Player,
    Inspect,
}

/// Point currently framed by the player camera, after smoothing.
#[derive(Resource, Default)]
pub struct Tracking(Option<Vec3>);

impl Tracking {
    /// Forgets the current framing so that the next frame snaps to the figure.
    pub fn snap(&mut self) {
        self.0 = None;
    }

    pub fn point(&self) -> Option<Vec3> {
        self.0
    }

    /// Goes on from a point framed earlier.
    pub fn resume(&mut self, point: Vec3) {
        self.0 = Some(point);
    }
}

/// Inspection orbit. Angles are in degrees.
#[derive(Resource, Clone, Copy, Debug, PartialEq)]
pub struct Orbit {
    pub focus: Vec3,
    pub yaw: f32,
    pub pitch: f32,
    pub distance: f32,
}

impl FromWorld for Orbit {
    fn from_world(world: &mut World) -> Self {
        Scene::of(world.resource::<LogicalWorld>().0.layout()).overview
    }
}

/// Present when the GPU may choose the order in which parts are drawn. For comparison only.
#[derive(Resource)]
pub struct AnyOrder;

pub fn plugin(app: &mut App) {
    app.init_resource::<ViewMode>()
        .init_resource::<Tracking>()
        .init_resource::<Framing>()
        .init_resource::<LastCustom>()
        .init_resource::<Orbit>()
        .add_systems(Startup, spawn)
        .add_systems(
            Update,
            (
                (choose_mode.run_if(not(resource_exists::<Autopilot>)), choose_framing)
                    .chain()
                    .in_set(Phase::Steer),
                (orbit.run_if(not(resource_exists::<Autopilot>)), track).in_set(Phase::Camera),
                // What was just decided to stay may be in the way of the camera.
                frame.after(reveal::update).before(Phase::Occlude),
            ),
        );
}

/// Unit vector from the target toward the camera.
fn direction(yaw: f32, pitch: f32) -> Vec3 {
    let (yaw, pitch) = (yaw.to_radians(), pitch.to_radians());
    Vec3::new(yaw.sin() * pitch.cos(), pitch.sin(), yaw.cos() * pitch.cos())
}

/// Screen-up and screen-right directions of a player camera, projected onto the ground.
pub fn plan_axes(azimuth: f32) -> (Vec2, Vec2) {
    let (sin, cos) = azimuth.to_radians().sin_cos();
    (Vec2::new(-sin, -cos), Vec2::new(cos, -sin))
}

/// Exact player framing around a point between the feet, from an angle in degrees.
pub fn player_view(feet: Vec3, look: impl Into<Look>, azimuth: f32) -> Transform {
    let Look { lens, raise } = look.into();
    let target = feet + Vec3::Y * (AIM_HEIGHT + raise);
    Transform::from_translation(target + direction(azimuth, lens.pitch) * lens.distance)
        .looking_at(target, Vec3::Y)
}

pub fn ambient_occlusion() -> ScreenSpaceAmbientOcclusion {
    ScreenSpaceAmbientOcclusion { radius: 1.6, ..default() }
}

fn spawn(mut commands: Commands, any_order: Option<Res<AnyOrder>>) {
    let mut camera = commands.spawn((
        Camera3d::default(),
        Projection::Perspective(PerspectiveProjection {
            fov: FIELD_OF_VIEW.to_radians(),
            near: NEAR,
            far: 900.0,
            ..default()
        }),
        Tonemapping::AcesFitted,
        Msaa::Off,
        Smaa { preset: SmaaPreset::High },
        ambient_occlusion(),
        DistanceFog {
            color: HAZE,
            falloff: FogFalloff::Linear { start: 40.0, end: 160.0 },
            ..default()
        },
    ));
    // Where two surfaces cross, some pixels are exactly as far on both, and the last one drawn
    // shows. Culling on the GPU lists what it keeps in whatever order its threads finish, so
    // those pixels would blink at rest. The CPU already culls, in a stable order.
    if any_order.is_none() {
        camera.insert(NoIndirectDrawing);
    }
}

/// Settled before the figure moves, which only happens in one of the modes.
pub fn choose_mode(
    keys: Res<ButtonInput<KeyCode>>,
    world: Res<LogicalWorld>,
    mut mode: ResMut<ViewMode>,
    mut tracking: ResMut<Tracking>,
    mut orbit: ResMut<Orbit>,
) {
    if keys.any_just_pressed([KeyCode::F1, KeyCode::Backspace]) {
        mode.set_if_neq(ViewMode::Player);
        tracking.snap();
    }
    if keys.just_pressed(KeyCode::Backspace) {
        orbit.set_if_neq(Scene::of(world.0.layout()).overview);
    }
    if keys.just_pressed(KeyCode::F2) {
        mode.set_if_neq(ViewMode::Inspect);
    }
}

/// Goes through the framings of the layout, then the custom one if there is any. A restart comes
/// back to the first.
pub fn choose_framing(
    keys: Res<ButtonInput<KeyCode>>,
    world: Res<LogicalWorld>,
    mut framing: ResMut<Framing>,
    mut last: ResMut<LastCustom>,
) {
    if let Framing::Custom(lens) = *framing {
        last.0 = Some(lens);
    }
    if keys.just_pressed(KeyCode::KeyC) {
        let presets = Scene::of(world.0.layout()).framings;
        let custom = last.0.map(Framing::Custom);
        let mut cycle = presets.iter().copied().chain(custom);
        *framing = cycle.find(|f| f == &*framing).and(cycle.next()).unwrap_or(presets[0]);
    }
    if keys.just_pressed(KeyCode::Backspace) {
        framing.set_if_neq(Scene::of(world.0.layout()).framings[0]);
    }
}

fn orbit(
    mode: Res<ViewMode>,
    buttons: Res<ButtonInput<MouseButton>>,
    keys: Res<ButtonInput<KeyCode>>,
    motion: Res<AccumulatedMouseMotion>,
    scroll: Res<AccumulatedMouseScroll>,
    time: Res<Time>,
    mut orbit: ResMut<Orbit>,
) {
    if *mode != ViewMode::Inspect {
        return;
    }
    let mut next = *orbit;
    if buttons.any_pressed([MouseButton::Left, MouseButton::Right]) {
        next.yaw -= motion.delta.x * 0.25;
        next.pitch = (next.pitch + motion.delta.y * 0.2).clamp(-10.0, 88.0);
    }
    next.distance = (next.distance * (-notches(&scroll) * 0.12).exp()).clamp(8.0, 420.0);
    let held = |codes: [KeyCode; 2]| f32::from(keys.any_pressed(codes));
    let ahead = held([KeyCode::KeyW, KeyCode::ArrowUp]) - held([KeyCode::KeyS, KeyCode::ArrowDown]);
    let right =
        held([KeyCode::KeyD, KeyCode::ArrowRight]) - held([KeyCode::KeyA, KeyCode::ArrowLeft]);
    let up = held([KeyCode::KeyE, KeyCode::PageUp]) - held([KeyCode::KeyQ, KeyCode::PageDown]);
    let (forward, across) = plan_axes(next.yaw);
    let level = forward * ahead + across * right;
    let pan = Vec3::new(level.x, up, level.y);
    next.focus += pan * time.delta_secs() * next.distance * 0.4;
    orbit.set_if_neq(next);
}

/// Moves part of the way toward a point, and stops there.
///
/// Interpolation alone never ends: rounding depends on the share, thus on the duration of each
/// frame. The camera would keep trembling by a few millionths of a meter, enough for an edge
/// that falls between two pixels to blink.
fn approach(from: Vec3, to: Vec3, share: f32) -> Vec3 {
    let next = from.lerp(to, share);
    if next.distance_squared(to) < ARRIVED * ARRIVED { to } else { next }
}

/// Follows the figure with the point that the player camera turns around.
pub fn track(time: Res<Time>, explorer: Single<&Explorer>, mut tracking: ResMut<Tracking>) {
    let feet = explorer.footing.position;
    let blend = 1.0 - (-time.delta_secs() / TRACKING).exp();
    // A jump between landmarks is a cut, not a pan across the district.
    let tracked = match tracking.0 {
        Some(previous) if previous.distance(feet) < 12.0 => approach(previous, feet, blend),
        _ => feet,
    };
    tracking.0 = Some(tracked);
}

/// Puts the camera where everything above says it is.
pub fn frame(
    mode: Res<ViewMode>,
    orbit: Res<Orbit>,
    (viewpoint, azimuth): (Viewpoint, Res<Azimuth>),
    clearance: Res<Clearance>,
    tracking: Res<Tracking>,
    camera: Single<(&mut Transform, &mut Projection, &mut DistanceFog), With<Camera3d>>,
) {
    let (mut transform, mut projection, mut fog) = camera.into_inner();
    let (view, distance, field_of_view) = match *mode {
        ViewMode::Player => {
            let look = viewpoint.curve().lifted(viewpoint.zoom().offset(), clearance.lift());
            let view = player_view(tracking.0.unwrap_or_default(), look, azimuth.degrees());
            (view, look.lens.distance, look.lens.field_of_view)
        }
        ViewMode::Inspect => {
            let offset = direction(orbit.yaw, orbit.pitch) * orbit.distance;
            let view =
                Transform::from_translation(orbit.focus + offset).looking_at(orbit.focus, Vec3::Y);
            (view, orbit.distance, FIELD_OF_VIEW)
        }
    };
    transform.set_if_neq(view);
    let shown = field_of_view.to_radians();
    if matches!(&*projection, Projection::Perspective(p) if p.fov != shown)
        && let Projection::Perspective(perspective) = &mut *projection
    {
        perspective.fov = shown;
    }
    // Haze starts behind the subject, whatever the distance of the camera.
    fog.falloff = FogFalloff::Linear { start: distance + 8.0, end: distance + 135.0 };
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::azimuth::ORIGINAL;

    #[test]
    fn the_figure_fills_about_nine_percent_of_the_screen() {
        let view = player_view(Vec3::ZERO, Lens::P1, ORIGINAL).to_matrix().inverse();
        let screen_y = |p: Vec3| {
            let v = view.transform_point3(p);
            v.y / -v.z / (FIELD_OF_VIEW.to_radians() * 0.5).tan() * 0.5
        };
        let height = screen_y(Vec3::Y * 1.8) - screen_y(Vec3::ZERO);
        assert!((0.085..0.095).contains(&height), "{height}");
        assert!(screen_y(Vec3::Y * AIM_HEIGHT).abs() < 1e-4);
    }

    #[test]
    fn controls_follow_the_screen_axes() {
        for azimuth in (0..720).map(|half| half as f32 * 0.5) {
            let view = player_view(Vec3::ZERO, Lens::P1, azimuth);
            let (ahead, right) = plan_axes(azimuth);
            let flat = |v: Vec3| Vec2::new(v.x, v.z).normalize();
            assert!(ahead.distance(flat(*view.forward())) < 1e-4, "{azimuth}");
            assert!(right.distance(flat(*view.right())) < 1e-4, "{azimuth}");
        }
    }
}
