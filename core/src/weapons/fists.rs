use super::{
    Attack, AttackAnimation, AttackMotion, AttackPresentation, AttackTiming, AttackVisual,
    ComboStep,
};
use crate::combat::{AttackArea, Collision, Hit, HitFeedback, Knockback, KnockbackDirection};
use std::time::Duration;

pub const NAME: &str = "Fists";
pub const LUNGE_RANGE: f32 = 6.0;
pub const LUNGE_STOP: f32 = 1.5;
pub const LUNGE_SPEED: f32 = 48.0;
pub const IMPACT_SOUND: &str = "audio/sfx/punch.wav";

pub const COMBO: [ComboStep; 3] = [
    ComboStep {
        attack: JAB,
        collision: None,
    },
    ComboStep {
        attack: CROSS,
        collision: None,
    },
    ComboStep {
        attack: FINISHER,
        collision: Some(CRASH),
    },
];

pub fn get_step(sequence: u32) -> ComboStep {
    COMBO[sequence.saturating_sub(1) as usize % COMBO.len()]
}

/// A snap from the left that holds the crowd in place.
const JAB: Attack = Attack {
    name: "Jab",
    area: AttackArea::Arc {
        radius: 4.0,
        angle: 180.0,
    },
    timing: AttackTiming {
        windup: Duration::from_micros(122_400),
        recovery: Duration::from_micros(237_600),
    },
    presentation: AttackPresentation {
        animation: AttackAnimation::PunchJab,
        clip_contact: 0.55,
        visual: AttackVisual::Crescent {
            tilt: 0.16,
            side: -1.0,
        },
        visual_duration: Duration::from_millis(200),
        motion: AttackMotion {
            spin: 0.0,
            twist: -0.4,
            lean: 0.15,
            hop: 0.0,
        },
        windup_zoom: 0.0,
        whoosh_pitch: 1.25,
        ripple_strength: 0.22,
    },
    hit: Hit {
        damage_multiplier: 0.8,
        knockback: Knockback {
            direction: KnockbackDirection::Outward,
            strength_multiplier: 0.35,
            lift_speed: 3.0,
        },
        feedback: HitFeedback {
            heavy: false,
            pitch: 1.25,
            hit_stop_duration: 0.035,
            shake_intensity: 0.22,
            flash_duration: 0.06,
            rumble_strong: 0.15,
            rumble_weak: 0.40,
            rumble_duration: 45.0,
        },
    },
};

/// Pops the whole front off its feet, so the finisher meets it in the air.
const CROSS: Attack = Attack {
    name: "Cross",
    area: AttackArea::Arc {
        radius: 4.4,
        angle: 180.0,
    },
    timing: AttackTiming {
        windup: Duration::from_millis(144),
        recovery: Duration::from_millis(256),
    },
    presentation: AttackPresentation {
        animation: AttackAnimation::PunchCross,
        clip_contact: 0.55,
        visual: AttackVisual::Crescent {
            tilt: -0.34,
            side: 1.0,
        },
        visual_duration: Duration::from_millis(240),
        motion: AttackMotion {
            spin: 0.0,
            twist: 0.55,
            lean: 0.25,
            hop: 0.0,
        },
        windup_zoom: 0.0,
        whoosh_pitch: 0.95,
        ripple_strength: 0.38,
    },
    hit: Hit {
        damage_multiplier: 1.0,
        knockback: Knockback {
            direction: KnockbackDirection::Outward,
            strength_multiplier: 0.35,
            lift_speed: 8.0,
        },
        feedback: HitFeedback {
            heavy: false,
            pitch: 0.95,
            hit_stop_duration: 0.065,
            shake_intensity: 0.38,
            flash_duration: 0.09,
            rumble_strong: 0.45,
            rumble_weak: 0.25,
            rumble_duration: 75.0,
        },
    },
};

/// Coil, leap and whip around once, then blast the circle into the rows behind it.
const FINISHER: Attack = Attack {
    name: "Finisher",
    area: AttackArea::Circle { radius: 5.0 },
    timing: AttackTiming {
        windup: Duration::from_millis(276),
        recovery: Duration::from_millis(324),
    },
    presentation: AttackPresentation {
        animation: AttackAnimation::MeleeHook,
        clip_contact: 0.50,
        visual: AttackVisual::ShockwaveRing,
        visual_duration: Duration::from_millis(420),
        motion: AttackMotion {
            spin: 1.0,
            twist: 0.7,
            lean: 0.5,
            hop: 0.7,
        },
        windup_zoom: 7.0,
        whoosh_pitch: 0.72,
        ripple_strength: 0.8,
    },
    hit: Hit {
        damage_multiplier: 2.4,
        knockback: Knockback {
            direction: KnockbackDirection::Outward,
            strength_multiplier: 2.6,
            lift_speed: 6.0,
        },
        feedback: HitFeedback {
            heavy: true,
            pitch: 0.72,
            hit_stop_duration: 0.14,
            shake_intensity: 0.80,
            flash_duration: 0.20,
            rumble_strong: 1.0,
            rumble_weak: 0.50,
            rumble_duration: 200.0,
        },
    },
};

