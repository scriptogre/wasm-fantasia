use super::*;
use crate::player::ControlScheme;
use bevy_tnua::builtins::TnuaBuiltinKnockback;
use bevy_tnua::prelude::{TnuaController, TnuaPipelineSystems, TnuaUserControlsSystems};
use game_client_models::player::RemotePlayer;

/// Scale applied to the knockback vector before passing it to Tnua as a shove.
/// The knockback value from `defaults::KNOCKBACK` is already in m/s (6.0), so
/// the scale only needs to compensate for Tnua's walk basis counteracting the
/// shove. 1.0 = shove velocity equals knockback value directly.
const KNOCKBACK_SHOVE_SCALE: f32 = 1.0;

pub fn plugin(app: &mut App) {
    app.add_observer(on_damage)
        .add_observer(on_death)
        .add_systems(
            FixedUpdate,
            apply_pending_knockback
                .after(TnuaUserControlsSystems)
                .before(TnuaPipelineSystems::Logic)
                .run_if(in_state(Screen::Gameplay)),
        )
        .add_systems(
            Update,
            sync_life_state.run_if(in_state(Screen::Gameplay).or(in_state(Screen::GameOver))),
        );
}

/// Observer: apply damage and knockback when [`DamageDealt`] is triggered.
///
/// Server-owned entities: health is server-authoritative (reconciler syncs it).
/// Knockback is always applied client-side for immediate visual feedback — the
/// server also applies it via KnockbackImpulse, and reconciler corrects drift.
fn on_damage(
    on: On<DamageDealt>,
    mut targets: Query<&mut Health>,
    server_entities: Query<(), With<crate::networking::ServerId>>,
    tnua_entities: Query<(), With<TnuaController<ControlScheme>>>,
    mut commands: Commands,
) {
    let event = on.event();

    let Ok(mut health) = targets.get_mut(event.target) else {
        return;
    };

    let is_server_owned = server_entities.get(event.target).is_ok();

    let died = if is_server_owned {
        // Server handles health — but apply knockback locally for responsive feel
        false
    } else {
        health.take_damage(event.damage)
    };

    // Only apply knockback to entities with a Tnua controller (player)
    if event.force.length_squared() > 0.0001 && tnua_entities.get(event.target).is_ok() {
        commands
            .entity(event.target)
            .insert(PendingKnockback(event.force * KNOCKBACK_SHOVE_SCALE));
    }

    // Trigger hit feedback (VFX, damage numbers, screen shake, etc.) regardless
    commands.trigger(HitLanded {
        source: event.source,
        target: event.target,
        damage: event.damage,
        is_crit: event.is_crit,
        feedback: event.feedback.clone(),
    });

    if died {
        commands.trigger(Died {
            killer: event.source,
            entity: event.target,
        });
    }
}

/// Feed the pending knockback shove into Tnua's action pipeline.
/// Runs after `TnuaUserControlsSystems` so that `initiate_action_feeding()`
/// in the movement system has already been called this frame.
fn apply_pending_knockback(
    mut query: Query<(
        Entity,
        &PendingKnockback,
        &mut TnuaController<ControlScheme>,
    )>,
    mut commands: Commands,
) {
    for (entity, knockback, mut controller) in &mut query {
        controller.action_interrupt(ControlScheme::Knockback(TnuaBuiltinKnockback {
            shove: knockback.0,
            force_forward: None,
        }));
        commands.entity(entity).remove::<PendingKnockback>();
    }
}

fn sync_life_state(
    screen: Res<State<Screen>>,
    mode: Res<GameMode>,
    entities: Res<crate::networking::ServerEntityMap>,
    player: Single<&Health, (With<PlayerCombatant>, Without<RemotePlayer>)>,
    mut commands: Commands,
) {
    let won =
        *mode == GameMode::Singleplayer && entities.local_kills >= game_core::combat::KILL_GOAL;
    if *screen.get() == Screen::Gameplay && (player.is_dead() || won) {
        commands.trigger(GoTo(Screen::GameOver));
    } else if *screen.get() == Screen::GameOver && !player.is_dead() && entities.local_kills == 0 {
        commands.trigger(GoTo(Screen::Connecting));
    }
}

/// Observer: handle entity death.
/// Server-owned entities are handled by the reconciler, not despawned locally.
/// If the dead entity is the local player, transition to the GameOver screen.
fn on_death(
    on: On<Died>,
    server_entities: Query<(), With<crate::networking::ServerId>>,
    player_query: Query<(), With<PlayerCombatant>>,
    mut commands: Commands,
) {
    let event = on.event();

    if server_entities.get(event.entity).is_ok() {
        return;
    }

    if player_query.get(event.entity).is_ok() {
        commands.trigger(GoTo(Screen::GameOver));
        return;
    }

    commands.entity(event.entity).despawn();
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::networking::ServerEntityMap;
    use game_core::combat::KILL_GOAL;

    #[test]
    fn wait_for_server_reset_after_victory() {
        let mut app = App::new();
        app.insert_resource(GameMode::Singleplayer)
            .init_resource::<ServerEntityMap>()
            .insert_resource(State::new(Screen::Gameplay))
            .insert_resource(NextState::<Screen>::Unchanged)
            .add_observer(crate::screens::on_go_to)
            .add_systems(Update, sync_life_state);
        app.world_mut().spawn((PlayerCombatant, Health::new(100.0)));
        app.world_mut()
            .resource_mut::<ServerEntityMap>()
            .local_kills = KILL_GOAL;
        app.update();
        assert!(matches!(
            app.world().resource::<NextState<Screen>>(),
            NextState::Pending(Screen::GameOver)
        ));

        app.insert_resource(State::new(Screen::GameOver))
            .insert_resource(NextState::<Screen>::Unchanged);
        app.update();
        assert!(matches!(
            app.world().resource::<NextState<Screen>>(),
            NextState::Unchanged
        ));

        app.world_mut()
            .resource_mut::<ServerEntityMap>()
            .local_kills = 0;
        app.update();
        assert!(matches!(
            app.world().resource::<NextState<Screen>>(),
            NextState::Pending(Screen::Connecting)
        ));
    }
}
