use crate::combat::{Direction, Targets};

mod fists;
mod spear;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum Weapon {
    #[default]
    Fists = 0,
    Spear = 1,
}

impl Weapon {
    pub fn from_id(id: u8) -> Option<Self> {
        match id {
            0 => Some(Self::Fists),
            1 => Some(Self::Spear),
            _ => None,
        }
    }

    pub fn get_attack(self, sequence: u32) -> Attack {
        match self {
            Self::Fists => fists::get_attack(sequence),
            Self::Spear => spear::get_attack(sequence),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Attack {
    pub ability: &'static str,
    pub targets: Targets,
    pub direction: Direction,
    pub animation: AttackAnimation,
    pub trail: Trail,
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
    Thrust,
}

/// Multiplayer clip IDs. Zero means no attack.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum AttackAnimation {
    PunchJab = 1,
    PunchCross = 2,
    MeleeHook = 3,
}

// TODO: Pull gathers enemies. Dash crosses the pack without resetting the combo.
// TODO: Launched enemies hurt both bodies on collision. Domino passes the launch on.
// TODO: Rebound sends the first enemy back to the attacker.
// TODO: Try all eight combos: (Fists or Spear) + (Pull or Dash) + (Domino or Rebound).
