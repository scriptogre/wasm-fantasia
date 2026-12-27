//! Picks a glow for every combat moment. `rendering::glow` draws and ages them.

use bevy::prelude::*;
use game_core::combat::{Targets, defaults, ground_pound};
use game_core::weapons::Trail;
use rand::Rng;

use crate::combat::{AttackIntent, AttackState, HitLanded, Shattered, SwingStarted};
use crate::models::combat::{Stat, Stats};
use crate::models::{SceneCamera, Session};
use crate::player::control::{Footstep, GroundPoundImpact, JumpLaunched, LandingImpact};
use crate::rendering::glow::Looks;
use crate::scene::floor::Ripple;

/// From a body's origin down to its feet.
const FEET: Vec3 = Vec3::new(0.0, -0.95, 0.0);

pub fn plugin(app: &mut App) {
    app.add_observer(gather_force)
        .add_observer(draw_strike)
        .add_observer(draw_impact)
        .add_observer(shatter_body)
        .add_observer(draw_jump)
        .add_observer(draw_landing)
        .add_observer(draw_slam)
        .add_observer(kick_up_dust)
        .add_systems(Update, draw_debug_hitbox);
}

// ── Strikes ─────────────────────────────────────────────────────────

/// A ring closes in while the finisher coils. It lands on the fighter with the hit.
fn gather_force(
    on: On<SwingStarted>,
    fighters: Query<(&Transform, &AttackState, &Stats)>,
    looks: Res<Looks>,
    mut commands: Commands,
) {
    let Ok((body, state, stats)) = fighters.get(on.attacker) else {
        return;
    };
    let attack = state.get_attack();
    if attack.trail != Trail::Ring {
        return;
    }
    let windup = state.time_to_hit() / stats.get(&Stat::AttackSpeed).max(0.1);
    commands.spawn(looks.ring.grow(
        windup,
        Vec3::splat(defaults::ATTACK_RANGE * attack.reach),
        Vec3::splat(0.4),
        Transform::from_translation(body.translation + FEET),
    ));
}

fn draw_strike(
    on: On<AttackIntent>,
    fighters: Query<(&Transform, &AttackState)>,
    looks: Res<Looks>,
    mut commands: Commands,
) {
    let Ok((body, state)) = fighters.get(on.attacker) else {
        return;
    };
    let attack = state.get_attack();
    let range = defaults::ATTACK_RANGE * attack.reach;
    let duration = attack.trail_duration;
    let ground = body.translation + FEET;
    match attack.trail {
        Trail::Arc { tilt, side } => {
            // Mirror the crescent, so each fist sweeps from its own side.
            let size = Vec3::new(-side, 1.0, 1.0) * range;
            let place = Transform::from_translation(body.translation + Vec3::Y * 0.2)
                .with_rotation(body.rotation * Quat::from_rotation_z(tilt));
            commands.spawn(looks.slash.grow(duration, size * 0.7, size, place));

            let shoulder = body.right() * side * 0.3 + Vec3::Y * 0.35;
            let place = Transform::from_translation(body.translation + shoulder)
                .with_rotation(body.rotation);
            commands.spawn(looks.lance.grow(
                duration * 0.8,
                Vec3::new(0.6, 1.0, 1.5),
                Vec3::new(1.5, 1.0, range + 0.8),
                place,
            ));
        }
        Trail::Ring => {
            blast_ground(&looks, &mut commands, ground, range, duration);
        }
    }
    commands.trigger(Ripple {
        center: ground,
        strength: attack.feedback.shake_intensity,
    });
}

/// A wall of force leaves a ring and a spray of sparks behind it.
fn blast_ground(looks: &Looks, commands: &mut Commands, ground: Vec3, range: f32, duration: f32) {
    let place = Transform::from_translation(ground);
    commands.spawn(looks.wall.grow(
        duration * 0.8,
        Vec3::new(0.5, 2.6, 0.5),
        Vec3::new(range, 0.5, range),
        place,
    ));
    commands.spawn(
        looks
            .ring
            .grow(duration, Vec3::splat(0.6), Vec3::splat(range * 1.25), place),
    );
    commands.spawn(looks.sparks.burst(duration * 1.6, 1.0, place));
}

// ── Impacts ─────────────────────────────────────────────────────────

