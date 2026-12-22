# Rust Authored Node Graph — Design

## Intent

The compile-time workbench should let a person arrange real Rust implementations into a kernel composition, then have the POC compile and use that composition. This is an experiment around the gravity POC, not a new graph abstraction in `usf-core`.

## Goals

- A graph node identifies authored Rust code and has a stable graph identity.
- The contract allows functions, associated functions, or type/module-backed implementations. Existing gravity functions are the first adapter.
- Typed value connections and persistent field access are modeled separately.
- The same saved graph is opened by `usf-comptime-workbench` and consumed by the POC build.
- Composition emits ordinary Rust glue. Rust compilation is the final authority for names and signatures; editor checks are useful preflight only.
- Keep Bevy private and keep graph authoring outside `usf-core`.

## Non-goals

- No semantic `Gravity` node or closed list of domain operations.
- No dynamic graph interpreter in the simulation.
- No arbitrary pasted script execution, universal reflection, or generalized `usf-core` kernel API.
- No claim that the first field contract handles multiple mutable fields; the current `DefinitionContext::add_scale_system<K>` seam exposes one field per system.

## Constraints and known behavior

- `initial_masses` and `step_masses` in `crates/content/usf-poc/src/gravity.rs` are ordinary Rust functions.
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

- The saved graph is TOML at `crates/content/usf-poc/graphs/gravity.toml`; both the editor and POC build use that file.
- The Rust-unit declarations are shared through `crates/content/usf-poc/graphs/rust-units.toml`; both the editor and POC build load it.
- The shared `graphs/rust-units.toml` catalogue names real Rust adapter paths and declared ports. A new unit is authored in ordinary Rust and registered there; the current UI does not edit Rust source or catalogue entries itself.
- The GUI edits graph membership, exposes variant-specific ports, and can create, replace, clone, and remove typed value connections. It does not expose identity or ordering as independent semantic edits. The graph artifact remains authoritative; UI display indices must never become persisted port identity.
- Persistent field bindings pass their selected Rust key type to generic adapters, and Rust checks the adapter's actual `FieldKey` bounds. Value connections generate ordinary local variables and ordered adapter arguments; the gravity graph passes its `Vec<PointMass>` through this path during definition construction. Missing/duplicate inputs and dependency cycles are rejected before code generation.
- Catalogue entries can expose named configurations with distinct Rust adapter paths and complete typed signatures. The graph persists its selected configuration; the same resolved signature drives UI ports, validation, ordering, and code generation. Switching configuration does not silently erase connections or persistent-field uses: incompatible endpoints stay visible in the graph data and fail validation until repaired. Socket IDs are stable semantic names within each role; reusing an ID across configurations promises the same conceptual socket even when its type changes. `Option<T>` remains an ordinary required input value type; unconnected fallback sockets require an explicit future policy.
- The compile-time editor now provides a free-position canvas with typed, configuration-driven input/output pins. A separate detail area retains the effective Rust call order, field contracts, connection list, and graph diagnostics. The user’s reference point remains Blender Geometry Nodes / Unity Shader Graph; this is a first canvas slice, not a claim of feature parity.
- Canvas geometry is editor metadata keyed by stable USF node IDs. The saved semantic graph remains the authority for named value edges, field bindings, validation, ordering, and code generation. Canvas pin indices are transient projections.

## Next design questions

- What executable contract should connect a node's typed inputs and outputs to generated Rust while supporting functions, associated functions, and type-backed units?
- How should a user explicitly bind multiple persistent fields with the same value type and domain without merging unrelated state?

## Research tracking

This experiment informs Living Research Map R02.4, R14, and R24.3. It must remain marked as a prototype and must not be recorded as closure of those questions.

## egui crate review — 20 December 2026

The runtime workbench uses `eframe`/`egui` 0.38.1; the compile-time workbench uses 0.36 to match its chosen canvas adapter. Crate selection is an adapter decision: the USF composition graph stays authoritative and no GUI crate owns Rust signatures or persisted port identity.

| Candidate | Observed version / egui line | Assessment |
|---|---|---|
| `egui_node_editor` | 0.11.0 / egui 0.36 | Viable alternative for a custom canvas, but not selected for the first slice. Keep its graph model behind an adapter if reconsidered. |
| `egui-snarl` | 0.12.0 / egui 0.36 | Selected for typed nodes, custom pin UI, variable pin counts, and interactive wires. Map stable named ports to transient pin indices; its graph is not semantic authority. |
| `triq-snarl` | 0.2.0 / egui 0.37 | A community port with extra canvas affordances, but not the upstream crate and still not 0.38. |
| `egui_graphs` | 0.32.0 / egui 0.36 | Relationship-graph visualization around petgraph, not the best semantic fit for typed Rust pins. |
| `egui_dock` | 0.23.0 / egui 0.38 | Compatible with the app; good candidate for future editor panels, not a graph canvas. |
| `egui_tiles` | 0.19.0 / egui 0.38 | Compatible layout alternative when grid-like multi-panel arrangements matter. Defer until docking needs are clear. |
| `egui_plot` | 0.39.0 / egui 0.38 | Compatible candidate for runtime trajectories and time series; it does not sample the USF field itself. |
| `egui-file-dialog` | 0.17.0 / egui 0.38 | Compatible candidate for graph open/save; current single-artifact path does not need it yet. |

The first canvas slice uses `egui-snarl` 0.12.0, with `eframe` 0.36 in the independent compile-time workbench. This keeps the adapter on the egui version it requires and leaves the runtime workbench at 0.38.1. Tests cover legacy graph loading, stable-ID layout roundtrips, finite-position handling, variant-aware projection, and preservation of stale named edges. Snarl's own graph remains a UI projection: connection and disconnection callbacks update the shared composition `Graph`. Keep `egui_node_editor` as a candidate only if later canvas needs exceed the current library; do not adopt both. `egui_dock` and `egui_tiles` remain alternatives for future panel layout rather than default dependencies.
