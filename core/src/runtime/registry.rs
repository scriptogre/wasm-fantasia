use super::{Combatant, Hit, Intent};
use crate::fury::{self, Fury};
use std::{collections::HashMap, sync::Arc};

#[derive(Default)]
pub struct ResolvedAttack {
    pub hits: HashMap<u64, Hit>,
    pub fury: Option<Fury>,
    pub stats: Vec<(String, f32)>,
}

use super::ScriptEngine;

/// A collection of named behavior scripts that can be looked up by `fire_hook`.
pub struct ScriptRegistry {
    scripts: HashMap<String, ScriptEngine>,
}

impl ScriptRegistry {
    pub fn new() -> Self {
        Self {
            scripts: HashMap::new(),
        }
    }

    /// Compile and register a behavior script under the given name.
    pub fn register(&mut self, name: String, source: &str) -> Result<(), rune::support::Error> {
        let engine = ScriptEngine::new(source)?;
        self.scripts.insert(name, engine);
        Ok(())
    }

    /// Look up a compiled script by name.
    pub fn get(&self, name: &str) -> Option<&ScriptEngine> {
        self.scripts.get(name)
    }
}

impl Default for ScriptRegistry {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn starting_loadout_has_executable_hooks() {
        let registry = ScriptRegistry::build_builtin();
        for id in DEFAULT_ABILITIES {
            assert!(registry.get(id).unwrap().has_function("on_ability_start"));
        }
        for id in DEFAULT_BEHAVIORS {
            let engine = registry.get(id).unwrap();
            assert!(engine.has_function("on_pre_hit") || engine.has_function("on_hit"));
        }
    }

    #[test]
    fn finisher_hits_behind_and_slam_spends_fury() {
        let registry = Arc::new(ScriptRegistry::build_builtin());
        let source = Combatant {
            id: 1,
            dir_z: -1.0,
            attack_damage: 25.0,
            attack_range: 4.0,
            attack_arc: 180.0,
            fury_stacks: crate::combat::SLAM_FURY,
            ..Default::default()
        };
        let behind = Combatant { id: 2, pos_z: 2.0, health: 500.0, ..Default::default() };
        let resolve = |ability| {
            registry
                .resolve_attack(
                    ability,
                    source.clone(),
                    vec![behind.clone()],
                    vec!["stacking".into()],
                    1.0,
                )
                .unwrap()
        };
        assert!(resolve("melee_attack").hits.is_empty());
        assert_eq!(resolve("finisher").hits[&2].damage, 50.0);
        let slam = resolve("ground_pound");
        assert_eq!(slam.hits[&2].damage, 200.0);
        assert_eq!(slam.fury, Some(Fury::default()));
    }

    #[test]
    fn crit_without_feedback_still_counts() {
        let registry = Arc::new(ScriptRegistry::build_builtin());
        let source = Combatant {
            id: 1,
            attack_damage: 10.0,
            attack_range: 4.0,
            crit_chance: 1.0,
            crit_multiplier: 2.0,
            ..Default::default()
        };
        let target = Combatant {
            id: 2,
            health: 100.0,
            pos_z: 1.0,
            ..Default::default()
        };
        let result = registry
            .resolve_attack("finisher", source, vec![target], vec!["crit".into()], 0.1)
            .unwrap();
        assert!(result.hits[&2].is_crit);
        assert_eq!(result.hits[&2].damage, 40.0);
    }

    #[test]
    fn particles_cannot_turn_damage_into_a_crit() {
        let mut registry = ScriptRegistry::new();
        registry
            .register(
                "spark".into(),
                r#"
            use gameplay::*;
            pub fn on_ability_start(source) {
                apply_damage(source, 1.0);
                vfx("crit_particles", source);
            }
        "#,
            )
            .unwrap();
        let source = Combatant {
            id: 1,
            health: 2.0,
            ..Default::default()
        };
        let result = Arc::new(registry)
            .resolve_attack("spark", source, vec![], vec![], 0.0)
            .unwrap();
        assert!(!result.hits[&1].is_crit);
    }

