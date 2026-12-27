use game_core::combat::{self, defaults, effect_types, landing_aoe, Attacker, Strike};
use game_core::fury::{self, Fury};
use glam::{Vec2, Vec3};
use spacetimedb::{ReducerContext, Table};

use crate::schema::*;

#[spacetimedb::reducer]
pub fn attack_hit(ctx: &ReducerContext) {
    resolve_attack(ctx, None);
}

#[spacetimedb::reducer]
pub fn ground_pound_hit(ctx: &ReducerContext, x: f32, y: f32, z: f32) {
    resolve_attack(ctx, Some((Vec3::new(x, y, z), Strike::Slam)));
}

#[spacetimedb::reducer]
pub fn landing_aoe_hit(ctx: &ReducerContext, velocity_y: f32, x: f32, y: f32, z: f32) {
    if velocity_y >= landing_aoe::MIN_VELOCITY {
        resolve_attack(ctx, Some((Vec3::new(x, y, z), Strike::Landing(velocity_y))));
    }
}

fn attack_speed(stacks: i64) -> f32 {
    defaults::ATTACK_SPEED + fury::bonus_percent(stacks) as f32 / 100.0
}

fn resolve_attack(ctx: &ReducerContext, impact: Option<(Vec3, Strike)>) {
    let Some(mut player) = ctx.db.player().identity().find(ctx.sender()) else {
        return;
    };
    let world_id = player.world_id;
    if !player.online
        || player.health <= 0.0
        || ctx.db.world_pause().world_id().find(world_id).is_some()
    {
        return;
    }
    let now = ctx.timestamp.to_micros_since_unix_epoch();
    let fury = read_fury(ctx, &player, now);
    let (origin, strike) = if let Some(impact) = impact {
        impact
    } else {
        if !combat::can_attack(player.last_attack_time, now, attack_speed(fury.stacks)) {
            return;
        }
        player.last_attack_time = now;
        let swing = game_core::weapons::get_attack(player.attack_sequence);
        (
            Vec3::new(player.x, player.y, player.z),
            Strike::Weapon(swing),
        )
    };
    let attacker = Attacker {
        origin,
        forward: Vec2::new(-player.rotation_y.sin(), -player.rotation_y.cos()),
        sequence: player.attack_sequence,
        damage: player.attack_damage,
        knockback: player.knockback_force,
        range: player.attack_range,
        arc: player.attack_arc,
        crit_chance: player.crit_chance,
        crit_multiplier: player.crit_multiplier,
    };
    let targets = ctx.db.enemy().world_id().filter(world_id).map(|e| {
        let pos = Vec3::new(e.x, e.y, e.z);
        let health = e.health;
        (e, pos, health)
    });
    let mut next = fury;
    let hits = attacker.resolve(strike, &mut next, targets);
    if next != fury || !hits.is_empty() {
        save_fury(ctx, &player, next, now);
        player.attack_speed = attack_speed(next.stacks);
    }
    for (mut enemy, hit) in hits {
        let id = enemy.id;
        ctx.db.combat_event().insert(CombatEvent {
            id: 0,
            x: enemy.x,
            y: enemy.y,
            z: enemy.z,
            damage: hit.damage,
            is_crit: hit.is_crit,
            world_id,
            timestamp: now,
        });
        enemy.health -= hit.damage;
        if enemy.health <= 0.0 {
            if ctx.db.enemy().id().delete(id) {
                player.kills = player.kills.saturating_add(1);
            }
            continue;
        }
        // A landed hit interrupts the enemy and restarts its attack cooldown.
        enemy.animation_state = combat::EnemyBehaviorKind::IDLE;
        enemy.state_start_time = now;
        enemy.last_attack_time = now;
        if hit.force.x != 0.0 || hit.force.z != 0.0 {
            let impulse = hit.force * defaults::ENEMY_MASS;
            ctx.db.knockback_impulse().insert(KnockbackImpulse {
                id: 0,
                enemy_id: id,
                world_id,
                impulse_x: impulse.x,
                impulse_y: impulse.y,
                impulse_z: impulse.z,
            });
        }
        ctx.db.enemy().id().update(enemy);
    }
    player.last_update = now;
    ctx.db.player().identity().update(player);
}

fn read_fury(ctx: &spacetimedb::ReducerContext, player: &Player, now: i64) -> Fury {
    ctx.db
        .active_effect()
        .owner()
        .filter(player.identity)
        .find(|e| e.effect_type == effect_types::STACKING_DAMAGE)
        .map(|e| {
            fury::elapse(
                Fury {
                    stacks: e.magnitude as i64,
                    remaining_micros: (e.duration as f64 * 1_000_000.0) as u64,
                },
                now.saturating_sub(e.timestamp).max(0) as u64,
            )
        })
        .unwrap_or_default()
}

fn save_fury(ctx: &spacetimedb::ReducerContext, player: &Player, fury: Fury, now: i64) {
    let existing = ctx
        .db
        .active_effect()
        .owner()
        .filter(player.identity)
        .find(|e| e.effect_type == effect_types::STACKING_DAMAGE);
    if fury.stacks == 0 {
        if let Some(effect) = existing {
            ctx.db.active_effect().delete(effect);
        }
        return;
    }
    let effect = ActiveEffect {
        id: existing.as_ref().map_or(0, |e| e.id),
        owner: player.identity,
        effect_type: effect_types::STACKING_DAMAGE,
        magnitude: fury.stacks as f32,
        duration: fury.remaining_micros as f32 / 1_000_000.0,
        timestamp: now,
    };
    if existing.is_some() {
        ctx.db.active_effect().id().update(effect);
    } else {
        ctx.db.active_effect().insert(effect);
    }
}

pub fn expire_fury(ctx: &spacetimedb::ReducerContext) {
    let now = ctx.timestamp.to_micros_since_unix_epoch();
    for effect in ctx
        .db
        .active_effect()
        .iter()
        .filter(|e| e.effect_type == effect_types::STACKING_DAMAGE)
    {
        let Some(player) = ctx.db.player().identity().find(effect.owner) else {
            continue;
        };
        if read_fury(ctx, &player, now).stacks == 0 {
            ctx.db.active_effect().delete(effect);
            ctx.db.player().identity().update(Player {
                attack_speed: defaults::ATTACK_SPEED,
                ..player
            });
        }
    }
}
