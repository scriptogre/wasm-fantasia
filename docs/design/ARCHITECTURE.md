# Architecture

## Weapons

Each weapon owns one Rust file in [core/src/weapons](../../core/src/weapons/).

## Multiplayer model

SpacetimeDB is the authority for all game modes. Singleplayer = local SpacetimeDB instance. The shared `core/` crate contains pure logic (combat resolution, rules, RNG) with no Bevy or IO dependencies.
