use super::{Attack, AttackAnimation, AttackPresentation, AttackTiming, AttackVisual};
use crate::combat::{AttackArea, Hit, HitFeedback, Knockback, KnockbackDirection};
use std::time::Duration;

pub const COMBO: [Attack; 3] = [JAB, CROSS, FINISHER];

pub fn get_attack(sequence: u32) -> Attack {
    COMBO[sequence.saturating_sub(1) as usize % COMBO.len()]
}

const JAB: Attack = Attack {
    name: "Jab",
    area: AttackArea::Arc {
        radius: 4.0,
        angle: 180.0,
    },
    timing: AttackTiming {
        windup: Duration::from_millis(133),
        recovery: Duration::from_millis(247),
    },
    presentation: AttackPresentation {
        animation: AttackAnimation::PunchJab,
        clip_contact: 0.55,
        visual: AttackVisual::Crescent { tilt: 0.12 },
        visual_duration: Duration::from_millis(140),
    },
    hit: Hit {
        ability: "melee_attack",
        knockback: Knockback {
            direction: KnockbackDirection::Outward,
            lift_speed: 3.0,
        },
        feedback: HitFeedback::standard(false),
    },
};

const CROSS: Attack = Attack {
    name: "Cross",
    presentation: AttackPresentation {
        animation: AttackAnimation::PunchCross,
        visual: AttackVisual::Crescent { tilt: -0.12 },
        ..JAB.presentation
    },
    ..JAB
};

// TODO: Connect the finisher's radial launch to enemy collisions.
const FINISHER: Attack = Attack {
    name: "Finisher",
    area: AttackArea::Circle { radius: 4.6 },
    timing: AttackTiming {
        windup: Duration::from_millis(175),
        recovery: Duration::from_millis(325),
    },
    presentation: AttackPresentation {
        animation: AttackAnimation::MeleeHook,
        clip_contact: 0.50,
        visual: AttackVisual::ShockwaveRing,
        visual_duration: Duration::from_millis(220),
    },
    hit: Hit {
        ability: "finisher",
        knockback: Knockback {
            direction: KnockbackDirection::Outward,
            lift_speed: 5.5,
        },
        feedback: HitFeedback::standard(true),
    },
};

#[test]
fn repeat_combo_after_finisher() {
    use AttackAnimation::*;
    assert_eq!(
        [0, 1, 2, 3, 4].map(|n| get_attack(n).presentation.animation),
        [PunchJab, PunchJab, PunchCross, MeleeHook, PunchJab]
    );
}

#[test]
fn push_the_same_group_forward_or_outward() {
    use glam::{Vec2, Vec3Swizzles};
    let mut attack = FINISHER;
    let push = |attack: Attack| attack.hit.knockback.apply(Vec2::X, Vec2::NEG_Y, 6.0);
    assert_eq!(push(attack).xz(), Vec2::X * 6.0);
    attack.hit.knockback.direction = KnockbackDirection::Forward;
    assert_eq!(push(attack).xz(), Vec2::NEG_Y * 6.0);
    let mut source = crate::runtime::Combatant {
        attack_range: 4.0,
        attack_arc: 180.0,
        dir_z: -1.0,
        ..Default::default()
    };
    JAB.area.apply_to(&mut source);
    assert!(!source.can_reach(0.0, 0.0, 2.0));
    attack.area.apply_to(&mut source);
    assert!(source.can_reach(0.0, 0.0, 2.0));
}
