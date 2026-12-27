//! Shared combat logic — constants, hit detection, timing, feedback.

use crate::fury::{self, Fury};
use glam::{Vec2, Vec3, Vec3Swizzles};
use std::time::Duration;

pub const KILL_GOAL: u32 = 40;
pub const SLAM_FURY: i64 = 10;

/// Return the wave number and the enemies still needed to clear it.
pub fn next_wave(kills: u32) -> Option<(usize, u32)> {
    [8, 22, KILL_GOAL].into_iter().enumerate()
        .find(|&(_, end)| kills < end)
        .map(|(index, end)| (index + 1, end - kills))
}

/// The leap takes time, so Fury about to expire does not count as charged.
pub fn can_slam(fury: Fury) -> bool {
    fury.stacks >= SLAM_FURY && fury.remaining_micros > 800_000
}

pub mod defaults {
    pub const HEALTH: f32 = 100.0;
    pub const ATTACK_DAMAGE: f32 = 25.0;
    pub const CRIT_CHANCE: f32 = 0.20;
    pub const CRIT_MULTIPLIER: f32 = 2.5;
    pub const ATTACK_RANGE: f32 = 4.0;
    pub const ATTACK_ARC: f32 = 180.0;
    /// Max vertical distance between attacker and target for a hit to land.
    pub const ATTACK_VERTICAL_REACH: f32 = 2.0;
    /// Knockback velocity in m/s applied as an impulse. Crits multiply this by CritMultiplier.
    pub const KNOCKBACK: f32 = 6.0;
    pub const ATTACK_SPEED: f32 = 1.0;
    /// Server floor between swings. Shorter than a swing, so network jitter
    /// does not reject honest hits.
    pub const ATTACK_COOLDOWN_SECS: f32 = 0.25;
    /// Enemies per player that may attack at the same time.
    pub const MAX_ATTACKERS: usize = 2;
    pub const ENEMY_HEALTH: f32 = 500.0;
    pub const ENEMY_DETECTION_RANGE: f32 = 15.0;
    pub const ENEMY_ATTACK_RANGE: f32 = 2.0;
    pub const ENEMY_WALK_SPEED: f32 = 2.0;
    pub const ENEMY_ATTACK_COOLDOWN: f32 = 2.0;
    pub const ENEMY_ATTACK_DAMAGE: f32 = 10.0;
    /// Attack animation windup before hit (seconds).
    pub const ENEMY_ATTACK_WINDUP: f32 = 0.4;
    /// Attack animation hit frame (seconds).
    pub const ENEMY_ATTACK_HIT: f32 = 0.55;
    /// Full committed attack duration (seconds).
    pub const ENEMY_ATTACK_DURATION: f32 = 1.0;
    /// Hysteresis: must exceed this distance to leave attack idle (> ATTACK_RANGE).
    pub const ENEMY_ATTACK_DISENGAGE: f32 = 2.5;
    /// Minimum planar speed before enemies should visibly play locomotion.
    /// Filters out tiny settle jitter while keeping separation-driven shuffling
    /// on the walk clip instead of idle.
    pub const ENEMY_ANIMATION_SPEED_EPSILON: f32 = 0.1;

    /// Enemies within this radius push each other apart.
    pub const ENEMY_SEPARATION_RADIUS: f32 = 1.2;
    /// Separation speed in m/s (higher than walk speed so separation wins).
    pub const ENEMY_SEPARATION_STRENGTH: f32 = 2.0;
    /// Spawn ring inner radius (meters from player).
    pub const ENEMY_SPAWN_RADIUS_MIN: f32 = 10.0;
    /// Spawn ring outer radius (meters from player).
    pub const ENEMY_SPAWN_RADIUS_MAX: f32 = 25.0;

    /// Mass for enemy physics bodies (kg). Used for impulse-to-velocity
    /// conversion in knockback. Shared between server physics and combat.
    pub const ENEMY_MASS: f32 = 50.0;

    /// Y position for spawned enemies. Must match the physics-settled capsule
    /// center height so enemies stand on the ground, not sink into it.
    /// The server physics capsule(0.5, 1.0) settles at ~Y=1.0 on the floor plane.
    pub const ENEMY_SPAWN_Y: f32 = 1.0;
}

