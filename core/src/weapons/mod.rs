use crate::combat::{Direction, Targets};

mod fists;

pub use fists::{
    COMBO, HIT_FRACTION, IMPACT_SOUND, LUNGE_RANGE, LUNGE_SPEED, LUNGE_STOP, NAME, get_attack,
};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Attack {
    pub name: &'static str,
    /// Multipliers on the attacker's base stats.
    pub damage: f32,
    pub knockback: f32,
    pub targets: Targets,
    pub direction: Direction,
    pub animation: AttackAnimation,
    pub trail: Trail,
    pub trail_duration: f32,
    pub duration: f32,
    /// Fraction of the animation clip where contact occurs.
    pub clip_contact: f32,
    pub reach: f32,
    pub launch: f32,
    pub heavy: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Trail {
    Arc { tilt: f32 },
    Ring,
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
