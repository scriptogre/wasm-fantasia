mod fists;

pub use fists::{COMBO, IMPACT_SOUND, LUNGE_RANGE, LUNGE_SPEED, LUNGE_STOP, NAME, get_attack};

// TODO: Spear launches one enemy straight ahead.
// TODO: Pull gathers enemies. Dash crosses the pack without resetting the combo.
// TODO: Launched enemies hurt both bodies on collision. Domino passes the launch on.
// TODO: Rebound sends the first enemy back to the attacker.
// TODO: Try all eight combos: (Fists or Spear) + (Pull or Dash) + (Domino or Rebound).
