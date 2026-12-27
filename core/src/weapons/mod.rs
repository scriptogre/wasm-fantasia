use crate::combat::{AttackArea, Hit};
use std::time::Duration;

mod fists;

pub use fists::{COMBO, IMPACT_SOUND, LUNGE_RANGE, LUNGE_SPEED, LUNGE_STOP, NAME, get_attack};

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
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum AttackVisual {
    Crescent { tilt: f32 },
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

// TODO: Spear launches one enemy straight ahead.
// TODO: Pull gathers enemies. Dash crosses the pack without resetting the combo.
// TODO: Launched enemies hurt both bodies on collision. Domino passes the launch on.
// TODO: Rebound sends the first enemy back to the attacker.
// TODO: Try all eight combos: (Fists or Spear) + (Pull or Dash) + (Domino or Rebound).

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
