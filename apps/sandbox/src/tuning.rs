//! Adjusts the view while playing, for quick comparisons by a person.

use bevy::ecs::system::SystemParam;
use bevy::prelude::*;

use crate::azimuth::TurnSettings;
use crate::camera::{Framing, Lens};
use crate::dissolve::DissolveSettings;
use crate::occlusion::OcclusionSettings;
use crate::partitions::{InteriorWalls, Policy};
use crate::region::RegionSettings;
use crate::reveal::RevealSettings;
use crate::schedule::Phase;
use crate::verdict::VerdictSettings;
use crate::zoom::{Curve, ZoomSettings};

/// Seconds a key is held before it repeats, then between two repeats.
const HOLD: f32 = 0.35;
const REPEAT: f32 = 0.07;

/// Everything on the panel, gathered so that one accessor can reach each value.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Dials {
    shape: DissolveSettings,
    region: RegionSettings,
    reveal: RevealSettings,
    rules: VerdictSettings,
    pub lens: Lens,
    turns: TurnSettings,
    zooms: ZoomSettings,
}

impl Dials {
    /// Every value with its name.
    pub fn labelled(&self) -> impl Iterator<Item = (&'static str, f32)> {
        DIALS.iter().map(|dial| (dial.label, dial.read(self)))
    }

    pub fn walls(&self) -> InteriorWalls {
        self.rules.walls
    }

    pub fn set_policy(&mut self, policy: Policy) {
        self.rules.walls.policy = policy;
    }

    /// Changes one value. An unknown name changes nothing.
    pub fn set(&mut self, label: &str, value: f32) {
        if let Some(dial) = DIALS.iter().find(|dial| dial.label == label) {
            *(dial.value)(self) = value;
        }
    }
}

/// The settings behind the dials, for whoever has to save or restore them.
#[derive(SystemParam)]
pub struct Settings<'w> {
    shape: Res<'w, DissolveSettings>,
    region: Res<'w, RegionSettings>,
    reveal: Res<'w, RevealSettings>,
    rules: Res<'w, VerdictSettings>,
    framing: Res<'w, Framing>,
    masking: Res<'w, OcclusionSettings>,
    turns: Res<'w, TurnSettings>,
    zooms: Res<'w, ZoomSettings>,
}

impl Settings<'_> {
    pub fn rules(&self) -> VerdictSettings {
        *self.rules
    }

    pub fn curve(&self) -> Curve {
        Curve::around(self.framing.lens(), &self.zooms)
    }

    pub fn dials(&self) -> Dials {
        Dials {
            shape: *self.shape,
            region: *self.region,
            reveal: *self.reveal,
            rules: *self.rules,
            lens: self.framing.lens(),
            turns: *self.turns,
            zooms: *self.zooms,
        }
    }

    /// Whether anything that shapes the view was changed since the last look.
    pub fn changed(&self) -> bool {
        self.shape.is_changed()
            || self.region.is_changed()
            || self.reveal.is_changed()
            || self.rules.is_changed()
            || self.framing.is_changed()
            || self.zooms.is_changed()
            || self.masking.is_changed()
    }
}

/// Puts saved values back.
pub fn restore(commands: &mut Commands, dials: &Dials) {
    commands.insert_resource(dials.shape);
    commands.insert_resource(dials.region);
    commands.insert_resource(dials.reveal);
    commands.insert_resource(dials.rules);
    commands.insert_resource(Framing::of(dials.lens));
    commands.insert_resource(dials.turns);
    commands.insert_resource(dials.zooms);
}

/// Height of the walls between rooms while they all end at one.
pub const PARTITION_HEIGHT: &str = "partition height";
/// How the controls turn the player camera.
pub const TURNING: [&str; 2] = ["mouse turn", "key turn"];
/// How they bring it closer, and how far.
pub const ZOOMING: [&str; 5] =
    ["wheel zoom", "zoom time", "nearest zoom", "farthest zoom", "figure lowered"];

struct Dial {
    label: &'static str,
    unit: &'static str,
    step: f32,
    range: [f32; 2],
    value: fn(&mut Dials) -> &mut f32,
}

const fn dial(
    label: &'static str,
    unit: &'static str,
    step: f32,
    range: [f32; 2],
    value: fn(&mut Dials) -> &mut f32,
) -> Dial {
    Dial { label, unit, step, range, value }
}

