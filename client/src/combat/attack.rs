use super::*;
use crate::models::combat::{Stat, Stats};
use crate::player::ControlScheme;
use crate::player::control::{GroundPoundImpact, GroundPoundState, InputBuffer};
use crate::scripting::{EntityBehaviors, ScriptRegistryRes};
use avian3d::prelude::LinearVelocity;
use bevy_enhanced_input::prelude::{Fire, Start};
use game_core::weapons::Weapon;
use bevy_tnua::prelude::TnuaController;
use game_core::combat::{Direction, HitFeedback, Targets, defaults, ground_pound};
use game_core::runtime::types::Combatant as ScriptCombatant;

/// Visual constants for attack effects
pub const VFX_RANGE: f32 = defaults::ATTACK_RANGE;
pub const VFX_ARC_DEGREES: f32 = defaults::ATTACK_ARC;

pub fn plugin(app: &mut App) {
    app.add_observer(switch_weapon)
        .add_observer(buffer_attack)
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

fn switch_weapon(
    _: On<Start<crate::models::SwitchWeapon>>,
    mut player: Single<&mut AttackState, With<PlayerCombatant>>,
) {
    player.weapon = match player.weapon {
        Weapon::Fists => Weapon::Spear,
        Weapon::Spear => Weapon::Fists,
    };
}

/// `Fire` repeats while Attack is held, so holding and tapping both chain swings.
fn buffer_attack(_: On<Fire<Attack>>, mut buffer: ResMut<InputBuffer>) {
    buffer.buffer_attack();
}

/// Pick an enemy, face it and swing. `movement` closes the distance.
fn start_buffered_attack(
    mut buffer: ResMut<InputBuffer>,
    mut players: Query<
        (&mut AttackState, &mut Transform, &TnuaController<ControlScheme>),
        (With<PlayerCombatant>, Without<Enemy>, Without<GroundPoundState>),
    >,
    enemies: Query<(Entity, &Transform), LiveEnemy>,
) {
    if buffer.attack.is_none() {
        return;
    }
    let Ok((mut attack, mut transform, controller)) = players.single_mut() else {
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

/// Build a `ScriptCombatant` from ECS state.
fn build_combatant(
    entity: Entity,
    transform: &Transform,
    health: &Health,
    stats: Option<&Stats>,
) -> ScriptCombatant {
    let pos = transform.translation;
    let fwd = transform.forward().as_vec3();
    let default_stats = Stats::default();
    let s = stats.unwrap_or(&default_stats);
    ScriptCombatant {
        id: entity.to_bits(),
        pos_x: pos.x,
        pos_y: pos.y,
        pos_z: pos.z,
        dir_x: fwd.x,
        dir_z: fwd.z,
        health: health.current,
        max_health: health.max,
        attack_damage: s.get(&Stat::AttackDamage).max(defaults::ATTACK_DAMAGE),
        crit_chance: s.get(&Stat::CritChance).max(defaults::CRIT_CHANCE),
        crit_multiplier: s.get(&Stat::CritMultiplier).max(defaults::CRIT_MULTIPLIER),
        knockback_force: s.get(&Stat::Knockback).max(defaults::KNOCKBACK),
        attack_range: s.get(&Stat::AttackRange).max(defaults::ATTACK_RANGE),
        attack_arc: s.get(&Stat::AttackArc).max(defaults::ATTACK_ARC),
        attack_speed: s.get(&Stat::AttackSpeed).max(defaults::ATTACK_SPEED),
        fury_stacks: s.get(&Stat::Stacks) as i64,
        attack_speed_bonus: 0.0,
        cooldown_ready: true,
        speed: 0.0,
    }
}

/// Map a stat name string from Rune scripts to the `Stat` enum.
fn stat_from_name(name: &str) -> Stat {
    match name {
        "fury_stacks" => Stat::Stacks,
        "attack_damage" => Stat::AttackDamage,
        "attack_speed" => Stat::AttackSpeed,
        "crit_chance" => Stat::CritChance,
        "crit_multiplier" => Stat::CritMultiplier,
        "knockback" => Stat::Knockback,
        "attack_range" => Stat::AttackRange,
        "attack_arc" => Stat::AttackArc,
        "health" => Stat::Health,
        "max_health" => Stat::MaxHealth,
        _ => Stat::Custom(name.to_string()),
    }
}

type Attacker<'a> = (
    Entity,
    &'a Transform,
    &'a Health,
    &'a mut Stats,
    &'a AttackState,
    Option<&'a EntityBehaviors>,
);
type Target<'a> = (Entity, &'a Transform, &'a Health);

fn on_attack_hit(
    trigger: On<AttackIntent>,
    mut players: Query<Attacker, With<PlayerCombatant>>,
    enemies: Query<Target, LiveEnemy>,
    registry: Res<ScriptRegistryRes>,
    mut commands: Commands,
) {
    if let Ok(player) = players.get_mut(trigger.attacker) {
        predict_attack(player, None, &enemies, &registry, &mut commands);
    }
}

fn on_ground_pound_hit(
    trigger: On<GroundPoundImpact>,
    mut players: Query<Attacker, With<PlayerCombatant>>,
    enemies: Query<Target, LiveEnemy>,
    registry: Res<ScriptRegistryRes>,
    mut commands: Commands,
) {
    if let Ok(player) = players.single_mut() {
        predict_attack(
            player,
            Some(trigger.position),
            &enemies,
            &registry,
            &mut commands,
        );
    }
}

fn predict_attack(
    player: bevy::ecs::query::QueryItem<'_, '_, Attacker<'_>>,
    impact: Option<Vec3>,
    enemies: &Query<Target, LiveEnemy>,
    registry: &ScriptRegistryRes,
    commands: &mut Commands,
) {
    let (attacker, transform, health, mut stats, attack, behaviors) = player;
    let mut source = build_combatant(attacker, transform, health, Some(&stats));
    let (ability, launch, powered, group, direction) = if let Some(pos) = impact {
        source.pos_x = pos.x;
        source.pos_y = pos.y;
        source.pos_z = pos.z;
        source.attack_range = ground_pound::RADIUS;
        ("ground_pound", ground_pound::LAUNCH, true, Targets::Nearby, Direction::Outward)
    } else {
        let swing = attack.get_attack();
        source.attack_range *= swing.reach;
        (swing.ability, swing.launch, swing.heavy, swing.targets, swing.direction)
    };
    let origin = impact.unwrap_or(transform.translation);
    let forward = transform.forward().xz().normalize_or_zero();
    let mut targets = enemies
        .iter()
        .filter(|(_, tf, hp)| {
            let p = tf.translation;
            !hp.is_dead() && source.can_reach(p.x, p.y, p.z)
        })
        .map(|(e, tf, hp)| build_combatant(e, tf, hp, None))
        .collect();
    group.select(&mut source, &mut targets);
    let behaviors = behaviors.map(|b| b.0.clone()).unwrap_or_default();
    let result =
        match registry
            .0
            .resolve_attack(
                ability,
                source,
                targets,
                behaviors,
                game_core::rng::roll_attack(attack.attack_count),
            )
        {
            Ok(result) => result,
            Err(e) => {
                warn!("Rune attack failed: {e}");
                return;
            }
        };
    if let Some(fury) = result.fury {
        stats.fury = fury;
    }
    for (name, value) in result.stats {
        stats.set(stat_from_name(&name), value);
    }
    for (id, hit) in result.hits {
        let target = Entity::from_bits(id);
        let Ok((_, tf, _)) = enemies.get(target) else {
            continue;
        };
        let force = direction.knockback((tf.translation - origin).xz(), forward, hit.knockback, launch);
        commands.trigger(DamageDealt {
            source: attacker,
            target,
            damage: hit.damage,
            force,
            is_crit: hit.is_crit,
            feedback: HitFeedback::standard(hit.is_crit || powered),
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{sync::Arc, time::Duration};

    #[test]
    fn fury_reaches_attack_speed_refreshes_and_expires() {
        let mut registry = game_core::runtime::ScriptRegistry::new();
        registry
            .register(
                "stacking".into(),
                include_str!("../../../core/runes/behaviors/stacking.rune"),
            )
            .unwrap();
        registry
            .register(
                "melee_attack".into(),
                include_str!("../../../core/runes/abilities/melee_attack.rune"),
            )
            .unwrap();
        let mut app = App::new();
        app.insert_resource(ScriptRegistryRes(Arc::new(registry)))
            .insert_resource(Time::<Real>::default())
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
                EntityBehaviors(vec!["stacking".into()]),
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
}
