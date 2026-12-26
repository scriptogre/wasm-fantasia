use crate::*;

mod attack;
mod damage;
pub(crate) mod enemy;
mod feedback;
mod floaters;
mod sound;
pub(crate) mod targeting;
mod vfx;

pub use attack::{VFX_ARC_DEGREES, VFX_RANGE};
// Re-export combat types from the models crate
pub use crate::models::combat::{
    AttackIntent, AttackState, Combatant, DamageDealt, Died, Dying, Enemy, EnemyBehavior,
    GroundPoundImpact, Health, HitLanded, LandingImpact, LiveEnemy, PendingKnockback,
    PlayerCombatant,
};
pub use feedback::*;
pub use floaters::*;

pub fn plugin(app: &mut App) {
    app.add_plugins((
        attack::plugin,
        damage::plugin,
        enemy::plugin,
        feedback::plugin,
        floaters::plugin,
        vfx::plugin,
        targeting::plugin,
        sound::plugin,
    ));
}