const DIALS: [Dial; 26] = [
    dial("inner radius", "m", 0.1, [0.3, 6.0], |d| &mut d.shape.inner_radius),
    dial("outer radius", "m", 0.1, [0.4, 10.0], |d| &mut d.shape.outer_radius),
    dial("anticipation", "m", 0.25, [0.0, 10.0], |d| &mut d.region.anticipation),
    dial("fade out", "s", 0.02, [0.0, 1.0], |d| &mut d.region.timing.fade_out),
    dial("fade in", "s", 0.02, [0.0, 1.5], |d| &mut d.region.timing.fade_in),
    dial("return delay", "s", 0.05, [0.0, 1.0], |d| &mut d.region.timing.return_delay),
    dial("noise intensity", "", 0.05, [0.0, 1.0], |d| &mut d.shape.noise_intensity),
    dial("noise scale", "px", 1.0, [1.0, 8.0], |d| &mut d.shape.noise_scale),
    dial("cut height", "m", 0.1, [0.0, 3.0], |d| &mut d.rules.cut_height),
    dial(PARTITION_HEIGHT, "m", 0.1, [0.5, 3.0], |d| &mut d.rules.walls.low),
    dial("obstruction", "", 0.01, [0.01, 1.0], |d| &mut d.rules.obstruction),
    dial("ground reach", "m", 0.5, [3.0, 16.0], |d| &mut d.reveal.reach),
    dial("doorway reach", "m", 0.25, [0.0, 10.0], |d| &mut d.reveal.approach),
    dial("mass fade out", "s", 0.05, [0.0, 2.0], |d| &mut d.reveal.timing.fade_out),
    dial("mass fade in", "s", 0.05, [0.0, 2.0], |d| &mut d.reveal.timing.fade_in),
    dial("mass delay", "s", 0.05, [0.0, 2.0], |d| &mut d.reveal.timing.return_delay),
    dial("camera distance", "m", 0.5, [15.0, 60.0], |d| &mut d.lens.distance),
    dial("camera pitch", "deg", 1.0, [20.0, 75.0], |d| &mut d.lens.pitch),
    dial("field of view", "deg", 1.0, [15.0, 60.0], |d| &mut d.lens.field_of_view),
    dial(TURNING[0], "deg/px", 0.05, [0.05, 1.0], |d| &mut d.turns.sensitivity),
    dial(TURNING[1], "s", 0.05, [0.0, 1.5], |d| &mut d.turns.duration),
    dial(ZOOMING[0], "ln", 0.02, [0.02, 0.4], |d| &mut d.zooms.step),
    dial(ZOOMING[1], "s", 0.05, [0.0, 1.5], |d| &mut d.zooms.duration),
    dial(ZOOMING[2], "m", 0.5, [4.0, 14.0], |d| &mut d.zooms.nearest),
    dial(ZOOMING[3], "m", 5.0, [30.0, 100.0], |d| &mut d.zooms.farthest),
    dial(ZOOMING[4], "", 0.01, [0.0, 0.2], |d| &mut d.zooms.lowered),
];

impl Dial {
    fn read(&self, dials: &Dials) -> f32 {
        *(self.value)(&mut dials.clone())
    }

    fn turn(&self, dials: &mut Dials, notches: f32) {
        let value = (self.value)(dials);
        // Whole steps, so that going up then down returns to the same value.
        let steps = (*value / self.step).round() + notches;
        *value = (steps * self.step).clamp(self.range[0], self.range[1]);
    }

    fn reset(&self, dials: &mut Dials) {
        *(self.value)(dials) = self.read(&Dials::default());
    }
}

#[derive(Resource, Default)]
struct Panel {
    open: bool,
    selected: usize,
    /// Seconds before the held key repeats.
    wait: f32,
}

#[derive(Component)]
pub struct Board;

pub fn plugin(app: &mut App) {
    app.init_resource::<Panel>()
        .add_systems(Startup, spawn)
        // The camera of this frame already follows a dial turned in it.
        .add_systems(Update, (adjust.before(Phase::Steer), refresh).chain());
}

fn spawn(mut commands: Commands) {
    commands.spawn((
        Board,
        Text::default(),
        TextFont::from_font_size(13.0),
        TextColor(Color::srgba(1.0, 1.0, 1.0, 0.85)),
        Node {
            position_type: PositionType::Absolute,
            top: px(12),
            right: px(14),
            padding: UiRect::axes(px(10), px(6)),
            ..default()
        },
        BackgroundColor(Color::srgba(0.06, 0.08, 0.1, 0.72)),
        Visibility::Hidden,
    ));
}