/// Committed AI decision. States with minimum durations cannot be interrupted.
/// Both client (singleplayer) and server (multiplayer) call this to ensure
/// identical behavior logic. The caller handles movement/DB writes.
/// Decision table (after committed Attack expires):
///
/// | Distance           | Cooldown ready | Result |
/// |--------------------|----------------|--------|
/// | ≤ ATTACK_RANGE     | yes            | Attack |
/// | ≤ ATTACK_RANGE     | no             | Idle   |
/// | RANGE..DISENGAGE   | yes            | Chase  |
/// | RANGE..DISENGAGE   | no             | Idle   |
/// | > DISENGAGE        | *              | Chase  |
///
/// The RANGE..DISENGAGE band prevents oscillation: enemies waiting for
/// cooldown stay Idle (no Chase↔Idle flicker from separation forces),
/// but resume Chase once cooldown is ready to close the gap and attack.
pub fn enemy_ai_decision(
    current_state: EnemyBehaviorKind,
    state_elapsed: f32,
    distance: f32,
    attack_cooldown_ready: bool,
) -> EnemyBehaviorKind {
    if current_state == EnemyBehaviorKind::Attack {
        if state_elapsed < defaults::ENEMY_ATTACK_DURATION {
            // Attack committed — cannot be interrupted.
            return EnemyBehaviorKind::Attack;
        }
        // Attack duration expired — MUST transition to Idle so that
        // last_attack_time gets set and the cooldown period starts.
        // Without this, the general logic immediately re-enters Attack
        // (cooldown_ready is still true) and the enemy never leaves Attack.
        return EnemyBehaviorKind::Idle;
    }

    if distance <= defaults::ENEMY_ATTACK_RANGE && attack_cooldown_ready {
        EnemyBehaviorKind::Attack
    } else if distance <= defaults::ENEMY_ATTACK_DISENGAGE && !attack_cooldown_ready {
        // In or near attack range but cooldown not ready — hold position.
        EnemyBehaviorKind::Idle
    } else if distance > defaults::ENEMY_ATTACK_RANGE {
        // Beyond attack range — close the gap.
        EnemyBehaviorKind::Chase
    } else {
        // In attack range, cooldown not ready — wait.
        EnemyBehaviorKind::Idle
    }
}

/// Choose the replicated visual state for an enemy.
///
/// Attack is authoritative. For non-attack states, derive locomotion from
/// actual planar movement instead of the AI decision so separation/knockback
/// cannot produce visible idle-sliding or rapid Idle<->Chase clip resets.
pub fn enemy_animation_state(decision: EnemyBehaviorKind, planar_speed: f32) -> EnemyBehaviorKind {
    if decision == EnemyBehaviorKind::Attack {
        EnemyBehaviorKind::Attack
    } else if planar_speed > defaults::ENEMY_ANIMATION_SPEED_EPSILON {
        EnemyBehaviorKind::Chase
    } else {
        EnemyBehaviorKind::Idle
    }
}

/// Shared enum for enemy AI decisions. Mirrors the client `EnemyBehavior`
/// component and the server `animation_state` column.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EnemyBehaviorKind {
    Idle,
    Chase,
    Attack,
}

impl EnemyBehaviorKind {
    pub const IDLE: u8 = 0;
    pub const CHASE: u8 = 1;
    pub const ATTACK: u8 = 2;

    /// Convert to the u8 representation used in server DB rows.
    pub fn as_u8(self) -> u8 {
        match self {
            Self::Idle => Self::IDLE,
            Self::Chase => Self::CHASE,
            Self::Attack => Self::ATTACK,
        }
    }

    /// Parse from the server DB u8 representation.
    pub fn from_u8(v: u8) -> Self {
        match v {
            Self::CHASE => Self::Chase,
            Self::ATTACK => Self::Attack,
            _ => Self::Idle,
        }
    }

