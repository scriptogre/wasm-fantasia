use crate::combat::{Crash, Direction, HitFeedback, Targets};

mod fists;

pub use fists::{COMBO, IMPACT_SOUND, LUNGE_RANGE, LUNGE_SPEED, LUNGE_STOP, NAME, get_attack};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Attack {
    pub name: &'static str,
    /// Multipliers on the attacker's base stats.
    pub damage: f32,
    pub knockback: f32,
    pub targets: Targets,
    pub direction: Direction,
    pub animation: AttackAnimation,
    pub motion: Motion,
    pub trail: Trail,
    pub trail_duration: f32,
    pub duration: f32,
    /// Fraction of the duration before the hit lands.
    pub windup: f32,
    /// Fraction of the animation clip where contact occurs.
    pub clip_contact: f32,
    pub reach: f32,
    pub launch: f32,
    /// Launched enemies hit whoever stands behind them.
    pub crash: Option<Crash>,
    pub feedback: HitFeedback,
}

/// How the body moves through a strike, on top of its animation clip.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Motion {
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
pub enum Trail {
    /// A crescent. `side` is -1 to sweep from the left, or 1 from the right.
    Arc { tilt: f32, side: f32 },
    /// A blast in every direction.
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
// TODO: Make Domino a choice. Today only the Fists finisher passes its launch on.
// TODO: Rebound sends the first enemy back to the attacker.
// TODO: Try all eight combos: (Fists or Spear) + (Pull or Dash) + (Domino or Rebound).
