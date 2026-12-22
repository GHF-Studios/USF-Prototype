# Rust Authored Node Graph Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Build a small compile-time Rust composition graph that the compile-time workbench edits and the gravity POC compiles into its registration path.

**Architecture:** Keep an extensible graph/contract crate outside `usf-core`, with authored Rust implementations identified through a catalogue, typed value ports, and explicit persistent field bindings. Catalogue metadata is editor preflight, not a way to invoke a function by string. POC-owned Rust adapters provide actual call sites; the saved graph selects these adapters, and rustc checks generated calls. The first graph uses adapters around the existing initializer and tick function with one `PointMasses` field.

**Tech Stack:** Rust 2021, existing Cargo workspace, serde/TOML or another already-cached editable format, eframe/egui for the compile-time workbench.

**Spec:** `docs/superpowers/specs/2026-12-20-rust-authored-node-graph-design.md`

## Global Constraints

- Keep work on the existing `main` branch; do not create a feature branch.
- Preserve unrelated local changes, including the untracked `Cargo.lock`.
- Keep runtime workbench and compile-time workbench separate.
- Keep `usf-core` free of editor, graph, and Bevy-facing authoring abstractions.
- Graph nodes identify Rust implementations; gravity is composition, not a built-in node kind.
- Keep persistent field bindings distinct from copied value ports.
- Use normal Rust composition and compilation; do not add a simulation-time graph interpreter.
- Update the Living Research Map as evidence, without claiming research closure.

## Review Focus

- Unknown or duplicate node IDs must produce actionable graph diagnostics: cover in Task 1.
- A value edge with mismatched declared types must be rejected before Rust generation: cover in Task 1.
- A persistent field access without exactly one compatible initializer must be rejected: cover in Task 1.
- Invalid/missing Rust symbols must be reported by the compiled generated code path: cover in Task 2.
- Edits saved from the GUI must affect the graph artifact consumed by the POC: cover in Task 3.

---

### Task 1: Shared graph contracts and validation

**Files:**
- Create: `crates/content/usf-poc-composition/Cargo.toml`
- Create: `crates/content/usf-poc-composition/src/lib.rs`
- Create: `crates/content/usf-poc-composition/src/graph.rs`
- Create: `crates/content/usf-poc-composition/src/catalog.rs`
- Test: crate unit tests in `graph.rs`
- Modify: root `Cargo.toml`

**Produces:** Stable `NodeId`, catalogue-backed Rust unit declarations, `ValuePort`, `FieldBinding`, access modes, and `Graph::validate(&Catalog) -> Result<(), Vec<GraphError>>`. A catalogue declaration identifies and describes an authored unit but does not encode or infer its invocation. A later POC adapter layer supplies actual calls and can wrap functions, methods, or type-backed code.

- [x] Write tests for unknown units, duplicate IDs, type-incompatible value edges, a valid shared field binding, and a field binding with zero or multiple initializers.
- [x] Run the focused contract tests while developing the new API.
- [x] Implement the minimal graph/catalog types and deterministic validation diagnostics, including duplicate and unbound field-port checks.
- [x] Re-run the crate tests and the workspace test suite.
- [ ] Commit only the crate and workspace manifest with a descriptive message.

### Task 2: Gravity graph artifact and POC build composition

**Files:**
- Create: `crates/content/usf-poc/graphs/gravity.toml` (or selected equivalent)
- Create: `crates/content/usf-poc/build.rs`
- Create: `crates/content/usf-poc/src/composition.rs`
- Modify: `crates/content/usf-poc/Cargo.toml`
- Modify: `crates/content/usf-poc/src/definition/gravity.rs`
- Test: graph composition tests in `crates/content/usf-poc`

**Produces:** Authored POC adapters expose real Rust call points around existing domain functions. The POC build loads and validates the graph, writes ordinary Rust calls to selected adapter paths into `OUT_DIR`, and `composition.rs` includes that output. The generated function takes current settings, initial masses, error state, and `DefinitionContext`; it initializes `PointMasses` and binds the tick implementation to the same field. Compiler failure is the final signal if a path or actual Rust signature disagrees with catalogue metadata.

- [x] Add graph-model tests proving the checked-in graph resolves to the current initializer/tick adapters and declares one shared `PointMasses` field.
- [x] Add the graph artifact, build dependency/catalog entries, and build script that emits direct Rust registration calls.
- [x] Replace the handwritten gravity registration with the generated composition call.
- [x] Run `cargo test -p usf-poc --offline` and `cargo test --workspace --offline`.
- [ ] Commit the graph artifact and POC composition wiring.

### Task 3: Compile-time workbench loads and edits the graph

**Files:**
- Modify: `crates/apps/usf-comptime-workbench/Cargo.toml`
- Modify: `crates/apps/usf-comptime-workbench/src/main.rs`
- Create: `crates/apps/usf-comptime-workbench/src/graph_editor.rs`
- Test: editor model tests in `graph_editor.rs`

**Produces:** A concrete editor view with registered Rust units, graph node instances, value ports, persistent field bindings, validation diagnostics, and save/reload behavior for the same graph file used by the POC. Selecting a node shows its Rust symbol/source path; the UI does not claim to type-check Rust.

- [x] Add model tests proving a saved edit changes the graph loaded from disk and validation errors remain visible.
- [x] Implement loading, an ordered Rust-unit composition view, node selection/add/remove/reorder, field-contract display, validation, and save against the shared graph model. Both applications load the same TOML Rust-unit catalogue; adding a new unit still requires authoring Rust and editing that catalogue.
- [ ] Add visual node placement and direct connection/binding editing; the current UI is a composition list and contract view, not yet a free-form node canvas.
- [x] Launch `cargo run -p usf-comptime-workbench --offline` and confirm it reaches the native event loop; visual interaction review remains a future editor pass.
- [ ] Commit the workbench integration.

### Task 4: End-to-end verification and research record

**Files:**
- Modify: `docs/USF-Workbench-Direction.md`
- Modify: `docs/USF-Living-Research-Map.md`
- Modify: `docs/USF-Workbench-Design.md` only if the runtime boundary description needs correction.

- [x] Verify `cargo test --workspace --offline`.
- [x] Launch `cargo run -p usf-poc-workbench --offline` and confirm it reaches the native event loop.
- [ ] Confirm the POC still initializes 35 empty scales plus Scale 0 masses, advances gravity, and reports positions/velocities.
- [x] Run `git diff --check`, inspect all diffs, and restore the unrelated untracked `Cargo.lock` byte-for-byte after Cargo rewrote it during tests.
- [x] Record the prototype evidence and its limits against R02.4, R14, and R24.3.
- [ ] Commit documentation separately.
