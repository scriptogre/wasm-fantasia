use super::*;
use crate::models::combat::{Stat, Stats};
use crate::player::ControlScheme;
use crate::player::control::{GroundPoundImpact, GroundPoundState, InputBuffer};
use avian3d::prelude::LinearVelocity;
use bevy_enhanced_input::prelude::Fire;
use bevy_tnua::prelude::TnuaController;
use game_core::combat::{Attacker, Strike, defaults};

pub fn plugin(app: &mut App) {
    app.add_observer(buffer_attack)
        .add_observer(on_attack_hit)
        .add_observer(on_ground_pound_hit)
        .add_systems(Update, tick_fury.before(tick_attack_state))
        .add_systems(
            Update,
            (tick_attack_state, start_buffered_attack)
                .chain()
                .run_if(in_state(Screen::Gameplay)),
        );
}

fn tick_fury(time: Res<Time<Real>>, mut stats: Query<&mut Stats>) {
    let micros = time.delta().as_micros().min(u64::MAX as u128) as u64;
    for mut stats in &mut stats {
        if stats.fury.remaining_micros > 0 || stats.fury.stacks != 0 {
            stats.fury = game_core::fury::elapse(stats.fury, micros);
        }
    }
}

/// `Fire` repeats while Attack is held, so holding and tapping both chain swings.
fn buffer_attack(_: On<Fire<Attack>>, mut buffer: ResMut<InputBuffer>) {
    buffer.buffer_attack();
}

/// Pick an enemy, face it and swing. `movement` closes the distance.
fn start_buffered_attack(
    mut buffer: ResMut<InputBuffer>,
    mut players: Query<
        (
            Entity,
            &mut AttackState,
            &mut Transform,
            &TnuaController<ControlScheme>,
        ),
        (
            With<PlayerCombatant>,
            Without<Enemy>,
            Without<GroundPoundState>,
        ),
    >,
    enemies: Query<(Entity, &Transform), LiveEnemy>,
    mut commands: Commands,
) {
    if buffer.attack.is_none() {
        return;
    }
    let Ok((attacker, mut attack, mut transform, controller)) = players.single_mut() else {
        return;
    };
    if attack.is_attacking() || controller.basis_memory.standing_on_entity().is_none() {
        return;
    }
    buffer.attack = None;
    let target = targeting::pick_target(
        transform.translation,
        transform.forward().as_vec3(),
        controller.basis.desired_motion,
        enemies.iter().map(|(entity, tf)| (entity, tf.translation)),
    );
    if let Some((_, enemy)) = target.and_then(|entity| enemies.get(entity).ok()) {
        let aim = enemy.translation.with_y(transform.translation.y);
        transform.look_at(aim, Vec3::Y);
    }
    attack.start_attack(target);
    commands.trigger(SwingStarted { attacker });
}

/// Tick attack state timers and trigger hits based on time (not animation events).
fn tick_attack_state(
    time: Res<Time>,
    mut query: Query<(Entity, &mut AttackState, &Stats, &mut LinearVelocity)>,
    mut commands: Commands,
) {
    for (attacker, mut state, stats, mut velocity) in &mut query {
        if state.is_attacking() && state.advance(time.delta_secs(), stats.get(&Stat::AttackSpeed)) {
            // Plant the feet, or the dash slides through the enemy.
            if state.target.is_some() {
                velocity.0 = Vec3::Y * velocity.y;
            }
            commands.trigger(AttackIntent { attacker });
        }
    }
}

type Fighter<'a> = (Entity, &'a Transform, &'a mut Stats, &'a AttackState);
type Target<'a> = (Entity, &'a Transform, &'a Health);

fn on_attack_hit(
    trigger: On<AttackIntent>,
    mut players: Query<Fighter, With<PlayerCombatant>>,
    enemies: Query<Target, LiveEnemy>,
    mut commands: Commands,
) {
    if let Ok(player) = players.get_mut(trigger.attacker) {
        let origin = player.1.translation;
        let strike = Strike::Weapon(player.3.get_attack());
        predict_attack(player, origin, strike, &enemies, &mut commands);
    }
}

fn on_ground_pound_hit(
    trigger: On<GroundPoundImpact>,
    mut players: Query<Fighter, With<PlayerCombatant>>,
    enemies: Query<Target, LiveEnemy>,
    mut commands: Commands,
) {
    if let Ok(player) = players.single_mut() {
        predict_attack(
            player,
            trigger.position,
            Strike::Slam,
            &enemies,
            &mut commands,
        );
    }
}

