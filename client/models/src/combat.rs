use bevy::prelude::*;
use game_core::{
    combat::{Attack, ComboStep},
    weapons,
};

pub fn plugin(app: &mut App) {
    app.register_type::<Health>()
        .register_type::<AttackState>()
        .register_type::<EnemyBehavior>()
        .register_type::<EnemyType>();
}

/// Health component for any entity that can take damage.
#[derive(Component, Reflect, Debug, Clone)]
#[reflect(Component)]
pub struct Health {
    pub current: f32,
    pub max: f32,
}

impl Health {
    pub fn new(max: f32) -> Self {
        Self { current: max, max }
    }

    pub fn take_damage(&mut self, amount: f32) -> bool {
        self.current = (self.current - amount).max(0.0);
        self.current <= 0.0
    }

    pub fn is_dead(&self) -> bool {
        self.current <= 0.0
    }

    pub fn fraction(&self) -> f32 {
        self.current / self.max
    }
}

impl Default for Health {
    fn default() -> Self {
        Self::new(100.0)
    }
}

#[derive(Component, Reflect, Debug, Clone, Default)]
#[reflect(Component)]
pub struct AttackState {
    pub attack_count: u32,
    /// Enemy this swing dashes to.
    pub target: Option<Entity>,
    remaining: f32,
}

impl AttackState {
    pub fn get_step(&self) -> ComboStep {
        weapons::get_step(self.attack_count)
    }

    pub fn get_attack(&self) -> Attack {
        self.get_step().attack
    }

    pub fn get_animation(&self) -> crate::Animation {
        self.get_attack().presentation.animation.into()
    }

    pub fn get_duration(&self) -> f32 {
        self.get_attack().timing.get_duration().as_secs_f32()
    }

    pub fn is_attacking(&self) -> bool {
        self.remaining > 0.0
    }

    pub fn in_windup(&self) -> bool {
        self.time_to_hit() > 0.0
    }

    /// The remaining time includes recovery, even before contact.
    pub fn time_to_hit(&self) -> f32 {
        (self.remaining - self.get_attack().timing.recovery.as_secs_f32()).max(0.0)
    }

    /// Fit each part of the animation clip to its combat duration.
    pub fn clip_rate(&self, clip_duration: f32) -> f32 {
        let attack = self.get_attack();
        let contact = attack.presentation.clip_contact;
        let timing = attack.timing;
        if self.in_windup() {
            contact * clip_duration / timing.windup.as_secs_f32()
        } else {
            (1.0 - contact) * clip_duration / timing.recovery.as_secs_f32()
        }
    }

    fn windup_progress(&self) -> f32 {
        if self.in_windup() {
            (1.0 - self.time_to_hit() / self.get_attack().timing.windup.as_secs_f32()).max(0.0)
        } else {
            0.0
        }
    }

    /// Body turn in radians. It speeds up and completes as the hit lands.
    pub fn spin_angle(&self) -> f32 {
        let motion = self.get_attack().presentation.motion;
        motion.spin * std::f32::consts::TAU * self.windup_progress().powi(2)
    }

    /// The body snaps forward on contact and eases back during recovery.
    pub fn thrust(&self) -> f32 {
        if !self.is_attacking() {
            return 0.0;
        }
        if self.in_windup() {
            self.windup_progress().powi(4)
        } else {
            (self.remaining / self.get_attack().timing.recovery.as_secs_f32()).powi(2)
        }
    }

    /// Metres above the ground. The body lands as the hit does.
    pub fn hop_height(&self) -> f32 {
        let motion = self.get_attack().presentation.motion;
        motion.hop * (self.windup_progress() * std::f32::consts::PI).sin()
    }

    pub fn start_attack(&mut self, target: Option<Entity>) {
        self.attack_count += 1;
        self.target = target;
        self.remaining = self.get_duration();
    }

