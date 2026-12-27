//! Outbound combat networking: attack relay, enemy spawn requests.

use super::SpacetimeDbConnection;
use super::generated::attack_hit_reducer::attack_hit;
use super::generated::clear_enemies_reducer::clear_enemies;
use super::generated::restart_run_reducer::restart_run;
use super::generated::ground_pound_hit_reducer::ground_pound_hit;
use super::generated::landing_aoe_hit_reducer::landing_aoe_hit;
use super::generated::spawn_enemies_reducer::spawn_enemies;
use bevy::prelude::*;
use game_client_models::Player;
use game_client_models::combat::{
    AttackIntent, AttackState, GroundPoundImpact, LandingImpact, PlayerCombatant,
};

/// Observer: when local player's attack connects, notify the server.
pub fn send_attack_to_server(
    on: On<AttackIntent>,
    players: Query<(&Transform, &Player, &AttackState), With<PlayerCombatant>>,
    conn: Option<Res<SpacetimeDbConnection>>,
) {
    let Some(conn) = conn else { return };
    if let Ok((transform, player, attack)) = players.get(on.event().attacker) {
        // The dash outruns the 20 Hz relay. The server must judge the hit from here.
        super::sync::send_position(&conn, transform, player, Some(attack));
        if let Err(e) = conn.conn.reducers.attack_hit(attack.attacking_with as u8) {
            warn!("Failed to send attack_hit: {:?}", e);
        }
    }
}

/// Send clear_enemies request to server.
pub fn server_clear_enemies(conn: &SpacetimeDbConnection) {
    if let Err(e) = conn.conn.reducers.clear_enemies() {
        warn!("Failed to send clear_enemies: {:?}", e);
    }
}

/// Observer: when ground pound lands, notify the server.
pub fn send_ground_pound_to_server(
    on: On<GroundPoundImpact>,
    conn: Option<Res<SpacetimeDbConnection>>,
) {
    let Some(conn) = conn else { return };
    let event = on.event();
    if let Err(e) =
        conn.conn
            .reducers
            .ground_pound_hit(event.position.x, event.position.y, event.position.z)
    {
        warn!("Failed to send ground_pound_hit: {:?}", e);
    }
}

/// Observer: when a high-velocity landing occurs, notify the server.
pub fn send_landing_aoe_to_server(on: On<LandingImpact>, conn: Option<Res<SpacetimeDbConnection>>) {
    let Some(conn) = conn else { return };
    let event = on.event();
    if event.velocity_y < game_core::combat::landing_aoe::MIN_VELOCITY {
        return;
    }
    if let Err(e) = conn.conn.reducers.landing_aoe_hit(
        event.velocity_y,
        event.position.x,
        event.position.y,
        event.position.z,
    ) {
        warn!("Failed to send landing_aoe_hit: {:?}", e);
    }
}

/// Send restart_run request to server.
pub fn send_restart_run(conn: &SpacetimeDbConnection) {
    if let Err(e) = conn.conn.reducers.restart_run() {
        warn!("Failed to send restart_run: {:?}", e);
    }
}

/// Send spawn_enemies request to server.
pub fn server_spawn_enemies(conn: &SpacetimeDbConnection, pos: Vec3, forward: Vec3) {
    if let Err(e) = conn
        .conn
        .reducers
        .spawn_enemies(pos.x, pos.y, pos.z, forward.x, forward.z)
    {
        warn!("Failed to send spawn_enemies: {:?}", e);
    }
}
