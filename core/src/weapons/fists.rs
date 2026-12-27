use super::{Attack, AttackAnimation, Direction, Targets, Trail};

pub const NAME: &str = "Fists";
pub const COMBO: [Attack; 3] = [JAB, CROSS, FINISHER];
pub const LUNGE_RANGE: f32 = 6.0;
pub const LUNGE_STOP: f32 = 1.5;
pub const LUNGE_SPEED: f32 = 40.0;
pub const HIT_FRACTION: f32 = 0.35;
pub const IMPACT_SOUND: &str = "audio/sfx/punch.wav";

const JAB: Attack = Attack {
    name: "Jab",
    damage: 1.0,
    knockback: 1.0,
    targets: Targets::Arc,
    direction: Direction::Outward,
    animation: AttackAnimation::PunchJab,
    trail: Trail::Arc { tilt: 0.12 },
    trail_duration: 0.14,
    duration: 0.38,
    clip_contact: 0.55,
    reach: 1.0,
    launch: 3.0,
    heavy: false,
};

const CROSS: Attack = Attack {
    name: "Cross",
    animation: AttackAnimation::PunchCross,
    trail: Trail::Arc { tilt: -0.12 },
    ..JAB
};

// TODO: Connect the finisher's radial launch to enemy collisions.
const FINISHER: Attack = Attack {
    name: "Finisher",
    damage: 2.0,
    knockback: 1.6,
    targets: Targets::Nearby,
    direction: Direction::Outward,
    animation: AttackAnimation::MeleeHook,
    trail: Trail::Ring,
    trail_duration: 0.22,
    duration: 0.50,
    clip_contact: 0.50,
    reach: 1.15,
    launch: 5.5,
    heavy: true,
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