    /// Fire once, even when a long frame skips the whole recovery.
    pub fn advance(&mut self, dt: f32, speed: f32) -> bool {
        let winding_up = self.in_windup();
        self.remaining = (self.remaining - dt * speed.max(0.1)).max(0.0);
        winding_up && !self.in_windup()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hit_and_recovery_follow_swing_speed() {
        for speed in [1.0, 2.44] {
            let mut state = AttackState::default();
            for (hit, duration) in [(0.1224, 0.36), (0.144, 0.40), (0.276, 0.60)] {
                state.start_attack(None);
                let contact = state.get_attack().presentation.clip_contact;
                assert!((state.clip_rate(1.0) * hit - contact).abs() < 0.0001);
                let before_contact = hit / speed - 0.001;
                assert!(!state.advance(before_contact, speed));
                assert!(state.advance(0.002, speed));
                let recovery = state.clip_rate(1.0) * (duration - hit);
                assert!((recovery - (1.0 - contact)).abs() < 0.0001);
                assert!(!state.advance((duration - hit) / speed - 0.002, speed));
                assert!(state.is_attacking());
                assert!(!state.advance(0.002, speed));
                assert!(!state.is_attacking());
            }
        }
    }

    #[test]
    fn finisher_completes_its_spin_as_the_hit_lands() {
        let mut state = AttackState::default();
        for spins in [false, false, true] {
            state.start_attack(None);
            assert_eq!(state.spin_angle(), 0.0);
            let before_contact = state.time_to_hit() - 0.001;
            assert!(!state.advance(before_contact, 1.0));
            assert_eq!(state.spin_angle() > 6.0, spins);
            assert!(state.thrust() > 0.95);
            assert!(state.hop_height() < 0.05);
            assert!(state.advance(0.002, 1.0));
            assert_eq!(state.spin_angle(), 0.0);
            state.advance(1.0, 1.0);
        }
    }

    #[test]
    fn land_one_hit_per_swing_even_on_a_slow_frame() {
        let mut state = AttackState::default();
        for _ in 0..4 {
            state.start_attack(None);
            assert!(!state.advance(0.05, 1.0));
            assert!(state.advance(0.25, 1.0));
            assert!(!state.advance(0.5, 1.0));
            assert!(!state.is_attacking());
        }
        state.start_attack(None);
        assert!(state.advance(1.0, 1.0));
    }
}

/// Marker component for entities that can deal damage.
#[derive(Component, Reflect, Debug, Clone, Default)]
#[reflect(Component)]
pub struct Combatant;

/// Tag to identify the player for combat purposes.
#[derive(Component, Reflect, Debug, Clone, Default)]
#[reflect(Component)]
pub struct PlayerCombatant;

/// Tag to identify enemies.
#[derive(Component, Reflect, Debug, Clone, Default)]
#[reflect(Component)]
pub struct Enemy;

/// A body thrown by a killing blow. Prediction adds it before the server
/// answers. If the server disagrees, the enemy stands up again.
#[derive(Component, Debug)]
pub struct Dying {
    pub velocity: Vec3,
    /// Negative while the body waits for the flight that knocks it down.
    pub elapsed: f32,
    pub confirmed: bool,
}

impl Dying {
    pub fn launch(force: Vec3, delay: f32, confirmed: bool) -> Self {
        let planar = force.with_y(0.0);
        let speed = planar.length().clamp(7.0, 18.0);
        Self {
            velocity: planar.normalize_or_zero() * speed + Vec3::Y * (force.y + 2.0),
            elapsed: -delay,
            confirmed,
        }
    }
}

/// Enemies that can still be targeted and hit.
pub type LiveEnemy = (With<Enemy>, Without<Dying>);

/// Enemy variant type — determines visual scale and movement speed.
#[derive(Component, Default, Clone, Copy, PartialEq, Eq, Reflect, Debug)]
#[reflect(Component)]
#[repr(u8)]
pub enum EnemyType {
    #[default]
    Basic = 0,
    Fast = 1,
    Brute = 2,
}

impl EnemyType {
    pub fn from_u8(v: u8) -> Self {
        match v {
            1 => Self::Fast,
            2 => Self::Brute,
            _ => Self::Basic,
        }
    }

    pub fn scale(&self) -> f32 {
        match self {
            Self::Basic => 1.0,
            Self::Fast => 0.8,
            Self::Brute => 1.4,
        }
    }

    pub fn walk_speed(&self) -> f32 {
        match self {
            Self::Basic => 2.0,
            Self::Fast => 4.0,
            Self::Brute => 1.2,
        }
    }
}

/// Current behavior state for enemy AI and animation.
#[derive(Component, Default, Clone, Copy, PartialEq, Eq, Reflect, Debug)]
#[reflect(Component)]
pub enum EnemyBehavior {
    #[default]
    Idle,
    Chase,
    Attack,
}

impl EnemyBehavior {
    pub fn clip_name(&self) -> &'static str {
        match self {
            Self::Idle => "Zombie_Idle_Loop",
            Self::Chase => "Zombie_Walk_Fwd_Loop",
            Self::Attack => "Zombie_Scratch",
        }
    }
}