const CRASH: Collision = Collision {
    reach: 6.5,
    width: 1.0,
    speed: 16.0,
    rows: 2,
    hit: Hit {
        damage_multiplier: 1.4,
        knockback: Knockback {
            direction: KnockbackDirection::Outward,
            strength_multiplier: 1.6,
            lift_speed: 5.0,
        },
        feedback: HitFeedback {
            heavy: false,
            pitch: 1.1,
            hit_stop_duration: 0.0,
            shake_intensity: 0.26,
            flash_duration: 0.12,
            rumble_strong: 0.30,
            rumble_weak: 0.30,
            rumble_duration: 40.0,
        },
    },
};

#[test]
fn repeat_combo_after_finisher() {
    use AttackAnimation::*;
    assert_eq!(
        [0, 1, 2, 3, 4].map(|n| get_step(n).attack.presentation.animation),
        [PunchJab, PunchJab, PunchCross, MeleeHook, PunchJab]
    );
}

#[test]
fn keep_the_crowd_in_reach_until_the_finisher() {
    use crate::combat::defaults;
    let drift: f32 = [JAB, CROSS]
        .iter()
        // Time in the air under the server's 30 m/s² gravity.
        .map(|a| {
            defaults::KNOCKBACK
                * a.hit.knockback.strength_multiplier
                * 2.0
                * a.hit.knockback.lift_speed
                / 30.0
        })
        .sum();
    assert!(LUNGE_STOP + drift < FINISHER.area.get_radius());
    let softened =
        defaults::ATTACK_DAMAGE * (JAB.hit.damage_multiplier + CROSS.hit.damage_multiplier);
    assert!(softened < 50.0, "the finisher should land the kill");
}

#[test]
fn push_the_same_group_forward_or_outward() {
    use glam::{Vec2, Vec3Swizzles};
    let mut attack = FINISHER;
    attack.hit.knockback.strength_multiplier = 1.0;
    let push = |attack: Attack| attack.hit.knockback.apply(Vec2::X, Vec2::NEG_Y, 6.0);
    assert_eq!(push(attack).xz(), Vec2::X * 6.0);
    attack.hit.knockback.direction = KnockbackDirection::Forward;
    assert_eq!(push(attack).xz(), Vec2::NEG_Y * 6.0);
    assert!(!JAB.area.contains(Vec2::Y, Vec2::NEG_Y));
    assert!(attack.area.contains(Vec2::Y, Vec2::NEG_Y));
}

#[test]
fn finisher_knocks_down_the_rows_behind_the_circle() {
    use crate::combat::{Strike, make_attacker};
    use crate::fury::Fury;
    use glam::Vec3;

    let attacker = make_attacker();
    let mut fury = Fury::default();
    let targets = [
        ("circle", Vec3::X * 2.0, 100.0),
        ("second row", Vec3::X * 7.0, 100.0),
        ("third row", Vec3::X * 12.0, 100.0),
        ("fourth row", Vec3::X * 17.0, 100.0),
        ("beside the path", Vec3::new(7.0, 0.0, 3.0), 100.0),
        ("behind nobody", Vec3::NEG_X * 7.0, 100.0),
    ];
    let step = get_step(3);
    let direct = ComboStep {
        collision: None,
        ..step
    };
    let direct_hits = attacker.resolve(
        Strike::Weapon(direct),
        &mut Fury::default(),
        targets.into_iter(),
    );
    assert_eq!(direct_hits.len(), 1);
    let hits = attacker.resolve(Strike::Weapon(step), &mut fury, targets.into_iter());
    assert_eq!(direct_hits[0].1.damage, hits[0].1.damage);
    assert_eq!(direct_hits[0].1.force, hits[0].1.force);
    assert_eq!(
        hits.iter().map(|(name, _)| *name).collect::<Vec<_>>(),
        ["circle", "second row", "third row"]
    );
    assert_eq!(hits[1].1.damage, 35.0);
    assert_eq!(hits[1].1.force, Vec3::new(9.6, 5.0, 0.0));
    assert_eq!(hits[0].1.delay, 0.0);
    assert!(hits[1].1.delay > 0.0 && hits[2].1.delay > hits[1].1.delay);
    assert!(hits.iter().all(|(_, hit)| hit.force.x > 0.0));
    assert_eq!(fury.stacks, 3);

    let jab = Strike::Weapon(get_step(1));
    let ahead = [
        ((), Vec3::NEG_Z * 2.0, 100.0),
        ((), Vec3::NEG_Z * 7.0, 100.0),
    ];
    assert_eq!(attacker.resolve(jab, &mut fury, ahead.into_iter()).len(), 1);
}
