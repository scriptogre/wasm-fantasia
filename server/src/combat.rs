use game_core::combat::{self, Direction, Targets, defaults, effect_types, ground_pound, landing_aoe};
use game_core::fury::{self, Fury};
use game_core::runtime::Combatant;
use game_core::weapons::Weapon;
use glam::{Vec2, Vec3};
use spacetimedb::{ReducerContext, Table};

use crate::schema::*;
use crate::scripting;

#[spacetimedb::reducer]
pub fn attack_hit(ctx: &ReducerContext, weapon: u8) {
    if let Some(weapon) = Weapon::from_id(weapon) {
        resolve_attack(ctx, Strike::Weapon(weapon));
    }
}

#[spacetimedb::reducer]
pub fn ground_pound_hit(ctx: &ReducerContext, x: f32, y: f32, z: f32) {
    resolve_attack(
        ctx,
        Strike::Landing {
            center: Vec3::new(x, y, z),
            radius: ground_pound::RADIUS,
            launch: ground_pound::LAUNCH,
            damage_scale: 1.0,
        },
    );
}

#[spacetimedb::reducer]
pub fn landing_aoe_hit(ctx: &ReducerContext, velocity_y: f32, x: f32, y: f32, z: f32) {
    if velocity_y >= landing_aoe::MIN_VELOCITY {
        let (radius, _, launch) = landing_aoe::scaled_params(velocity_y);
        resolve_attack(
            ctx,
            Strike::Landing {
                center: Vec3::new(x, y, z),
                radius,
                launch,
                damage_scale: landing_aoe::DAMAGE_MULTIPLIER / 4.0,
            },
        );
    }
}

enum Strike {
    Weapon(Weapon),
    Landing { center: Vec3, radius: f32, launch: f32, damage_scale: f32 },
}

fn attack_speed(stacks: i64) -> f32 {
    defaults::ATTACK_SPEED + fury::bonus_percent(stacks) as f32 / 100.0
}

fn resolve_attack(ctx: &ReducerContext, strike: Strike) {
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
    let speed = attack_speed(fury.stacks);
    let forward = Vec2::new(-player.rotation_y.sin(), -player.rotation_y.cos());
    let mut source = Combatant {
        pos_x: player.x,
        pos_y: player.y,
        pos_z: player.z,
        dir_x: forward.x,
        dir_z: forward.y,
        health: player.health,
        max_health: player.max_health,
        attack_damage: player.attack_damage,
        crit_chance: player.crit_chance,
        crit_multiplier: player.crit_multiplier,
        knockback_force: player.knockback_force,
        attack_range: player.attack_range,
        attack_arc: player.attack_arc,
        attack_speed: speed,
        fury_stacks: fury.stacks,
        cooldown_ready: true,
        ..Default::default()
    };
    let (ability, launch, group, direction) = match strike {
        Strike::Landing { center, radius, launch, damage_scale } => {
            source.pos_x = center.x;
            source.pos_y = center.y;
            source.pos_z = center.z;
            source.attack_range = radius;
            source.attack_damage *= damage_scale;
            ("ground_pound", launch, Targets::Nearby, Direction::Outward)
        }
        Strike::Weapon(weapon) => {
            if !combat::can_attack(player.last_attack_time, now, speed) {
                return;
            }
            player.last_attack_time = now;
            let swing = weapon.get_attack(player.attack_sequence);
            source.attack_range *= swing.reach;
            (swing.ability, swing.launch, swing.targets, swing.direction)
        }
    };

    let origin = Vec2::new(source.pos_x, source.pos_z);
    let mut targets = ctx
        .db
        .enemy()
        .world_id()
        .filter(world_id)
        .filter(|e| e.health > 0.0 && source.can_reach(e.x, e.y, e.z))
        .map(|e| Combatant {
            id: e.id,
            pos_x: e.x,
            pos_y: e.y,
            pos_z: e.z,
            dir_z: 1.0,
            health: e.health,
            max_health: e.max_health,
            attack_damage: e.attack_damage,
            crit_multiplier: 1.0,
            attack_range: e.attack_range,
            attack_arc: 360.0,
            attack_speed: e.attack_speed,
            ..Default::default()
        })
        .collect();

    group.select(&mut source, &mut targets);
    let roll = game_core::rng::roll_attack(player.attack_sequence);
    let result = scripting::run_ability(ability, source, targets, roll);
    if let Some(next) = result.fury {
        save_fury(ctx, &player, next, now);
        player.attack_speed = attack_speed(next.stacks);
    }

    for (id, hit) in result.hits {
        let Some(mut enemy) = ctx.db.enemy().id().find(id) else {
            continue;
        };
        if enemy.world_id != world_id || enemy.health <= 0.0 {
            continue;
        }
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
        if hit.knockback > 0.0 {
            let offset = Vec2::new(enemy.x, enemy.z) - origin;
            let impulse = direction.knockback(offset, forward, hit.knockback, launch)
                * defaults::ENEMY_MASS;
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