    #[test]
    fn register_and_get() {
        let mut registry = ScriptRegistry::new();
        registry
            .register("test".to_string(), "pub fn on_hit() { 42 }")
            .expect("should compile");
        assert!(registry.get("test").is_some());
        assert!(registry.get("missing").is_none());
    }
}

/// Presentation metadata for the same scripts registered by both game hosts.
pub struct ScriptDefinition {
    pub id: &'static str,
    pub title: &'static str,
    pub icon: &'static str,
    pub description: &'static str,
    pub source: &'static str,
}

pub const DEFAULT_ABILITIES: &[&str] = &["melee_attack", "finisher", "ground_pound"];
pub const DEFAULT_BEHAVIORS: &[&str] = &["crit", "stacking"];

pub const BUILTIN_SCRIPTS: &[ScriptDefinition] = &[
    ScriptDefinition {
        id: "melee_attack",
        title: "Melee",
        icon: "melee",
        description: "Dash to the nearest enemy and strike. Hold Attack to keep striking.",
        source: include_str!("../../runes/abilities/melee_attack.rune"),
    },
    ScriptDefinition {
        id: "finisher",
        title: "Finisher",
        icon: "impact",
        description: "Every third strike hits all enemies around you for double damage.",
        source: include_str!("../../runes/abilities/finisher.rune"),
    },
    ScriptDefinition {
        id: "ground_pound",
        title: "Slam",
        icon: "slam",
        description: "At 10 Fury, Jump becomes Slam. Leap up, crash down and spend all Fury.",
        source: include_str!("../../runes/abilities/ground_pound.rune"),
    },
    ScriptDefinition {
        id: "crit",
        title: "Critical hit",
        icon: "crit",
        description: "A chance to multiply a strike's damage and knockback before it lands.",
        source: include_str!("../../runes/behaviors/crit.rune"),
    },
    ScriptDefinition {
        id: "stacking",
        title: "Fury",
        icon: "fury",
        description: "Landed hits build a short-lived attack speed bonus. Keep hitting to sustain it.",
        source: include_str!("../../runes/behaviors/stacking.rune"),
    },
    ScriptDefinition {
        id: "feedback",
        title: "Hit feedback",
        icon: "impact",
        description: "Sound and visual feedback for a landed hit.",
        source: include_str!("../../runes/behaviors/feedback.rune"),
    },
];

impl ScriptRegistry {
    /// Prediction and server authority interpret the same Rune output.
    pub fn resolve_attack(
        self: &Arc<Self>,
        ability: &str,
        source: Combatant,
        targets: Vec<Combatant>,
        behaviors: Vec<String>,
        roll: f32,
    ) -> Result<ResolvedAttack, String> {
        let engine = self
            .get(ability)
            .ok_or_else(|| format!("Unknown ability: {ability}"))?;
        let owner = source.id;
        let mut stacks = source.fury_stacks;
        let (intents, _) = engine
            .call_ability_with_behaviors(
                "on_ability_start",
                source,
                targets,
                roll,
                self.clone(),
                behaviors,
            )
            .map_err(|e| format!("{ability}: {e}"))?;

        let mut result = ResolvedAttack::default();
        for intent in intents {
            match intent {
                Intent::DamageDealt {
                    target_id,
                    amount,
                    is_crit,
                } => {
                    let hit = result.hits.entry(target_id).or_default();
                    hit.damage += amount;
                    hit.is_crit |= is_crit;
                }
                Intent::KnockbackApplied { target_id, force } => {
                    result.hits.entry(target_id).or_default().knockback += force;
                }
                Intent::FuryHit { entity_id, is_crit } if entity_id == owner => {
                    let next = fury::on_hit(stacks, is_crit);
                    stacks = next.stacks;
                    result.fury = Some(next);
                }
                Intent::FurySpent { entity_id } if entity_id == owner => {
                    stacks = 0;
                    result.fury = Some(Fury::default());
                }
                Intent::StatSet { stat, value, .. } => result.stats.push((stat, value)),
                _ => {}
            }
        }
        Ok(result)
    }

    pub fn build_builtin() -> Self {
        let mut registry = Self::new();
        for script in BUILTIN_SCRIPTS {
            registry
                .register(script.id.into(), script.source)
                .expect("built-in script compiles");
        }
        registry
    }
}