    /// Convert to the string representation (for player animation protocol).
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Idle => "Idle",
            Self::Chase => "Chase",
            Self::Attack => "Attack",
        }
    }

    /// Parse from the string representation.
    pub fn parse_str(s: &str) -> Self {
        match s {
            "Chase" => Self::Chase,
            "Attack" => Self::Attack,
            _ => Self::Idle,
        }
    }
}

/// Player animation state encoding for the server DB (u8 wire format).
/// Mirrors `AnimationState` on the client — both sides use these constants.
pub mod player_anim_state {
    pub const IDLE: u8 = 0;
    pub const WALK: u8 = 1;
    pub const RUN: u8 = 2;
    pub const CROUCH: u8 = 3;
    pub const CROUCH_IDLE: u8 = 4;
    pub const JUMP_START: u8 = 5;
    pub const JUMP: u8 = 6;
    pub const JUMP_LAND: u8 = 7;
    pub const FALL: u8 = 8;
    pub const ROLL: u8 = 9;
    pub const LANDING_STUN: u8 = 10;
    pub const KNOCK_BACK: u8 = 11;
}

/// Enemy type encoding for the server DB.
pub mod enemy_types {
    pub const BASIC: u8 = 0;
    pub const FAST: u8 = 1;
    pub const BRUTE: u8 = 2;
}

/// Per-type enemy combat stats returned by [`enemy_defaults`].
#[derive(Debug, Clone, Copy)]
pub struct EnemyStats {
    pub health: f32,
    pub damage: f32,
    pub speed: f32,
    pub attack_range: f32,
    pub attack_speed: f32,
}

/// Returns the baseline stats for a given enemy type.
pub fn enemy_defaults(enemy_type: u8) -> EnemyStats {
    match enemy_type {
        enemy_types::FAST => EnemyStats {
            health: 200.0,
            damage: 10.0,
            speed: 4.0,
            attack_range: 2.0,
            attack_speed: 1.5,
        },
        enemy_types::BRUTE => EnemyStats {
            health: 1200.0,
            damage: 25.0,
            speed: 1.2,
            attack_range: 2.5,
            attack_speed: 0.5,
        },
        _ => EnemyStats {
            health: defaults::ENEMY_HEALTH,
            damage: defaults::ENEMY_ATTACK_DAMAGE,
            speed: defaults::ENEMY_WALK_SPEED,
            attack_range: defaults::ENEMY_ATTACK_RANGE,
            attack_speed: 1.0,
        },
    }
}

/// Effect type encoding for the server DB.
pub mod effect_types {
    pub const STACKING_DAMAGE: u8 = 0;
}

/// How one hit looks, sounds and feels. Each attack chooses its own.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HitFeedback {
    /// Adds a thud and keeps more hit stop at high attack speed.
    pub heavy: bool,
    /// Impact sound speed. Lower is deeper.
    pub pitch: f32,
    pub hit_stop_duration: f32,
    pub shake_intensity: f32,
    pub flash_duration: f32,
    pub rumble_strong: f32,
    pub rumble_weak: f32,
    /// Milliseconds.
    pub rumble_duration: f32,
}

