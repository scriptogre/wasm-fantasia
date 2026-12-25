use game_core::combat::{defaults, enemy_defaults, enemy_types, EnemyBehaviorKind};
use spacetimedb::Table;

use crate::schema::*;

/// Spawn ring radii for horde enemies (further than manual spawn).
const SPAWN_RADIUS_MIN: f32 = 30.0;
const SPAWN_RADIUS_MAX: f32 = 50.0;

/// Hard cap on enemy count per world to prevent unbounded accumulation.
const MAX_ENEMIES: usize = 2000;

/// Insert or reset the horde state for a world, activating continuous spawning.
pub fn start_horde(ctx: &spacetimedb::ReducerContext, world_id: u32) {
    let state = HordeState {
        world_id,
        active: true,
        elapsed_secs: 0.0,
        spawn_accumulator: 0.0,
    };
    if ctx.db.horde_state().world_id().find(world_id).is_some() {
        ctx.db.horde_state().world_id().update(state);
    } else {
        ctx.db.horde_state().insert(state);
    }
}

/// Advance the horde spawner for one tick, spawning enemies as needed.
///
/// `enemy_count` is passed in from the caller (game_tick) to avoid a redundant
/// full table scan — game_tick already collects all enemies by world.
pub fn tick_horde(
    ctx: &spacetimedb::ReducerContext,
    world_id: u32,
    dt: f32,
    players: &[Player],
    enemy_count: usize,
) {
    if world_id != 0 {
        // Start the next wave before the last bodies drop, so the fight never stalls.
        if enemy_count <= 2 {
            if let Some(player) = players.first() {
                spawn_wave(ctx, player, enemy_count as u32);
            }
        }
        return;
    }
    let Some(state) = ctx.db.horde_state().world_id().find(world_id) else {
        return;
    };
    if !state.active || players.is_empty() {
        return;
    }

    let elapsed = state.elapsed_secs + dt;

    // Cap enemy count to prevent unbounded accumulation.
    if enemy_count >= MAX_ENEMIES {
        ctx.db.horde_state().world_id().update(HordeState {
            world_id,
            active: true,
            elapsed_secs: elapsed,
            spawn_accumulator: 0.0,
        });
        return;
    }

    let spawn_rate = 1.0 + elapsed * 0.05;
    let mut accumulator = state.spawn_accumulator + spawn_rate * dt;

    let seed = ctx.timestamp.to_micros_since_unix_epoch() as u64;
    let mut spawn_index: u64 = 0;

    while accumulator >= 1.0 {
        accumulator -= 1.0;

        // Pick a random player to spawn near
        let player_hash = seed
            .wrapping_mul(spawn_index.wrapping_add(1))
            .wrapping_mul(2654435761);
        let player = &players[(player_hash as usize) % players.len()];

        // Pick enemy type based on elapsed time
        let type_roll = ((seed ^ 0xCAFEBABE)
            .wrapping_add(spawn_index)
            .wrapping_mul(6364136223846793005)
            >> 16)
            & 0xFFFF;
        let type_pct = type_roll as f32 / 65535.0;

        let enemy_type = if elapsed < 60.0 {
            enemy_types::BASIC
        } else if elapsed < 120.0 {
            if type_pct < 0.70 {
                enemy_types::BASIC
            } else {
                enemy_types::FAST
            }
        } else if elapsed < 180.0 {
            if type_pct < 0.50 {
                enemy_types::BASIC
            } else if type_pct < 0.80 {
                enemy_types::FAST
            } else {
                enemy_types::BRUTE
            }
        } else if type_pct < 0.40 {
            enemy_types::BASIC
        } else if type_pct < 0.75 {
            enemy_types::FAST
        } else {
            enemy_types::BRUTE
        };

        // Random position in ring around the chosen player
        let h = (seed ^ 0xDEADBEEF)
            .wrapping_add(spawn_index)
            .wrapping_mul(6364136223846793005);
        let angle = (h & 0xFFFF) as f32 / 65535.0 * std::f32::consts::TAU;
        let radius = SPAWN_RADIUS_MIN
            + ((h >> 16) & 0xFFFF) as f32 / 65535.0 * (SPAWN_RADIUS_MAX - SPAWN_RADIUS_MIN);

        spawn_enemy(ctx, player, enemy_type, angle, radius);

        spawn_index += 1;
    }

    ctx.db.horde_state().world_id().update(HordeState {
        world_id,
        active: true,
        elapsed_secs: elapsed,
        spawn_accumulator: accumulator,
    });
}

pub fn spawn_enemy(
    ctx: &spacetimedb::ReducerContext,
    player: &Player,
    enemy_type: u8,
    angle: f32,
    radius: f32,
) {
    let mut stats = enemy_defaults(enemy_type);
    if player.world_id != 0 {
        stats.health = match enemy_type {
            enemy_types::FAST => 25.0,
            enemy_types::BRUTE => 125.0,
            _ => 50.0,
        };
    }

    ctx.db.enemy().insert(Enemy {
        id: 0,
        enemy_type,
        world_id: player.world_id,
        x: player.x + angle.cos() * radius,
        y: defaults::ENEMY_SPAWN_Y,
        z: player.z + angle.sin() * radius,
        // Face the player.
        rotation_y: angle.cos().atan2(angle.sin()),
        velocity_x: 0.0,
        velocity_y: 0.0,
        velocity_z: 0.0,
        animation_state: EnemyBehaviorKind::IDLE,
        state_start_time: 0,
        health: stats.health,
        max_health: stats.health,
        attack_damage: stats.damage,
        attack_range: stats.attack_range,
        attack_speed: stats.attack_speed,
        last_attack_time: 0,
    });
}

fn spawn_wave(ctx: &spacetimedb::ReducerContext, player: &Player, alive: u32) {
    let Some((wave, count)) = game_core::combat::next_wave(player.kills + alive) else {
        return;
    };
    let (spread, near) = match wave {
        1 => (1.6, 5.0),
        2 => (4.0, 8.0),
        _ => (std::f32::consts::TAU, 8.0),
    };
    for i in 0..count {
        let kind = match (wave, i % 4) {
            (3, 1) => enemy_types::BRUTE,
            (2 | 3, 0) => enemy_types::FAST,
            _ => enemy_types::BASIC,
        };
        let offset = (i as f32 + 0.5) / count as f32 - 0.5;
        let angle = -std::f32::consts::FRAC_PI_2 - player.rotation_y + offset * spread;
        spawn_enemy(ctx, player, kind, angle, near + (i % 3) as f32 * 1.5);
    }
}
