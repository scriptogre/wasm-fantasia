use game_core::combat::defaults;
use spacetimedb::Table;

use crate::schema::*;

#[spacetimedb::reducer]
pub fn join_game(ctx: &spacetimedb::ReducerContext, name: Option<String>, world_id: u32) {
    let now = ctx.timestamp.to_micros_since_unix_epoch();
    reset_world(ctx, world_id);
    clear_effects(ctx);
    if let Some(existing) = ctx.db.player().identity().find(ctx.sender()) {
        let switched_worlds = existing.online && existing.world_id != world_id;
        let previous_world = existing.world_id;
        ctx.db.player().identity().update(Player {
            online: true,
            world_id,
            ..reset_player(existing, now)
        });
        if switched_worlds {
            reset_world(ctx, previous_world);
        }
    } else {
        ctx.db.player().insert(Player {
            identity: ctx.sender(),
            name,
            online: true,
            world_id,
            x: 0.0,
            y: 1.0,
            z: 0.0,
            rotation_y: 0.0,
            animation_state: 0,
            attack_sequence: 0,
            attack_animation: 0,
            last_update: now,
            health: defaults::HEALTH,
            max_health: defaults::HEALTH,
            attack_damage: defaults::ATTACK_DAMAGE,
            crit_chance: defaults::CRIT_CHANCE,
            crit_multiplier: defaults::CRIT_MULTIPLIER,
            attack_range: defaults::ATTACK_RANGE,
            attack_arc: defaults::ATTACK_ARC,
            knockback_force: defaults::KNOCKBACK,
            attack_speed: defaults::ATTACK_SPEED,
            last_attack_time: 0,
            kills: 0,
        });
    }

    if world_id == 0 && ctx.db.horde_state().world_id().find(world_id).is_none() {
        crate::horde::start_horde(ctx, world_id);
    }
}

/// Return a player reset to full health at the spawn point.
fn reset_player(player: Player, now: i64) -> Player {
    Player {
        health: player.max_health,
        x: 0.0,
        y: 1.0,
        z: 0.0,
        rotation_y: 0.0,
        attack_damage: defaults::ATTACK_DAMAGE,
        attack_range: defaults::ATTACK_RANGE,
        attack_arc: defaults::ATTACK_ARC,
        knockback_force: defaults::KNOCKBACK,
        attack_speed: defaults::ATTACK_SPEED,
        last_attack_time: 0,
        kills: 0,
        last_update: now,
        ..player
    }
}

/// Clear all active effects owned by the given identity.
fn clear_effects(ctx: &spacetimedb::ReducerContext) {
    ctx.db.active_effect().owner().delete(ctx.sender());
}

/// Reset health to max and reposition player at spawn point.
#[spacetimedb::reducer]
pub fn respawn(ctx: &spacetimedb::ReducerContext) {
    let Some(player) = ctx.db.player().identity().find(ctx.sender()) else {
        return;
    };

    if player.health > 0.0 {
        return;
    }

    restart_run(ctx);
}

/// Respawn the player and reset solo runs.
#[spacetimedb::reducer]
pub fn restart_run(ctx: &spacetimedb::ReducerContext) {
    let Some(player) = ctx.db.player().identity().find(ctx.sender()) else {
        return;
    };

    clear_effects(ctx);
    reset_world(ctx, player.world_id);
    let now = ctx.timestamp.to_micros_since_unix_epoch();
    ctx.db.player().identity().update(reset_player(player, now));
}

fn reset_world(ctx: &spacetimedb::ReducerContext, world_id: u32) {
    let players = ctx.db.player();
    if world_id == 0 && players.iter().any(|p| p.online && p.world_id == world_id) {
        return;
    }
    ctx.db.enemy().world_id().delete(world_id);
    ctx.db.world_pause().world_id().delete(world_id);
    ctx.db.horde_state().world_id().delete(world_id);
}

#[spacetimedb::reducer]
pub fn leave_game(ctx: &spacetimedb::ReducerContext) {
    set_player_offline(ctx);
}

/// Server-authoritative disconnect handler. Fires when the WebSocket drops,
/// regardless of whether the client managed to call leave_game().
#[spacetimedb::reducer(client_disconnected)]
pub fn on_disconnect(ctx: &spacetimedb::ReducerContext) {
    set_player_offline(ctx);
}

fn set_player_offline(ctx: &spacetimedb::ReducerContext) {
    if let Some(player) = ctx.db.player().identity().find(ctx.sender()) {
        clear_effects(ctx);

        ctx.db.player().identity().update(Player {
            online: false,
            last_update: ctx.timestamp.to_micros_since_unix_epoch(),
            ..player
        });

        reset_world(ctx, player.world_id);
    }
}
