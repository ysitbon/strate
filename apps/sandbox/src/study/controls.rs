//! Keys that switch the treatment, and the label that tells which one is in use.
//!
//! A switch changes nothing else: the figure, the camera and the world stay as they are.

use bevy::prelude::*;

use crate::camera::ViewMode;
use crate::explorer::Autopilot;
use crate::occlusion::{self, Masking, OcclusionSettings};
use crate::schedule::Phase;
use crate::study::radial::Variant;
use crate::study::report::summary;
use crate::study::system::Study;
use crate::study::watch::Treatment;

/// What the keys come back to.
#[derive(Resource, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Choice {
    last: Masking,
    variant: Variant,
}

impl Default for Choice {
    fn default() -> Self {
        Self { last: Masking::Sphere, variant: Variant::Sphere }
    }
}

fn reveal(variant: Variant) -> Masking {
    match variant {
        Variant::Sphere => Masking::Sphere,
        Variant::Projected => Masking::Projection,
    }
}

impl Choice {
    /// B goes from A to B and back. From any other view, it returns to the last of the two.
    fn swapped(self, now: Masking) -> Masking {
        match now.treatment() {
            Some(Treatment::Removal) => reveal(self.variant),
            Some(Treatment::Reveal(_)) => Masking::Removal,
            None => self.last,
        }
    }

    /// N shows B, then its other variant.
    fn varied(self, now: Masking) -> Masking {
        match now.treatment() {
            Some(Treatment::Reveal(Variant::Sphere)) => Masking::Projection,
            Some(Treatment::Reveal(Variant::Projected)) => Masking::Sphere,
            _ => reveal(self.variant),
        }
    }

    /// H goes to the hybrid view and back.
    fn based(self, now: Masking) -> Masking {
        if now.treatment().is_some() { Masking::Hybrid } else { self.last }
    }

    fn remember(&mut self, now: Masking) {
        if let Some(treatment) = now.treatment() {
            self.last = now;
            if let Treatment::Reveal(variant) = treatment {
                self.variant = variant;
            }
        }
    }
}

/// Name of a view on screen and in the recordings.
pub fn name(masking: Masking) -> &'static str {
    match masking {
        Masking::Off => "no masking",
        Masking::Legacy => "legacy",
        Masking::Dissolve => "dissolve",
        Masking::Hybrid => "HYBRID baseline",
        Masking::Removal => "A  architectural removal",
        Masking::Sphere => "B  radial reveal, world sphere",
        Masking::Projection => "B  radial reveal, projected",
    }
}

#[derive(Component)]
pub struct Label;

pub fn plugin(app: &mut App) {
    app.init_resource::<Choice>().add_systems(
        Update,
        choose
            .after(occlusion::toggle)
            .in_set(Phase::Edit)
            .run_if(not(resource_exists::<Autopilot>)),
    );
}

/// The label needs a window.
pub fn label_plugin(app: &mut App) {
    app.add_systems(Startup, spawn).add_systems(Update, refresh.after(Phase::Occlude));
}

pub fn choose(
    keys: Res<ButtonInput<KeyCode>>,
    mut choice: ResMut<Choice>,
    mut settings: ResMut<OcclusionSettings>,
) {
    let now = settings.masking();
    let mut next = *choice;
    next.remember(now);
    let asked = if keys.just_pressed(KeyCode::KeyB) {
        next.swapped(now)
    } else if keys.just_pressed(KeyCode::KeyN) {
        next.varied(now)
    } else if keys.just_pressed(KeyCode::KeyH) {
        next.based(now)
    } else {
        now
    };
    next.remember(asked);
    choice.set_if_neq(next);
    if asked != now {
        *settings = OcclusionSettings::starting_with(asked);
    }
}

fn spawn(mut commands: Commands) {
    commands.spawn((
        Label,
        Text::default(),
        TextFont::from_font_size(13.0),
        TextColor(Color::srgba(1.0, 1.0, 1.0, 0.85)),
        Node {
            position_type: PositionType::Absolute,
            bottom: px(12),
            left: px(14),
            padding: UiRect::axes(px(10), px(6)),
            ..default()
        },
        BackgroundColor(Color::srgba(0.06, 0.08, 0.1, 0.72)),
    ));
}

fn refresh(
    mode: Res<ViewMode>,
    settings: Res<OcclusionSettings>,
    (study, blocks): (Res<Study>, Res<crate::study::Blocks>),
    mut label: Single<&mut Text, With<Label>>,
) {
    let mut next = format!(
        "camera: {}\nB: A or B   N: sphere or projected   H: hybrid baseline",
        name(settings.masking())
    );
    if *mode == ViewMode::Player && study.treatment().is_some() {
        next = format!("{next}\n{}", summary(&study, &blocks));
    }
    if label.0 != next {
        label.0 = next;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_go_back_and_forth_and_remember_the_variant() {
        let mut choice = Choice::default();
        let mut now = Masking::Hybrid;
        let mut press = |key: fn(Choice, Masking) -> Masking| {
            choice.remember(now);
            now = key(choice, now);
            choice.remember(now);
            now
        };
        assert_eq!(press(Choice::swapped), Masking::Sphere, "the preferred candidate comes first");
        assert_eq!(press(Choice::swapped), Masking::Removal);
        assert_eq!(press(Choice::based), Masking::Hybrid);
        assert_eq!(press(Choice::based), Masking::Removal);
        assert_eq!(press(Choice::varied), Masking::Sphere);
        assert_eq!(press(Choice::varied), Masking::Projection);
        assert_eq!(press(Choice::swapped), Masking::Removal);
        assert_eq!(press(Choice::swapped), Masking::Projection, "the variant is kept");
        assert_eq!(press(Choice::varied), Masking::Sphere);
    }
}
