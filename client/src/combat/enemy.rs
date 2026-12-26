use super::*;
use crate::models::{ClearEnemies, SpawnEnemy};
use crate::rendering::{
    VatEnemyState, animate_enemies, attach_enemy_meshes, initialize_vat_enemy_resources,
};
use bevy_enhanced_input::prelude::Start;
/// Squared XZ distance beyond which enemies are culled (fog_end + 5)².
/// Enemies past the fog end are fully obscured, so hiding them is free.
#[cfg(target_arch = "wasm32")]
const CULL_DISTANCE_SQ: f32 = 3600.0; // (55 + 5)²
#[cfg(not(target_arch = "wasm32"))]
const CULL_DISTANCE_SQ: f32 = 24025.0; // (150 + 5)²

pub fn plugin(app: &mut App) {
    app.add_observer(spawn_enemy_in_front)
        .add_observer(clear_all_enemies)
        .add_systems(
            Update,
            (
                initialize_vat_enemy_resources.run_if(
                    not(resource_exists::<VatEnemyState>).and_then(in_state(Screen::Gameplay)),
                ),
                attach_enemy_meshes
                    .run_if(resource_exists::<VatEnemyState>.and_then(in_state(Screen::Gameplay))),
                animate_enemies
                    .in_set(PostPhysicsAppSystems::PlayAnimations)
                    .run_if(resource_exists::<VatEnemyState>)
                    .run_if(in_state(Screen::Gameplay)),
            ),
        )
        .add_systems(
            PostUpdate,
            cull_enemies_beyond_fog.run_if(in_state(Screen::Gameplay)),
        );
}

/// Spawn a pack of enemies via server reducer.
/// All game modes go through SpacetimeDB when connected.
fn spawn_enemy_in_front(
    _on: On<Start<SpawnEnemy>>,
    player: Query<&Transform, With<Player>>,
    conn: Option<Res<crate::networking::SpacetimeDbConnection>>,
) {
    let Ok(player_transform) = player.single() else {
        return;
    };

    let forward = player_transform.forward();
    let pos = player_transform.translation;

    if let Some(conn) = conn {
        use spacetimedb_sdk::DbContext;
        if conn.conn.is_active() {
            crate::networking::combat::server_spawn_enemies(&conn, pos, forward.as_vec3());
            debug!("Requested enemies from server");
            return;
        }
    }

    warn!("No server connection — cannot spawn enemies");
}

/// Delete all enemies in the current world via server reducer.
fn clear_all_enemies(
    _on: On<Start<ClearEnemies>>,
    conn: Option<Res<crate::networking::SpacetimeDbConnection>>,
) {
    if let Some(conn) = conn {
        use spacetimedb_sdk::DbContext;
        if conn.conn.is_active() {
            crate::networking::combat::server_clear_enemies(&conn);
            info!("Requested enemy clear from server");
            return;
        }
    }

    warn!("No server connection — cannot clear enemies");
}

// =============================================================================
// Distance culling — hide enemies fully obscured by fog
// =============================================================================

fn cull_enemies_beyond_fog(
    camera: Query<&Transform, With<SceneCamera>>,
    mut enemies: Query<(&Transform, &mut Visibility), With<Enemy>>,
) {
    let Ok(cam) = camera.single() else {
        return;
    };
    let cam_xz = Vec2::new(cam.translation.x, cam.translation.z);

    for (transform, mut visibility) in &mut enemies {
        let enemy_xz = Vec2::new(transform.translation.x, transform.translation.z);
        let dist_sq = cam_xz.distance_squared(enemy_xz);

        let desired = if dist_sq > CULL_DISTANCE_SQ {
            Visibility::Hidden
        } else {
            Visibility::Inherited
        };

        if *visibility != desired {
            *visibility = desired;
        }
    }
}
