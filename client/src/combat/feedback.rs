use std::time::Duration;

use bevy::input::gamepad::{GamepadRumbleIntensity, GamepadRumbleRequest};
use bevy::prelude::*;
use bevy::transform::TransformSystems;

use crate::combat::{Health, HitLanded};
use crate::models::combat::{Stat, Stats};
use crate::models::{Player, SceneCamera, Session};
use crate::player::control::{JumpLaunched, LandingImpact};

pub fn plugin(app: &mut App) {
    app.insert_resource(HitStop::default())
        .insert_resource(ScreenShake::default())
        .add_observer(on_hit_stop)
        .add_observer(on_screen_shake)
        .add_observer(on_rumble)
        .add_observer(on_jump_shake)
        .add_observer(on_jump_rumble)
        .add_observer(on_landing_shake)
        .add_observer(on_landing_rumble)
        .add_systems(Update, (tick_hit_stop, shake_when_hurt))
        .add_systems(
            PostUpdate,
            apply_camera_shake
                .after(bevy_third_person_camera::CameraSyncSet)
                .before(TransformSystems::Propagate),
        );
}

// ── Hit Stop ────────────────────────────────────────────────────────

#[derive(Resource, Default)]
pub struct HitStop {
    pub remaining: f32,
}

impl HitStop {
    pub const MAX_DURATION: f32 = 0.16;
}

fn on_hit_stop(
    on: On<HitLanded>,
    mut hit_stop: ResMut<HitStop>,
    mut time: ResMut<Time<Virtual>>,
    player: Query<&Stats, With<Player>>,
    local_check: Query<(), With<crate::combat::PlayerCombatant>>,
) {
    let event = on.event();

    if local_check.get(event.source).is_err() {
        return;
    }

    let duration = event.feedback.hit_stop_duration;
    if duration <= 0.0 {
        return;
    }

    let attack_speed = player
        .single()
        .map(|s| s.get(&Stat::AttackSpeed))
        .unwrap_or(1.0);
    let base_reduction = ((attack_speed - 1.0) * 0.5).clamp(0.0, 0.8);
    let speed_reduction = if event.feedback.heavy {
        base_reduction * 0.5
    } else {
        base_reduction
    };

    let adjusted = (duration * (1.0 - speed_reduction)).max(0.01);
    hit_stop.remaining = hit_stop.remaining.max(adjusted).min(HitStop::MAX_DURATION);
    time.set_relative_speed(0.05);
}

fn tick_hit_stop(
    real_time: Res<Time<Real>>,
    mut hit_stop: ResMut<HitStop>,
    mut time: ResMut<Time<Virtual>>,
) {
    if hit_stop.remaining <= 0.0 {
        return;
    }

    hit_stop.remaining -= real_time.delta_secs();

    if hit_stop.remaining <= 0.0 {
        hit_stop.remaining = 0.0;
        time.set_relative_speed(1.0);
    }
}

// ── Screen Shake ────────────────────────────────────────────────────

/// Impact energy from 0 to 1. It drives the shake, the lens and the fist light.
#[derive(Resource, Default)]
pub struct ScreenShake {
    pub trauma: f32,
}

impl ScreenShake {
    pub const DECAY: f32 = 2.4;
    pub const MAX_TRANSLATION: f32 = 0.42;
    pub const NOISE_SPEED: f32 = 25.0;

    /// Squared, so heavy blows stand far above light ones.
    pub fn energy(&self) -> f32 {
        self.trauma * self.trauma
    }
}

fn on_screen_shake(
    on: On<HitLanded>,
    mut shake: ResMut<ScreenShake>,
    local_check: Query<(), With<crate::combat::PlayerCombatant>>,
) {
    if local_check.get(on.event().source).is_err() {
        return;
    }
    // The strongest hit wins. Adding them up made every punch into a crowd feel the same.
    shake.trauma = shake.trauma.max(on.feedback.shake_intensity);
}

fn shake_when_hurt(
    player: Query<&Health, (With<Player>, Changed<Health>)>,
    mut previous: Local<f32>,
    mut shake: ResMut<ScreenShake>,
) {
    let Ok(health) = player.single() else { return };
    if health.current < *previous {
        shake.trauma = (shake.trauma + 0.45).min(0.7);
    }
    *previous = health.current;
}

