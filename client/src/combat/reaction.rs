//! What a blow does to the enemy that takes it: flash, recoil and shadow.

use bevy::prelude::*;
use bevy::transform::TransformSystems;
use bevy_open_vat::material::VatStandardMaterial as VatMaterial;
use game_core::combat::defaults;

use crate::combat::{Dying, Enemy, HitLanded};
use crate::rendering::{ContactShadow, EnemyMesh, VatEnemyState};

pub fn plugin(app: &mut App) {
    app.add_observer(flash_struck_enemy)
        .add_observer(start_recoil)
        .add_systems(Update, (tick_hit_flash, tick_recoil))
        .add_systems(
            PostUpdate,
            place_contact_shadows.before(TransformSystems::Propagate),
        );
}

// ── Hit Flash ───────────────────────────────────────────────────────

/// Thrown bodies burn until they shatter.
const BODY_FLASH: f32 = 1.0;

/// Temporarily swaps an enemy's shared VAT material for a pre-allocated flash
/// copy with white base_color + emissive glow. Stores the shared handle for restoration.
#[derive(Component)]
#[component(storage = "SparseSet")]
struct HitFlash {
    timer: Timer,
    shared_material: Handle<VatMaterial>,
}

fn flash_struck_enemy(
    on: On<HitLanded>,
    children: Query<&Children>,
    bodies: Query<(), With<Dying>>,
    mut meshes: Query<(&MeshMaterial3d<VatMaterial>, Option<&mut HitFlash>)>,
    vat_state: Option<Res<VatEnemyState>>,
    mut commands: Commands,
) {
    let (Some(vat_state), Ok(children)) = (vat_state, children.get(on.target)) else {
        return;
    };
    let duration = if bodies.contains(on.target) {
        BODY_FLASH
    } else {
        on.feedback.flash_duration
    };
    for child in children.iter() {
        let Ok((material, flash)) = meshes.get_mut(child) else {
            continue;
        };
        let timer = Timer::from_seconds(duration, TimerMode::Once);
        if let Some(mut flash) = flash {
            flash.timer = timer;
            continue;
        }
        // Use pre-allocated flash material — no per-hit material clone.
        commands.entity(child).try_insert((
            MeshMaterial3d(vat_state.flash_material.clone()),
            HitFlash {
                timer,
                shared_material: material.0.clone(),
            },
        ));
    }
}

fn tick_hit_flash(
    time: Res<Time>,
    mut flashing: Query<(Entity, &mut HitFlash)>,
    mut commands: Commands,
) {
    for (entity, mut flash) in flashing.iter_mut() {
        if flash.timer.tick(time.delta()).just_finished() {
            // Restore original material — don't remove the flash material asset,
            // it's shared across all enemies (pre-allocated in VatEnemyState).
            commands
                .entity(entity)
                .try_insert(MeshMaterial3d(flash.shared_material.clone()))
                .try_remove::<HitFlash>();
        }
    }
}

// ── Recoil ──────────────────────────────────────────────────────────

const RECOIL_DURATION: f32 = 0.7;

/// Bends the meshes only. The server owns the enemy's own transform.
#[derive(Component)]
#[component(storage = "SparseSet")]
struct Recoil {
    force: Vec3,
    age: f32,
}

fn start_recoil(on: On<HitLanded>, enemies: Query<(), With<Enemy>>, mut commands: Commands) {
    if enemies.contains(on.target) {
        commands.entity(on.target).try_insert(Recoil {
            force: on.force,
            age: 0.0,
        });
    }
}

fn tick_recoil(
    time: Res<Time>,
    real_time: Res<Time<Real>>,
    mut struck: Query<(Entity, &Transform, &Children, &mut Recoil)>,
    mut meshes: Query<(&EnemyMesh, &mut Transform), Without<Recoil>>,
    mut commands: Commands,
) {
    for (entity, body, children, mut recoil) in &mut struck {
        recoil.age += time.delta_secs();
        let finished = recoil.age >= RECOIL_DURATION;
        let push = body.rotation.inverse() * recoil.force.with_y(0.0).normalize_or(Vec3::Z);
        let pose = if finished {
            Transform::IDENTITY
        } else {
            bend_from_blow(
                push,
                recoil.force.length(),
                recoil.age,
                real_time.elapsed_secs(),
            )
        };
        for child in children.iter() {
            if let Ok((rest, mut transform)) = meshes.get_mut(child) {
                transform.translation = rest.0.translation + pose.translation;
                transform.rotation = pose.rotation * rest.0.rotation;
                transform.scale = rest.0.scale * pose.scale;
            }
        }
        if finished {
            commands.entity(entity).try_remove::<Recoil>();
        }
    }
}

/// Snap away from the blow, squash, then spring back upright.
fn bend_from_blow(push: Vec3, force: f32, age: f32, real_secs: f32) -> Transform {
    let axis = Vec3::Y.cross(push).normalize_or(Vec3::X);
    let lean = (force * 0.09).clamp(0.3, 1.2) * (-5.0 * age).exp() * (15.0 * age).cos();
    let squash = 0.28 * (-18.0 * age).exp();
    // Age crawls during hit stop, so the tremor has to run on real time.
    let tremor = 0.08 * (-22.0 * age).exp() * (real_secs * 95.0).sin();
    Transform {
        translation: push * tremor,
        rotation: Quat::from_axis_angle(axis, lean),
        scale: Vec3::new(1.0 + squash, 1.0 - squash, 1.0 + squash),
    }
}

// ── Contact Shadow ──────────────────────────────────────────────────

const SHADOW_RADIUS: f32 = 0.75;

/// Keep the shadow on the floor while its enemy flies and tumbles.
fn place_contact_shadows(
    enemies: Query<&Transform, (With<Enemy>, Without<ContactShadow>)>,
    mut shadows: Query<(&ChildOf, &mut Transform), With<ContactShadow>>,
) {
    for (parent, mut shadow) in &mut shadows {
        let Ok(body) = enemies.get(parent.parent()) else {
            continue;
        };
        let height = body.translation.y - defaults::ENEMY_SPAWN_Y;
        let standing = height.abs() < 0.05;
        let radius = if standing {
            SHADOW_RADIUS
        } else {
            SHADOW_RADIUS / (1.0 + 0.5 * height.max(0.0))
        };
        // Most of a crowd stands still in its own frame.
        if standing && shadow.scale.x == radius {
            continue;
        }
        let upright = body.rotation.inverse();
        *shadow = Transform {
            translation: upright * Vec3::Y * (0.02 - body.translation.y),
            rotation: upright,
            scale: Vec3::splat(radius),
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lean_away_from_the_blow_and_recover() {
        let struck = bend_from_blow(Vec3::X, 16.0, 0.0, 0.0);
        assert!((struck.rotation * Vec3::Y).x > 0.5);
        assert!(struck.scale.y < 1.0);
        let settled = bend_from_blow(Vec3::X, 16.0, RECOIL_DURATION, 0.0);
        assert!(settled.rotation.angle_between(Quat::IDENTITY) < 0.05);
    }
}
