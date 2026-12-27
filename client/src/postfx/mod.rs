//! ReShade-style post-processing effects
//! Toggle with F2
use crate::combat::ScreenShake;
use crate::*;
use bevy::post_process::{
    bloom::Bloom,
    effect_stack::{ChromaticAberration, Vignette},
};
use bevy::render::view::{ColorGrading, ColorGradingGlobal, ColorGradingSection};

/// Color fringe at full impact, as a fraction of the screen.
const IMPACT_FRINGE: f32 = 0.018;

#[derive(Resource)]
pub struct PostFxEnabled(pub bool);

impl Default for PostFxEnabled {
    fn default() -> Self {
        Self(true)
    }
}

pub fn plugin(app: &mut App) {
    app.init_resource::<PostFxEnabled>()
        .add_systems(
            OnEnter(InRun),
            setup_postfx.run_if(|fx: Res<PostFxEnabled>| fx.0),
        )
        .add_systems(OnExit(InRun), clear_postfx)
        .add_systems(
            Update,
            (toggle_postfx, split_colors_on_impact).run_if(in_state(Screen::Gameplay)),
        );
}

/// Glow for bright strikes, dark corners for focus, and a lens that impacts can split.
fn lens_preset() -> impl Bundle {
    (
        Bloom {
            intensity: 0.17,
            ..Bloom::NATURAL
        },
        Vignette {
            intensity: 0.5,
            radius: 1.1,
            smoothness: 1.2,
            ..default()
        },
        ChromaticAberration {
            intensity: 0.0,
            ..default()
        },
    )
}

fn split_colors_on_impact(
    session: Res<Session>,
    shake: Res<ScreenShake>,
    mut lens: Query<&mut ChromaticAberration>,
) {
    let energy = if session.screen_shake {
        shake.energy()
    } else {
        0.0
    };
    for mut aberration in &mut lens {
        if aberration.intensity != energy * IMPACT_FRINGE {
            aberration.intensity = energy * IMPACT_FRINGE;
        }
    }
}

/// Richer color at every brightness. Separate shadow, midtone and highlight
/// grades cut hard edges into the smooth light on the dark floor.
fn postfx_preset() -> ColorGrading {
    ColorGrading::with_identical_sections(
        ColorGradingGlobal::default(),
        ColorGradingSection {
            saturation: 1.1,
            ..default()
        },
    )
}

fn setup_postfx(mut commands: Commands, camera: Single<Entity, With<SceneCamera>>) {
    commands
        .entity(*camera)
        .insert((postfx_preset(), lens_preset()));
}

fn clear_postfx(mut commands: Commands, camera: Single<Entity, With<SceneCamera>>) {
    commands
        .entity(*camera)
        .remove::<(Bloom, Vignette, ChromaticAberration)>()
        .insert(ColorGrading::default());
}

fn toggle_postfx(
    keys: Res<ButtonInput<KeyCode>>,
    mut enabled: ResMut<PostFxEnabled>,
    commands: Commands,
    camera: Single<Entity, With<SceneCamera>>,
) {
    if !keys.just_pressed(KeyCode::F2) {
        return;
    }

    enabled.0 = !enabled.0;
    if enabled.0 {
        setup_postfx(commands, camera);
    } else {
        clear_postfx(commands, camera);
    }
}
