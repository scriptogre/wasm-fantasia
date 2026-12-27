# Gameplay plugins

Fury is a Rust WebAssembly component prototype. The game uses its shared Rust implementation directly; it does not load this plugin yet.

## Contract

[wit/world.wit](wit/world.wit) defines `fantasia:mechanics/fury@0.1.0`. `wit-bindgen` generates the Rust interface from it.

- Inputs: stack count, hit flags and elapsed microseconds.
- Outputs: updated state and attack-speed bonus.
- State belongs to the host. The component has no imports or ambient I/O.
- [fury/src/lib.rs](fury/src/lib.rs) adapts the [verified implementation](../core/src/fury.rs). Keep the formula there once.
- [Fury laws](../core/verification/README.md) cover that implementation. They do not prove the adapter, allocator or host.

This interface covers Fury only. Skills, items and enemy definitions still need a common content contract. `probe/` is a test host, without production resource limits or state migration.

## Run

Requires Rust 1.99, Bun, Just and Chromium. Set `CHROMIUM` to its executable if needed.

```sh
rustup target add --toolchain stable wasm32-wasip2 wasm32-unknown-unknown
cd plugins
just benchmark
```

The benchmark checks outputs, expiry and instance replacement before timing. It writes [benchmark-result.json](benchmark-result.json). Setup is timed separately. Each result is the median of nine rotated rounds after warmup.

`just server` builds a SpacetimeDB test module at `target/server-probe.wasm`. Its `verify_component(bytes)` reducer loads a component and checks 17 cases against linked Rust.

The browser JIT path uses [jco](https://component-model.bytecodealliance.org/language-support/building-a-simple-component/javascript.html). The nested path uses `wasm_component_layer` 0.1.18 and Wasmi 0.31.2. Keep `Cargo.lock`: the component adapter requires runtime-layer 0.4.2. Newer Wasmi engines are not measured.