fn apply_camera_shake(
    time: Res<Time>,
    session: Res<Session>,
    mut shake: ResMut<ScreenShake>,
    mut camera: Query<&mut Transform, With<SceneCamera>>,
) {
    shake.trauma = (shake.trauma - ScreenShake::DECAY * time.delta_secs()).max(0.0);

    if !session.screen_shake || shake.trauma <= 0.0 {
        return;
    }

    let Ok(mut transform) = camera.single_mut() else {
        return;
    };

    let shake_amount = shake.energy();
    let t = time.elapsed_secs() * ScreenShake::NOISE_SPEED;

    let x_noise = (t * 1.0).sin() * 0.5 + (t * 2.3).cos() * 0.3 + (t * 4.1).sin() * 0.2;
    let y_noise = (t * 1.7).cos() * 0.5 + (t * 3.1).sin() * 0.3 + (t * 5.3).cos() * 0.2;

    transform.translation.x += x_noise * shake_amount * ScreenShake::MAX_TRANSLATION;
    transform.translation.y += y_noise * shake_amount * ScreenShake::MAX_TRANSLATION;
}

// ── Gamepad Rumble ──────────────────────────────────────────────────

fn on_rumble(
    on: On<HitLanded>,
    time: Res<Time<Real>>,
    mut last_rumble: Local<f32>,
    gamepads: Query<Entity, With<Gamepad>>,
    mut rumble: MessageWriter<GamepadRumbleRequest>,
    local_check: Query<(), With<crate::combat::PlayerCombatant>>,
) {
    if local_check.get(on.event().source).is_err() {
        return;
    }
    // One pulse per swing. Requests add up, so a crowd would max out the motors.
    if *last_rumble == time.elapsed_secs() {
        return;
    }
    *last_rumble = time.elapsed_secs();

    let feedback = &on.event().feedback;

    if feedback.rumble_strong <= 0.0 && feedback.rumble_weak <= 0.0 {
        return;
    }

    for gamepad in gamepads.iter() {
        rumble.write(GamepadRumbleRequest::Add {
            gamepad,
            duration: Duration::from_millis(feedback.rumble_duration as u64),
            intensity: GamepadRumbleIntensity {
                strong_motor: feedback.rumble_strong,
                weak_motor: feedback.rumble_weak,
            },
        });
    }
}

// ── Jump Launch Feedback ────────────────────────────────────────────

fn on_jump_shake(_on: On<JumpLaunched>, mut shake: ResMut<ScreenShake>) {
    let trauma = 0.15;
    shake.trauma = (shake.trauma + trauma).min(0.7);
}

fn on_jump_rumble(
    _on: On<JumpLaunched>,
    gamepads: Query<Entity, With<Gamepad>>,
    mut rumble: MessageWriter<GamepadRumbleRequest>,
) {
    for gamepad in gamepads.iter() {
        rumble.write(GamepadRumbleRequest::Add {
            gamepad,
            duration: Duration::from_millis(80),
            intensity: GamepadRumbleIntensity {
                strong_motor: 0.2,
                weak_motor: 0.1,
            },
        });
    }
}

// ── Landing Impact Feedback ─────────────────────────────────────────

/// Max downward velocity for scaling (roughly a full charge jump's landing speed).
const LANDING_MAX_VELOCITY: f32 = 25.0;

fn on_landing_shake(on: On<LandingImpact>, mut shake: ResMut<ScreenShake>) {
    let event = on.event();
    // Scale: 3 m/s → big shake, 25+ m/s → massive ground-shaking impact
    let t = ((event.velocity_y - 3.0) / (LANDING_MAX_VELOCITY - 3.0)).clamp(0.0, 1.0);
    let trauma = 0.12 + 0.25 * t;
    shake.trauma = (shake.trauma + trauma).min(0.7);
}

fn on_landing_rumble(
    on: On<LandingImpact>,
    gamepads: Query<Entity, With<Gamepad>>,
    mut rumble: MessageWriter<GamepadRumbleRequest>,
) {
    let event = on.event();
    let t = ((event.velocity_y - 3.0) / (LANDING_MAX_VELOCITY - 3.0)).clamp(0.0, 1.0);

    let strong = 0.4 + 0.5 * t;
    let weak = 0.2 + 0.4 * t;
    let duration_ms = 120 + (130.0 * t) as u64;

    for gamepad in gamepads.iter() {
        rumble.write(GamepadRumbleRequest::Add {
            gamepad,
            duration: Duration::from_millis(duration_ms),
            intensity: GamepadRumbleIntensity {
                strong_motor: strong,
                weak_motor: weak,
            },
        });
    }
}
