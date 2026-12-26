use super::{Attack, AttackAnimation, Trail};

const JAB: Attack = Attack {
    ability: "melee_attack",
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