impl HitFeedback {
    /// Slams, and light attacks that crit.
    pub const HEAVY: Self = Self {
        heavy: true,
        pitch: 1.0,
        hit_stop_duration: 0.09,
        shake_intensity: 0.60,
        flash_duration: 0.15,
        rumble_strong: 0.65,
        rumble_weak: 0.21,
        rumble_duration: 60.0,
    };
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Attack {
    pub name: &'static str,
    pub area: AttackArea,
    pub timing: AttackTiming,
    pub presentation: AttackPresentation,
    pub hit: Hit,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AttackTiming {
    pub windup: Duration,
    pub recovery: Duration,
}

impl AttackTiming {
    pub fn get_duration(self) -> Duration {
        self.windup + self.recovery
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AttackPresentation {
    pub animation: AttackAnimation,
    /// Contact point in the source animation, from 0 to 1.
    pub clip_contact: f32,
    pub visual: AttackVisual,
    pub visual_duration: Duration,
    pub motion: AttackMotion,
    /// Degrees removed from the camera field of view before contact.
    pub windup_zoom: f32,
    pub whoosh_pitch: f32,
    pub ripple_strength: f32,
}

/// How the body moves through a strike, on top of its animation clip.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AttackMotion {
    /// Full turns during the windup. Negative turns the other way.
    pub spin: f32,
    /// Radians the shoulders turn into the blow. Negative leads with the left fist.
    pub twist: f32,
    /// Radians the body pitches forward on contact.
    pub lean: f32,
    /// Metres the body rises before it drops onto the hit.
    pub hop: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ComboStep {
    pub attack: Attack,
    pub collision: Option<Collision>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum AttackVisual {
    /// A crescent. `side` is -1 to sweep from the left, or 1 from the right.
    Crescent { tilt: f32, side: f32 },
    /// A blast in every direction.
    ShockwaveRing,
}

/// Multiplayer clip IDs. Zero means no attack.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum AttackAnimation {
    PunchJab = 1,
    PunchCross = 2,
    MeleeHook = 3,
}

/// Radius in meters. Arc angles are measured in degrees.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum AttackArea {
    Arc { radius: f32, angle: f32 },
    Circle { radius: f32 },
}

impl AttackArea {
    pub fn get_radius(self) -> f32 {
        match self {
            Self::Arc { radius, .. } | Self::Circle { radius } => radius,
        }
    }

    pub fn get_angle(self) -> f32 {
        match self {
            Self::Arc { angle, .. } => angle,
            Self::Circle { .. } => 360.0,
        }
    }

    /// The fighter's range and arc stats scale the weapon's base dimensions.
    pub fn scale_by_stats(self, range: f32, arc: f32) -> Self {
        let radius = self.get_radius() * (range / defaults::ATTACK_RANGE);
        match self {
            Self::Arc { angle, .. } => Self::Arc {
                radius,
                angle: angle * (arc / defaults::ATTACK_ARC),
            },
            Self::Circle { .. } => Self::Circle { radius },
        }
    }

    pub fn contains(self, offset: Vec2, forward: Vec2) -> bool {
        let distance_sq = offset.length_squared();
        distance_sq <= self.get_radius().powi(2)
            && match self {
                Self::Circle { .. } => true,
                Self::Arc { angle, .. } => {
                    distance_sq <= 0.0001
                        || forward.dot(offset.normalize()) >= (angle.to_radians() / 2.0).cos()
                }
            }
    }
}

/// What to apply to each target in the attack area.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hit {
    pub damage_multiplier: f32,
    pub knockback: Knockback,
    pub feedback: HitFeedback,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Knockback {
    pub direction: KnockbackDirection,
    pub strength_multiplier: f32,
    pub lift_speed: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KnockbackDirection {
    Outward,
    Forward,
}

impl Knockback {
    pub fn apply(self, offset: Vec2, forward: Vec2, strength: f32) -> Vec3 {
        let direction = match self.direction {
            KnockbackDirection::Outward => offset.normalize_or(forward),
            KnockbackDirection::Forward => forward,
        };
        let push = direction * (strength * self.strength_multiplier);
        Vec3::new(push.x, self.lift_speed, push.y)
    }
}

/// What a launched body does to the rows it flies into.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Collision {
    /// How far a body carries, and how far to each side it hits.
    pub reach: f32,
    pub width: f32,
    /// Flight speed in m/s. It delays each contact.
    pub speed: f32,
    /// Rows that fall in turn. Each fallen row flies into the next.
    pub rows: u32,
    pub hit: Hit,
}

/// A body in flight, from the moment it was struck.
#[derive(Clone, Copy)]
struct Flight {
    from: Vec3,
    heading: Vec2,
    delay: f32,
}

impl Collision {
    /// The flight of whoever `body` hits at `position`, if its path gets there.
    fn meet(&self, body: &Flight, position: Vec3) -> Option<Flight> {
        let offset = position - body.from;
        let along = offset.xz().dot(body.heading);
        let aside = offset.xz().perp_dot(body.heading).abs();
        (along > 0.0
            && along <= self.reach
            && aside <= self.width
            && offset.y.abs() <= defaults::ATTACK_VERTICAL_REACH)
            .then(|| Flight {
                from: position,
                heading: offset.xz().normalize_or(body.heading),
                delay: body.delay + along / self.speed,
            })
    }
}

pub enum Strike {
    Weapon(ComboStep),
    Slam,
    Landing(f32),
}

pub struct Attacker {
    pub origin: Vec3,
    pub forward: Vec2,
    pub sequence: u32,
    pub damage: f32,
    pub knockback: f32,
    pub range: f32,
    pub arc: f32,
    pub crit_chance: f32,
    pub crit_multiplier: f32,
}

/// One target's result after stats, critical hits and remaining health.
pub struct ResolvedHit {
    pub damage: f32,
    pub force: Vec3,
    pub is_crit: bool,
    pub feedback: HitFeedback,
    /// Seconds until a flying body reaches this target. Zero for a direct hit.
    /// Damage is final at once. Only the presentation waits.
    pub delay: f32,
}

struct Impact {
    area: AttackArea,
    hit: Hit,
    base_knockback: f32,
    collision: Option<Collision>,
}

impl Attacker {
    fn compute_impact(&self, strike: Strike, charged: bool) -> Impact {
        let slam = |radius: f32, power, lift_speed| Impact {
            area: AttackArea::Circle {
                radius: radius.min(if charged { ground_pound::RADIUS } else { 3.6 }),
            },
            hit: Hit {
                damage_multiplier: power * if charged { 2.0 } else { 1.0 },
                knockback: Knockback {
                    direction: KnockbackDirection::Outward,
                    strength_multiplier: 1.0,
                    lift_speed,
                },
                feedback: HitFeedback::HEAVY,
            },
            base_knockback: ground_pound::KNOCKBACK,
            collision: None,
        };
        match strike {
            Strike::Weapon(ComboStep { attack, collision }) => Impact {
                area: attack.area.scale_by_stats(self.range, self.arc),
                hit: attack.hit,
                base_knockback: self.knockback,
                collision,
            },
            Strike::Slam => slam(
                ground_pound::RADIUS,
                ground_pound::DAMAGE_MULTIPLIER,
                ground_pound::LAUNCH,
            ),
            Strike::Landing(speed) => {
                let (radius, _, launch) = landing_aoe::scaled_params(speed);
                slam(radius, landing_aoe::DAMAGE_MULTIPLIER, launch)
            }
        }
    }

    /// Each host keeps its own target type: a Bevy entity or a database row.
    pub fn resolve<T>(
        &self,
        strike: Strike,
        fury: &mut Fury,
        targets: impl Iterator<Item = (T, Vec3, f32)>,
    ) -> Vec<(T, ResolvedHit)> {
        let charged = fury.stacks >= SLAM_FURY && !matches!(strike, Strike::Weapon(_));
        let impact = self.compute_impact(strike, charged);
        let is_crit = crate::rng::roll_attack(self.sequence) < self.crit_chance;
        let multiplier = if is_crit { self.crit_multiplier } else { 1.0 };
        let damage = self.damage * impact.hit.damage_multiplier * multiplier;
        let strength = impact.base_knockback * multiplier;
        let feedback = if is_crit && !impact.hit.feedback.heavy {
            HitFeedback::HEAVY
        } else {
            impact.hit.feedback
        };
        let mut hits = Vec::new();
        let mut launched = Vec::new();
        let mut standing = Vec::new();
        for (target, position, health) in targets {
            let delta = position - self.origin;
            if !delta.is_finite() || health <= 0.0 {
                continue;
            }
            if delta.y.abs() > defaults::ATTACK_VERTICAL_REACH
                || !impact.area.contains(delta.xz(), self.forward)
            {
                if impact.collision.is_some() {
                    standing.push((target, position, health));
                }
                continue;
            }
            let force = impact
                .hit
                .knockback
                .apply(delta.xz(), self.forward, strength);
            if impact.collision.is_some() {
                launched.push(Flight {
                    from: position,
                    heading: force.xz().normalize_or_zero(),
                    delay: 0.0,
                });
            }
            hits.push((
                target,
                ResolvedHit {
                    damage: damage.min(health).max(0.0),
                    force,
                    is_crit,
                    feedback,
                    delay: 0.0,
                },
            ));
        }
        if let Some(collision) = impact.collision {
            self.knock_down_rows(collision, is_crit, launched, standing, &mut hits);
        }
        for _ in &hits {
            *fury = fury::on_hit(fury.stacks, is_crit);
        }
        if charged {
            *fury = Fury::default();
        }
        hits
    }

    /// Follow launched bodies into the next rows. Each target falls once, to
    /// the first body that reaches it.
    fn knock_down_rows<T>(
        &self,
        collision: Collision,
        is_crit: bool,
        mut launched: Vec<Flight>,
        mut standing: Vec<(T, Vec3, f32)>,
        hits: &mut Vec<(T, ResolvedHit)>,
    ) {
        let multiplier = if is_crit { self.crit_multiplier } else { 1.0 };
        for _ in 0..collision.rows {
            let mut struck = Vec::new();
            let mut untouched = Vec::new();
            for (target, position, health) in standing {
                let Some(flight) = launched
                    .iter()
                    .filter_map(|body| collision.meet(body, position))
                    .min_by(|a, b| a.delay.total_cmp(&b.delay))
                else {
                    untouched.push((target, position, health));
                    continue;
                };
                let hit = collision.hit;
                hits.push((
                    target,
                    ResolvedHit {
                        damage: (self.damage * hit.damage_multiplier * multiplier)
                            .min(health)
                            .max(0.0),
                        force: hit
                            .knockback
                            .apply(flight.heading, self.forward, self.knockback),
                        is_crit,
                        feedback: hit.feedback,
                        delay: flight.delay,
                    },
                ));
                struck.push(flight);
            }
            launched = struck;
            standing = untouched;
        }
    }
}

/// Check if enough time has passed since last attack (respecting attack speed).
pub fn can_attack(last_attack_micros: i64, now_micros: i64, attack_speed: f32) -> bool {
    let cooldown_micros =
        (defaults::ATTACK_COOLDOWN_SECS as f64 * 1_000_000.0 / attack_speed as f64) as i64;
    now_micros - last_attack_micros >= cooldown_micros
}

#[cfg(test)]
pub(crate) fn make_attacker() -> Attacker {
    Attacker {
        origin: Vec3::ZERO,
        forward: Vec2::NEG_Y,
        sequence: 1,
        damage: 25.0,
        knockback: 6.0,
        range: 4.0,
        arc: 180.0,
        crit_chance: 0.0,
        crit_multiplier: 2.5,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extend_windup_without_shortening_recovery() {
        let mut timing = AttackTiming {
            windup: Duration::from_millis(100),
            recovery: Duration::from_millis(200),
        };
        timing.windup += Duration::from_millis(150);
        assert_eq!(timing.get_duration(), Duration::from_millis(450));
        assert_eq!(timing.recovery, Duration::from_millis(200));
    }

    #[test]
    fn scale_weapon_dimensions_with_fighter_bonuses() {
        let arc = AttackArea::Arc {
            radius: 3.0,
            angle: 90.0,
        };
        assert_eq!(
            arc.scale_by_stats(6.0, 240.0),
            AttackArea::Arc {
                radius: 4.5,
                angle: 120.0
            }
        );
        let circle = AttackArea::Circle { radius: 5.0 };
        assert_eq!(
            circle.scale_by_stats(6.0, 240.0),
            AttackArea::Circle { radius: 7.5 }
        );
    }

    #[test]
    fn miss_keeps_fury_unless_the_slam_was_charged() {
        let attacker = make_attacker();
        let charged = fury::on_hit(SLAM_FURY - 1, false);
        let mut fury = charged;
        let outside = [((), Vec3::Z * 7.0, 100.0)];
        let punch = Strike::Weapon(crate::weapons::get_step(1));
        assert!(
            attacker
                .resolve(punch, &mut fury, outside.into_iter())
                .is_empty()
        );
        assert_eq!(fury, charged);
        assert!(
            attacker
                .resolve(Strike::Slam, &mut fury, outside.into_iter())
                .is_empty()
        );
        assert_eq!(fury, Fury::default());
    }

    #[test]
    fn landing_caps_range_and_uses_one_crit_roll_for_the_group() {
        let attacker = Attacker {
            crit_chance: 1.0,
            ..make_attacker()
        };
        let mut fury = Fury::default();
        let targets = [
            (1, Vec3::Z * 3.5, 800.0),
            (2, Vec3::X, 100.0),
            (3, Vec3::X * 4.0, 800.0),
        ];
        let hits = attacker.resolve(Strike::Landing(25.0), &mut fury, targets.into_iter());
        assert_eq!(hits.len(), 2);
        assert!(hits.iter().all(|(_, hit)| hit.is_crit));
        assert_eq!(hits[0].1.damage, 500.0);
        assert_eq!(hits[1].1.damage, 100.0);
        assert_eq!(fury.stacks, 6);
    }

    #[test]
    fn stop_after_three_waves() {
        assert_eq!(next_wave(0), Some((1, 8)));
        assert_eq!(next_wave(7), Some((1, 1)));
        assert_eq!(next_wave(8), Some((2, 14)));
        assert_eq!(next_wave(22), Some((3, 18)));
        assert_eq!(next_wave(KILL_GOAL), None);
    }

    #[test]
    fn slam_needs_enough_fury_and_time() {
        let charged = Fury { stacks: SLAM_FURY, remaining_micros: 2_500_000 };
        assert!(can_slam(charged));
        assert!(!can_slam(Fury { stacks: SLAM_FURY - 1, ..charged }));
        assert!(!can_slam(Fury { remaining_micros: 500_000, ..charged }));
    }

    #[test]
    fn enemy_animation_state_keeps_attack_authoritative() {
        assert_eq!(
            enemy_animation_state(EnemyBehaviorKind::Attack, 0.0),
            EnemyBehaviorKind::Attack
        );
    }

    #[test]
    fn enemy_animation_state_uses_motion_for_non_attack_states() {
        assert_eq!(
            enemy_animation_state(EnemyBehaviorKind::Idle, 0.5),
            EnemyBehaviorKind::Chase
        );
        assert_eq!(
            enemy_animation_state(EnemyBehaviorKind::Chase, 0.0),
            EnemyBehaviorKind::Idle
        );
    }
}

// ============================================================================
// AOE CONSTANTS — shared between client and server
// ============================================================================

/// Ground pound AOE constants.
pub mod ground_pound {
    pub const RADIUS: f32 = 6.0;
    pub const DAMAGE_MULTIPLIER: f32 = 4.0;
    pub const KNOCKBACK: f32 = 20.0;
    pub const LAUNCH: f32 = 8.0;
    /// Minimum downward velocity to allow ground pound activation.
    /// Low threshold so it triggers almost immediately after jump apex.
    pub const MIN_VELOCITY: f32 = 0.5;
}

/// Landing AOE constants — high-velocity landings damage nearby enemies.
pub mod landing_aoe {
    /// Minimum fall velocity to trigger landing AOE damage.
    pub const MIN_VELOCITY: f32 = 10.0;
    /// Fall velocity that gives maximum AOE radius and knockback.
    pub const MAX_VELOCITY: f32 = 25.0;
    pub const MIN_RADIUS: f32 = 3.0;
    pub const MAX_RADIUS: f32 = 8.0;
    pub const KNOCKBACK: f32 = 14.0;
    pub const LAUNCH: f32 = 6.0;
    pub const DAMAGE_MULTIPLIER: f32 = 8.0;

    /// Compute velocity-scaled AOE parameters. Returns (radius, knockback, launch).
    pub fn scaled_params(velocity_y: f32) -> (f32, f32, f32) {
        let t = ((velocity_y - MIN_VELOCITY) / (MAX_VELOCITY - MIN_VELOCITY)).clamp(0.0, 1.0);
        let radius = MIN_RADIUS + (MAX_RADIUS - MIN_RADIUS) * t;
        let kb = KNOCKBACK * (0.5 + 0.5 * t);
        let launch = LAUNCH * (0.5 + 0.5 * t);
        (radius, kb, launch)
    }
}
