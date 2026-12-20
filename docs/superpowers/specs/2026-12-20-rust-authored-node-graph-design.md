# Rust Authored Node Graph — Design

## Intent

The compile-time workbench should let a person arrange real Rust implementations into a kernel composition, then have the POC compile and use that composition. This is an experiment around the gravity POC, not a new graph abstraction in `usf`.

## Goals

- A graph node identifies authored Rust code and has a stable graph identity.
- The contract allows functions, associated functions, or type/module-backed implementations. Existing gravity functions are the first adapter.
- Typed value connections and persistent field access are modeled separately.
- The same saved graph is opened by `usf-comptime-workbench` and consumed by the POC build.
- Composition emits ordinary Rust glue. Rust compilation is the final authority for names and signatures; editor checks are useful preflight only.
- Keep Bevy private and keep graph authoring outside `usf`.

## Non-goals

- No semantic `Gravity` node or closed list of domain operations.
- No dynamic graph interpreter in the simulation.
- No arbitrary pasted script execution, universal reflection, or generalized `usf` kernel API.
- No claim that the first field contract handles multiple mutable fields; the current `DefinitionContext::add_scale_system<K>` seam exposes one field per system.

## Constraints and known behavior

- `initial_masses` and `step_masses` in `design/usf-poc/src/gravity.rs` are ordinary Rust functions.
- `definition/gravity.rs::register` initializes `Field<PointMasses>` and registers a tick closure that reads and writes that same field.
- `PointMasses` is persistent state. Its use is a typed field binding, not a copied value edge.
- `usf-poc-workbench` is the runtime executable and must not depend on editor state or graph interpretation.
- The user requires the existing `main` branch and preservation of unrelated local changes.

## Approaches considered

1. **Rust-authored graph DSL/source.** Strong compiler authority and no metadata drift, but a visual editor has to parse and rewrite Rust-like source before even the first graph is convenient to edit.
2. **Saved structured graph plus authored-unit catalogue.** Natural for visual editing and stable node identities; declared ports/access support useful preflight, while generated direct Rust calls are still checked by rustc. This requires an explicit catalogue boundary and clear reporting when metadata and code disagree.
3. **Derived graph view over hand-written registration.** Cheapest, but the graph would not be the composition the POC actually uses, which misses the central requirement.

Use approach 2 for the first implementation. Keep the catalogue tied to real Rust symbols and make compiler errors visible as the final check. Do not freeze function as the only unit form.

## Proposed shape

A small composition crate owns graph identity, declared contracts, typed value connections, persistent field bindings, and graph validation. A catalogue entry is an addressable authored Rust unit plus its editor-facing declaration; it does not pretend that a symbol path alone defines invocation. POC-owned Rust adapters provide a concrete callable contract around authored functions, methods, or types. The compile-time workbench edits the graph artifact, and the POC build consumes that artifact and emits normal Rust calls to the selected adapters. Rust compilation checks those actual calls and signatures. Node source remains ordinary Rust owned by the POC/domain code.

The first gravity graph connects an initializer and a tick implementation through one persistent `PointMasses` binding. The authored adapters can call `initial_masses` and `step_masses`; gravity itself is not a node kind. Graph diagnostics identify node IDs and declared ports/access. Compiler diagnostics validate the generated Rust calls and actual types.

## First implementation boundary

- The saved graph is TOML at `design/usf-poc/graphs/gravity.toml`; both the editor and POC build use that file.
- The Rust-unit declarations are shared through `design/usf-poc/graphs/rust-units.toml`; both the editor and POC build load it.
- The shared `graphs/rust-units.toml` catalogue names real Rust adapter paths and declared ports. A new unit is authored in ordinary Rust and registered there; the current UI does not edit Rust source or catalogue entries itself.
- The GUI currently edits node identity/order and membership. It shows field declarations, but does not let the user connect arbitrary value edges or select among ambiguous field bindings.
- The build emits adapter calls in graph order. `PointMasses` metadata is preflight only; the Rust adapters perform actual state access. Declared value edges are also preflight only and do not emit arguments or data-flow statements.
- The first UI is an ordered composition and contract view, not a free-form node canvas. These limits are visible in the editor and recorded in `docs/USF-Workbench-Direction.md`.

## Next design questions

- What executable contract should connect a node's typed inputs and outputs to generated Rust while supporting functions, associated functions, and type-backed units?
- How should a user explicitly bind multiple persistent fields with the same value type and domain without merging unrelated state?

## Research tracking

This experiment informs Living Research Map R02.4, R14, and R24.3. It must remain marked as a prototype and must not be recorded as closure of those questions.