/// Queued knockback shove to apply on the next Tnua action feeding cycle.
/// Inserted by the damage observer, consumed by the knockback system that
/// runs after movement so `initiate_action_feeding()` has already been called.
#[derive(Component, Debug)]
#[component(storage = "SparseSet")]
pub struct PendingKnockback(pub Vec3);

// ── Events ──────────────────────────────────────────────────────────

use game_core::combat::HitFeedback;

// ── Intent ──────────────────────────────────────────────────────────

/// A swing left its rest pose. The hit follows at [`AttackIntent`].
#[derive(Event, Clone, Debug)]
pub struct SwingStarted {
    pub attacker: Entity,
}

/// Intent: the attack's hit frame was reached.
/// Resolved into [`DamageDealt`] + [`HitLanded`] per target.
#[derive(Event, Clone, Debug)]
pub struct AttackIntent {
    pub attacker: Entity,
}

// ── Mutations ───────────────────────────────────────────────────────

/// Mutation: damage was dealt to a target.
/// Caused by [`AttackIntent`] resolution. Triggers [`HitLanded`] and
/// potentially [`Died`].
#[derive(Event, Debug, Clone)]
pub struct DamageDealt {
    pub source: Entity,
    pub target: Entity,
    pub damage: f32,
    pub force: Vec3,
    pub is_crit: bool,
    pub feedback: HitFeedback,
    /// Seconds until the blow arrives. See [`game_core::combat::ResolvedHit::delay`].
    pub delay: f32,
}

/// Cross-domain mutation: an entity died.
/// Triggered by [`DamageDealt`] when health reaches zero.
#[derive(Event, Debug, Clone)]
pub struct Died {
    pub killer: Entity,
    pub entity: Entity,
}

/// A thrown body hit the ground and broke apart.
#[derive(Event, Debug, Clone)]
pub struct Shattered {
    pub position: Vec3,
    pub velocity: Vec3,
}

// ── Feedback ────────────────────────────────────────────────────────

/// **Client-predicted** hit feedback — triggers sound, flash, hit stop, screen shake.
///
/// Fired immediately on client-side combat resolution for responsive feel.
/// **Does not** trigger damage numbers — those use server-confirmed
/// [`CombatEvent`](game_client_networking::CombatEvent) instead.
#[derive(Event, Debug, Clone)]
pub struct HitLanded {
    pub source: Entity,
    pub target: Entity,
    pub damage: f32,
    pub force: Vec3,
    pub is_crit: bool,
    pub feedback: HitFeedback,
}

// ── Player control events (moved from player/control.rs) ────────────

/// Fired when the player lands a ground pound. Triggers AOE damage.
#[derive(Event)]
pub struct GroundPoundImpact {
    pub position: Vec3,
}

/// Fired when the player lands after being airborne. Impact scales with downward velocity.
#[derive(Event)]
pub struct LandingImpact {
    pub velocity_y: f32,
    pub position: Vec3,
}

// ── Stats system types ───────────────────────────────────────────────

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Stat keys for player/entity statistics.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Stat {
    Health,
    MaxHealth,
    AttackDamage,
    AbilityPower,
    Armor,
    MagicResist,
    AttackSpeed,
    MovementSpeed,
    CritChance,
    CritMultiplier,
    IsAttacking,
    AttackProgress,
    ComboCount,
    InWindup,
    InRecovery,
    Knockback,
    AttackRange,
    AttackArc,
    Stacks,
    StackDecay,
    Custom(String),
}

/// Base stats and the active Fury state. Attack speed includes its bonus.
#[derive(Component, Default, Clone, Debug, Serialize, Deserialize)]
pub struct Stats {
    #[serde(flatten)]
    pub values: HashMap<Stat, f32>,
    #[serde(skip)]
    pub fury: game_core::fury::Fury,
}

impl Stats {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with(mut self, stat: Stat, value: f32) -> Self {
        self.set(stat, value);
        self
    }

    pub fn get(&self, stat: &Stat) -> f32 {
        match stat {
            Stat::Stacks => self.fury.stacks as f32,
            Stat::AttackSpeed => {
                self.values.get(stat).copied().unwrap_or(1.0)
                    + game_core::fury::bonus_percent(self.fury.stacks) as f32 / 100.0
            }
            _ => self.values.get(stat).copied().unwrap_or(0.0),
        }
    }

    pub fn set(&mut self, stat: Stat, value: f32) {
        if stat == Stat::Stacks {
            self.fury.stacks = game_core::fury::bounded(value as i64);
        } else {
            self.values.insert(stat, value);
        }
    }
}
