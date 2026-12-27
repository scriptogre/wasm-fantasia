use super::{Attack, AttackAnimation, Direction, HitFeedback, Targets, Trail};

pub const NAME: &str = "Fists";
pub const COMBO: [Attack; 3] = [JAB, CROSS, FINISHER];
pub const LUNGE_RANGE: f32 = 6.0;
pub const LUNGE_STOP: f32 = 1.5;
pub const LUNGE_SPEED: f32 = 40.0;
pub const HIT_FRACTION: f32 = 0.35;
pub const IMPACT_SOUND: &str = "audio/sfx/punch.wav";

/// Quick and light: a narrow, straight trail and a high snap.
const JAB: Attack = Attack {
    name: "Jab",
    damage: 1.0,
    knockback: 1.0,
    targets: Targets::Arc,
    direction: Direction::Outward,
    animation: AttackAnimation::PunchJab,
    spin: 0.0,
    trail: Trail::Arc { tilt: 0.12, width: 0.35 },
    trail_duration: 0.12,
    duration: 0.38,
    clip_contact: 0.55,
    reach: 1.0,
    launch: 3.0,
    feedback: HitFeedback {
        heavy: false,
        pitch: 1.15,
        hit_stop_duration: 0.03,
        shake_intensity: 0.10,
        flash_duration: 0.06,
        rumble_strong: 0.20,
        rumble_weak: 0.30,
        rumble_duration: 45.0,
    },
};

/// Firmer: a wide, slanted trail, a lower smack and a longer bite.
const CROSS: Attack = Attack {
    name: "Cross",
    animation: AttackAnimation::PunchCross,
    trail: Trail::Arc { tilt: -0.38, width: 0.8 },
    trail_duration: 0.16,
    feedback: HitFeedback {
        heavy: false,
        pitch: 0.95,
        hit_stop_duration: 0.055,
        shake_intensity: 0.20,
        flash_duration: 0.09,
        rumble_strong: 0.40,
        rumble_weak: 0.20,
        rumble_duration: 70.0,
    },
    ..JAB
};

/// Whip around once, freeze the whole crowd on contact, then blast it outward.
// TODO: Connect the finisher's radial launch to enemy collisions.
const FINISHER: Attack = Attack {
    name: "Finisher",
    damage: 2.0,
    knockback: 1.6,
    targets: Targets::Nearby,
    direction: Direction::Outward,
    animation: AttackAnimation::MeleeHook,
    spin: 1.0,
    trail: Trail::Ring { height: 2.5 },
    trail_duration: 0.32,
    duration: 0.50,
    clip_contact: 0.50,
    reach: 1.15,
    launch: 5.5,
    feedback: HitFeedback {
        heavy: true,
        pitch: 0.72,
        hit_stop_duration: 0.11,
        shake_intensity: 0.42,
        flash_duration: 0.18,
        rumble_strong: 0.90,
        rumble_weak: 0.40,
        rumble_duration: 160.0,
    },
};

pub fn get_attack(sequence: u32) -> Attack {
    // Sequence zero previews the first attack.
    COMBO[sequence.saturating_sub(1) as usize % COMBO.len()]
}

#[test]
fn repeat_combo_after_finisher() {
    use AttackAnimation::*;
    assert_eq!(
        [0, 1, 2, 3, 4].map(|n| get_attack(n).animation),
        [PunchJab, PunchJab, PunchCross, MeleeHook, PunchJab]
    );
}

#[test]
fn push_the_same_group_forward_or_outward() {
    use glam::{Vec2, Vec3};
    let finisher = get_attack(3);
    let mix = Attack {
        direction: Direction::Forward,
        ..finisher
    };
    for attack in [finisher, mix] {
        assert!(attack.targets.contains(Vec2::Y, Vec2::NEG_Y, 4.0, 180.0));
    }
    let push = |attack: Attack| attack.direction.knockback(Vec2::X, Vec2::NEG_Y, 6.0, 0.0);
    assert_eq!(push(finisher), Vec3::X * 6.0);
    assert_eq!(push(mix), Vec3::NEG_Z * 6.0);
}