fn adjust(
    time: Res<Time<Real>>,
    keys: Res<ButtonInput<KeyCode>>,
    mut panel: ResMut<Panel>,
    mut shape: ResMut<DissolveSettings>,
    mut region: ResMut<RegionSettings>,
    mut reveal: ResMut<RevealSettings>,
    mut rules: ResMut<VerdictSettings>,
    mut framing: ResMut<Framing>,
    (mut turns, mut zooms): (ResMut<TurnSettings>, ResMut<ZoomSettings>),
) {
    let before = Dials {
        shape: *shape,
        region: *region,
        reveal: *reveal,
        rules: *rules,
        lens: framing.lens(),
        turns: *turns,
        zooms: *zooms,
    };
    if keys.just_pressed(KeyCode::KeyT) {
        panel.open = !panel.open;
        if !panel.open {
            info!("{before:?}");
        }
    }
    if !panel.open {
        return;
    }
    let count = DIALS.len();
    if keys.just_pressed(KeyCode::BracketLeft) {
        panel.selected = (panel.selected + count - 1) % count;
    }
    if keys.just_pressed(KeyCode::BracketRight) {
        panel.selected = (panel.selected + 1) % count;
    }
    let mut next = before;
    let dial = &DIALS[panel.selected];
    let less = [KeyCode::Minus, KeyCode::NumpadSubtract];
    let more = [KeyCode::Equal, KeyCode::NumpadAdd];
    let notches = f32::from(keys.any_pressed(more)) - f32::from(keys.any_pressed(less));
    if keys.any_just_pressed(less) || keys.any_just_pressed(more) {
        panel.wait = HOLD;
        dial.turn(&mut next, notches);
    } else if notches != 0.0 {
        panel.wait -= time.delta_secs();
        if panel.wait <= 0.0 {
            panel.wait = REPEAT;
            dial.turn(&mut next, notches);
        }
    }
    if keys.just_pressed(KeyCode::KeyR) {
        dial.reset(&mut next);
    }
    if keys.just_pressed(KeyCode::Delete) {
        // The policy has its own key. Losing it here would spoil a comparison.
        let policy = next.rules.walls.policy;
        next = Dials::default();
        next.rules.walls.policy = policy;
    }
    shape.set_if_neq(next.shape);
    region.set_if_neq(next.region);
    reveal.set_if_neq(next.reveal);
    rules.set_if_neq(next.rules);
    turns.set_if_neq(next.turns);
    zooms.set_if_neq(next.zooms);
    if next.lens != before.lens {
        *framing = Framing::Custom(next.lens);
    }
}

fn refresh(
    panel: Res<Panel>,
    shape: Res<DissolveSettings>,
    region: Res<RegionSettings>,
    reveal: Res<RevealSettings>,
    rules: Res<VerdictSettings>,
    (framing, turns, zooms): (Res<Framing>, Res<TurnSettings>, Res<ZoomSettings>),
    board: Single<(&mut Text, &mut Visibility), With<Board>>,
) {
    let (mut text, mut visibility) = board.into_inner();
    visibility.set_if_neq(if panel.open { Visibility::Inherited } else { Visibility::Hidden });
    if !panel.open {
        return;
    }
    let dials = Dials {
        shape: *shape,
        region: *region,
        reveal: *reveal,
        rules: *rules,
        lens: framing.lens(),
        turns: *turns,
        zooms: *zooms,
    };
    let mut next = format!("camera: {}\n", framing.name());
    for (i, dial) in DIALS.iter().enumerate() {
        let mark = if i == panel.selected { '>' } else { ' ' };
        let value = dial.read(&dials);
        let changed = if value == dial.read(&Dials::default()) { ' ' } else { '*' };
        next += &format!("{mark} {:<16}{value:>6.2} {:<4}{changed}\n", dial.label, dial.unit);
    }
    next += "[ ] select   - = adjust\nR reset one   Del reset all";
    if text.0 != next {
        text.0 = next;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_dial_moves_its_own_value_and_comes_back() {
        for dial in &DIALS {
            let start = Dials::default();
            let mut dials = start;
            let away = if dial.read(&start) < dial.range[1] { 1.0 } else { -1.0 };
            dial.turn(&mut dials, away);
            let moved = DIALS.iter().filter(|d| d.read(&dials) != d.read(&start));
            assert_eq!(moved.map(|d| d.label).collect::<Vec<_>>(), [dial.label]);
            dial.turn(&mut dials, -away);
            assert!((dial.read(&dials) - dial.read(&start)).abs() < dial.step, "{}", dial.label);
            dial.turn(&mut dials, 1e6);
            assert_eq!(dial.read(&dials), dial.range[1]);
            dial.reset(&mut dials);
            assert_eq!(dials, start);
        }
    }
}