/// A flash on the struck side, and splinters that fly where the blow went.
fn draw_impact(
    on: On<HitLanded>,
    targets: Query<&Transform>,
    camera: Query<&Transform, With<SceneCamera>>,
    looks: Res<Looks>,
    mut commands: Commands,
) {
    let (Ok(target), Ok(camera)) = (targets.get(on.target), camera.single()) else {
        return;
    };
    let heading = on.force.with_y(0.0).normalize_or(Vec3::NEG_Z);
    let chest = target.translation + Vec3::Y * 0.35;
    let roll = rand::rng().random_range(0.0..std::f32::consts::TAU);
    let size = if on.feedback.heavy || on.is_crit {
        1.7
    } else {
        1.0
    };
    // Toward the camera, so the target never hides its own flash.
    let toward_camera = (camera.translation - chest).normalize_or(Vec3::Y);
    commands.spawn(
        looks.star.grow(
            0.16,
            Vec3::splat(size * 0.5),
            Vec3::splat(size),
            Transform::from_translation(chest - heading * 0.35 + toward_camera * 0.6)
                .with_rotation(camera.rotation * Quat::from_rotation_z(roll)),
        ),
    );
    commands.spawn(looks.chips.burst(
        0.45,
        size,
        Transform::from_translation(chest).looking_to(heading, Vec3::Y),
    ));
}

/// A thrown body breaks into splinters that keep some of its flight.
fn shatter_body(on: On<Shattered>, looks: Res<Looks>, mut commands: Commands) {
    let drift = on.velocity.with_y(0.0) * 0.05;
    let place = Transform::from_translation(on.position + drift);
    commands.spawn(looks.shatter.burst(0.75, 1.0, place));
    commands.spawn(looks.ring.grow(
        0.3,
        Vec3::splat(0.4),
        Vec3::splat(1.7),
        Transform::from_translation(on.position.with_y(0.05)),
    ));
    commands.trigger(Ripple {
        center: on.position,
        strength: 0.12,
    });
}

// ── Movement ────────────────────────────────────────────────────────

fn draw_jump(on: On<JumpLaunched>, looks: Res<Looks>, mut commands: Commands) {
    kick_up_ring(&looks, &mut commands, on.position + FEET, 2.4);
}

fn draw_landing(on: On<LandingImpact>, looks: Res<Looks>, mut commands: Commands) {
    let fall = (on.velocity_y / 25.0).clamp(0.2, 1.0);
    kick_up_ring(&looks, &mut commands, on.position + FEET, 1.5 + 2.5 * fall);
}

fn kick_up_ring(looks: &Looks, commands: &mut Commands, ground: Vec3, radius: f32) {
    commands.spawn(looks.dust_ring.grow(
        0.35,
        Vec3::splat(0.4),
        Vec3::splat(radius),
        Transform::from_translation(ground),
    ));
}

fn draw_slam(on: On<GroundPoundImpact>, looks: Res<Looks>, mut commands: Commands) {
    let ground = on.position + FEET;
    blast_ground(&looks, &mut commands, ground, ground_pound::RADIUS, 0.55);
    commands.trigger(Ripple {
        center: ground,
        strength: 1.0,
    });
}

fn kick_up_dust(on: On<Footstep>, looks: Res<Looks>, mut commands: Commands) {
    let size = if on.is_sprinting { 0.4 } else { 0.25 };
    commands.spawn(
        looks
            .dust
            .burst(0.3, size, Transform::from_translation(on.position + FEET)),
    );
}

// ── Debug Hitbox ────────────────────────────────────────────────────

/// Outline the exact area of the strike in the debug view.
fn draw_debug_hitbox(
    session: Res<Session>,
    fighters: Query<(&Transform, &AttackState)>,
    mut gizmos: Gizmos,
) {
    if !session.debug_ui {
        return;
    }
    for (body, state) in &fighters {
        if !state.is_attacking() || state.in_windup() {
            continue;
        }
        let attack = state.get_attack();
        let radius = defaults::ATTACK_RANGE * attack.reach;
        let degrees: f32 = match attack.targets {
            Targets::Arc => defaults::ATTACK_ARC,
            Targets::Nearby => 360.0,
        };
        let outline = (0..=48).map(|step| {
            let angle = degrees.to_radians() * (step as f32 / 48.0 - 0.5);
            body.transform_point(Vec3::new(angle.sin(), 0.0, -angle.cos()) * radius)
        });
        gizmos.linestrip(outline, crate::ui::colors::HEALTH_RED);
    }
}
