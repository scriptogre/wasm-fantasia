use super::{Attack, AttackAnimation, Direction, Targets, Trail};

const JAB: Attack = Attack {
    ability: "melee_attack",
    targets: Targets::Arc,
    direction: Direction::Outward,
    animation: AttackAnimation::PunchJab,
    trail: Trail::Arc { tilt: 0.12 },
    duration: 0.38,
    clip_contact: 0.55,
    reach: 1.0,
    launch: 3.0,
    heavy: false,
};

const CROSS: Attack = Attack {
    animation: AttackAnimation::PunchCross,
    trail: Trail::Arc { tilt: -0.12 },
    ..JAB
};

// TODO: Connect the finisher's radial launch to enemy collisions.
const FINISHER: Attack = Attack {
    ability: "finisher",
    targets: Targets::Nearby,
    direction: Direction::Outward,
    animation: AttackAnimation::MeleeHook,
    trail: Trail::Ring,
    duration: 0.50,
    clip_contact: 0.50,
    reach: 1.15,
    launch: 5.5,
    heavy: true,
};

pub fn get_attack(sequence: u32) -> Attack {
    const COMBO: [Attack; 3] = [JAB, CROSS, FINISHER];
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
    use crate::runtime::Combatant;
    use glam::Vec2;
    let mut source = Combatant {
        attack_range: 4.0,
        attack_arc: 180.0,
        dir_z: -1.0,
        ..Default::default()
    };
    let mut enemies = vec![
        Combatant {
            pos_x: 1.0,
            ..Default::default()
        },
        Combatant {
            pos_z: 2.0,
            ..Default::default()
        },
    ];
    let finisher = get_attack(3);
    let mix = Attack {
        direction: Direction::Forward,
        ..finisher
    };
    for attack in [finisher, mix] {
        attack.targets.select(&mut source, &mut enemies);
        assert_eq!(enemies.len(), 2);
    }
    let push = |attack: Attack| attack.direction.knockback(Vec2::X, Vec2::NEG_Y, 6.0, 0.0);
    assert_eq!(push(finisher), glam::Vec3::X * 6.0);
    assert_eq!(push(mix), glam::Vec3::NEG_Z * 6.0);
}