fn predict_attack(
    player: bevy::ecs::query::QueryItem<'_, '_, Fighter<'_>>,
    origin: Vec3,
    strike: Strike,
    enemies: &Query<Target, LiveEnemy>,
    commands: &mut Commands,
) {
    let (source, transform, mut stats, attack) = player;
    let attacker = Attacker {
        origin,
        forward: transform.forward().xz().normalize_or_zero(),
        sequence: attack.attack_count,
        damage: stats.get(&Stat::AttackDamage).max(defaults::ATTACK_DAMAGE),
        knockback: stats.get(&Stat::Knockback).max(defaults::KNOCKBACK),
        range: stats.get(&Stat::AttackRange).max(defaults::ATTACK_RANGE),
        arc: stats.get(&Stat::AttackArc).max(defaults::ATTACK_ARC),
        crit_chance: stats.get(&Stat::CritChance).max(defaults::CRIT_CHANCE),
        crit_multiplier: stats
            .get(&Stat::CritMultiplier)
            .max(defaults::CRIT_MULTIPLIER),
    };
    let targets = enemies
        .iter()
        .map(|(e, tf, hp)| (e, tf.translation, hp.current));
    for (target, hit) in attacker.resolve(strike, &mut stats.fury, targets) {
        commands.trigger(DamageDealt {
            source,
            target,
            damage: hit.damage,
            force: hit.force,
            is_crit: hit.is_crit,
            feedback: hit.feedback,
            delay: hit.delay,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn fury_reaches_attack_speed_refreshes_and_expires() {
        let mut app = App::new();
        app.insert_resource(Time::<Real>::default())
            .add_observer(on_attack_hit)
            .add_systems(Update, tick_fury);
        let mut jab = AttackState::default();
        jab.start_attack(None);
        let attacker = app
            .world_mut()
            .spawn((
                PlayerCombatant,
                jab,
                Transform::default(),
                Health::new(100.0),
                Stats::new().with(Stat::AttackSpeed, 1.5),
            ))
            .id();
        app.world_mut().spawn((
            Enemy,
            Transform::from_xyz(0.0, 0.0, -1.0),
            Health::new(500.0),
        ));
        app.world_mut().trigger(AttackIntent { attacker });
        let stats = app.world().get::<Stats>(attacker).unwrap();
        assert_eq!(stats.get(&Stat::Stacks), 1.0);
        assert!((stats.get(&Stat::AttackSpeed) - 1.62).abs() < 0.00001);

        app.world_mut()
            .resource_mut::<Time<Real>>()
            .advance_by(Duration::from_secs(2));
        app.update();
        app.world_mut().trigger(AttackIntent { attacker });
        app.world_mut()
            .resource_mut::<Time<Real>>()
            .advance_by(Duration::from_secs(2));
        app.update();
        let stats = app.world().get::<Stats>(attacker).unwrap();
        assert_eq!(stats.get(&Stat::Stacks), 2.0);
        assert!((stats.get(&Stat::AttackSpeed) - 1.74).abs() < 0.00001);

        app.world_mut()
            .resource_mut::<Time<Real>>()
            .advance_by(Duration::from_millis(500));
        app.update();
        let stats = app.world().get::<Stats>(attacker).unwrap();
        assert_eq!(stats.get(&Stat::Stacks), 0.0);
        assert_eq!(stats.get(&Stat::AttackSpeed), 1.5);
    }

    #[derive(Resource, Default)]
    struct Hits(Vec<DamageDealt>);

    #[test]
    fn fists_and_slam_apply_their_own_hit_rules() {
        let mut app = App::new();
        app.init_resource::<Hits>()
            .add_observer(on_attack_hit)
            .add_observer(on_ground_pound_hit)
            .add_observer(|hit: On<DamageDealt>, mut hits: ResMut<Hits>| {
                hits.0.push(hit.event().clone());
            });
        let world = app.world_mut();
        let attacker = world
            .spawn((
                PlayerCombatant,
                AttackState::default(),
                Transform::default(),
                Health::default(),
                Stats::new(),
            ))
            .id();
        let front = world
            .spawn((
                Enemy,
                Transform::from_xyz(0.0, 0.0, -2.0),
                Health::new(500.0),
            ))
            .id();
        let back = world
            .spawn((Enemy, Transform::from_xyz(0.0, 0.0, 2.0), Health::new(30.0)))
            .id();
        world.spawn((
            Enemy,
            Transform::from_xyz(0.0, 3.0, -1.0),
            Health::new(500.0),
        ));

        let knockback = defaults::KNOCKBACK;
        for power in [1.0, 2.5] {
            let mut state = world.get_mut::<AttackState>(attacker).unwrap();
            state.start_attack(None);
            let swing = state.get_attack();
            world.trigger(AttackIntent { attacker });
            world.flush();
            let hits = std::mem::take(&mut world.resource_mut::<Hits>().0);
            assert_eq!(hits.len(), 1);
            assert_eq!(hits[0].target, front);
            assert_eq!(hits[0].damage, 25.0 * swing.damage * power);
            let push = knockback * swing.knockback * power;
            assert_eq!(hits[0].force, Vec3::new(0.0, swing.launch, -push));
        }

        let mut state = world.get_mut::<AttackState>(attacker).unwrap();
        state.start_attack(None);
        let finisher = state.get_attack();
        world.trigger(AttackIntent { attacker });
        world.flush();
        let hits = std::mem::take(&mut world.resource_mut::<Hits>().0);
        assert_eq!(hits.len(), 2);
        let hit = |id| hits.iter().find(|h| h.target == id).unwrap();
        assert_eq!(hit(front).damage, 25.0 * finisher.damage);
        assert_eq!(hit(back).damage, 30.0);
        let push = knockback * finisher.knockback;
        assert_eq!(hit(back).force, Vec3::new(0.0, finisher.launch, push));
        assert_eq!(world.get::<Stats>(attacker).unwrap().fury.stacks, 6);

        world
            .get_mut::<Stats>(attacker)
            .unwrap()
            .set(Stat::Stacks, 10.0);
        world.trigger(GroundPoundImpact {
            position: Vec3::ZERO,
        });
        world.flush();
        let hits = &world.resource::<Hits>().0;
        assert_eq!(hits.len(), 2);
        let hit = hits.iter().find(|h| h.target == front).unwrap();
        assert_eq!(hit.damage, 200.0);
        assert_eq!(hit.force, Vec3::new(0.0, 8.0, -20.0));
        assert_eq!(world.get::<Stats>(attacker).unwrap().fury.stacks, 0);
    }
}
