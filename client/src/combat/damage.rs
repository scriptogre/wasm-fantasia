use super::*;
use crate::player::ControlScheme;
use bevy::transform::TransformSystems;
use bevy_tnua::builtins::TnuaBuiltinKnockback;
use bevy_tnua::prelude::{TnuaController, TnuaPipelineSystems, TnuaUserControlsSystems};
use game_client_models::player::RemotePlayer;

/// Seconds of knockback shown at once, before the server moves the enemy.
const FLINCH_SECS: f32 = 0.05;
const BODY_LIFETIME: f32 = 0.6;
/// A predicted kill the server never confirms ends after this long.
const PREDICTION_TIMEOUT: f32 = 1.5;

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
        // Finish linking new enemy meshes in Update before removing defeated enemies.
        .add_systems(PostUpdate, tick_dying.before(TransformSystems::Propagate))
        .add_systems(
            Update,
            sync_life_state.run_if(in_state(Screen::Gameplay).or_else(in_state(Screen::GameOver))),
        );
}

/// Observer: apply damage and knockback when [`DamageDealt`] is triggered.
///
/// Enemy health, flinch and death are predictions. The reconciler overwrites
/// them with server state.
fn on_damage(
    on: On<DamageDealt>,
    mut targets: Query<(&mut Health, &mut Transform)>,
    enemies: Query<(), With<Enemy>>,
    tnua_entities: Query<(), With<TnuaController<ControlScheme>>>,
    mut commands: Commands,
) {
    let event = on.event();

    let Ok((mut health, mut transform)) = targets.get_mut(event.target) else {
        return;
    };

    let died = health.take_damage(event.damage);
    if enemies.contains(event.target) {
        if died {
            commands
                .entity(event.target)
                .try_insert(Dying::launch(event.force, false));
        } else {
            transform.translation += event.force.with_y(0.0) * FLINCH_SECS;
        }
    }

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
        feedback: event.feedback,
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

/// Throw the body, bounce it once or twice, then shrink it away.
fn tick_dying(
    time: Res<Time>,
    mut bodies: Query<(Entity, &mut Dying, &mut Transform, &mut Health)>,
    mut commands: Commands,
) {
    let dt = time.delta_secs();
    for (entity, mut body, mut transform, mut health) in &mut bodies {
        body.elapsed += dt;
        body.velocity.y -= 30.0 * dt;
        transform.translation += body.velocity * dt;
        if transform.translation.y < 0.5 {
            transform.translation.y = 0.5;
            body.velocity *= Vec3::new(0.6, -0.4, 0.6);
        }
        let axis = Vec3::Y.cross(body.velocity).normalize_or(Vec3::X);
        transform.rotate(Quat::from_axis_angle(axis, 10.0 * dt));
        let shrink = (BODY_LIFETIME - body.elapsed) / 0.2;
        transform.scale = Vec3::splat(shrink.clamp(0.01, 1.0));

        if body.confirmed && body.elapsed >= BODY_LIFETIME {
            commands.entity(entity).try_despawn();
        } else if body.elapsed >= PREDICTION_TIMEOUT {
            transform.scale = Vec3::ONE;
            health.current = health.current.max(1.0);
            commands.entity(entity).try_remove::<Dying>();
        }
    }
}

fn sync_life_state(
    screen: Res<State<Screen>>,
    bodies: Query<(), With<Dying>>,
    mode: Res<GameMode>,
    entities: Res<crate::networking::ServerEntityMap>,
    player: Single<&Health, (With<PlayerCombatant>, Without<RemotePlayer>)>,
    mut commands: Commands,
) {
    // Let the last body fly before the results cover it.
    let won = *mode == GameMode::Singleplayer
        && entities.local_kills >= game_core::combat::KILL_GOAL
        && bodies.is_empty();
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
    fn finish_linking_the_mesh_before_removing_a_body() {
        use bevy_open_vat::{prelude::VatAnimator, system::link_vat_meshes};

        let mut app = App::new();
        app.init_resource::<Time>()
            .add_plugins(plugin)
            // Exercise the order where removal queues first and both commands flush together.
            .add_systems(Update, link_vat_meshes.after_ignore_deferred(tick_dying));
        let body = app
            .world_mut()
            .spawn((
                Health::new(0.0),
                Transform::default(),
                Dying::launch(Vec3::ZERO, true),
                VatAnimator::new(default(), default(), default()),
            ))
            .id();
        let mesh = app
            .world_mut()
            .spawn((ChildOf(body), MeshMaterial3d::<StandardMaterial>::default()))
            .id();

        app.world_mut()
            .resource_mut::<Time>()
            .advance_by(std::time::Duration::from_secs_f32(BODY_LIFETIME));
        app.update();
        assert!(app.world().get_entity(mesh).is_err());
    }

    #[test]
    fn keep_only_bodies_the_server_confirms() {
        let mut app = App::new();
        app.init_resource::<Time>().add_plugins(plugin);
        let mut spawn = |confirmed| {
            app.world_mut()
                .spawn((
                    Enemy,
                    Health { current: 0.0, max: 50.0 },
                    Transform::from_xyz(0.0, 1.0, 0.0),
                    Dying::launch(Vec3::X * 6.0, confirmed),
                ))
                .id()
        };
        let (killed, mispredicted) = (spawn(true), spawn(false));
        app.world_mut()
            .resource_mut::<Time>()
            .advance_by(std::time::Duration::from_secs_f32(PREDICTION_TIMEOUT));
        app.update();
        assert!(app.world().get_entity(killed).is_err());
        assert!(app.world().get::<Dying>(mispredicted).is_none());
        assert!(!app.world().get::<Health>(mispredicted).unwrap().is_dead());
    }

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
