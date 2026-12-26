use game_core::runtime::{
    registry::{ResolvedAttack, DEFAULT_BEHAVIORS},
    Combatant, ScriptRegistry,
};
use std::sync::Arc;

thread_local! {
    static SCRIPTS: Arc<ScriptRegistry> = Arc::new(ScriptRegistry::build_builtin());
}

pub fn run_ability(
    ability: &str,
    source: Combatant,
    targets: Vec<Combatant>,
    roll: f32,
) -> ResolvedAttack {
    SCRIPTS.with(|registry| {
        let behaviors = DEFAULT_BEHAVIORS.iter().map(|id| (*id).into()).collect();
        registry
            .resolve_attack(ability, source, targets, behaviors, roll)
            .unwrap_or_else(|e| {
                spacetimedb::log::warn!("Rune attack failed: {e}");
                ResolvedAttack::default()
            })
    })
}
