# Configurable Rust Node Ports Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Make the compile-time graph resolve node configuration into real typed ports and Rust calls, while giving the editor a direct way to understand and repair connections.

**Architecture:** Each graph node stores explicit configuration selecting one Rust-authored implementation variant. The shared catalogue resolves that configuration into the exact visible/active input, output, and field ports plus a Rust path. Validation, editor display, ordering, and code generation consume this resolved schema. The compiler remains authoritative for Rust types.

**Tech Stack:** Rust, serde/TOML, egui/eframe, existing Rust compiler build script.

**Spec:** `docs/USF-Workbench-Direction.md` and `docs/superpowers/specs/2026-12-20-rust-authored-node-graph-design.md`

## Global Constraints

- Keep `usf-comptime-workbench` separate from the runtime workbench and USF core.
- Graph nodes compose authored Rust implementations into ordinary Rust; the simulation does not interpret the graph.
- Node configuration controls the effective ports used by graph validation, display, and Rust composition.
- Port types can differ between configurations; a Rust compile remains the final type check.
- Persistent field bindings stay distinct from value connections.
- Keep work on `main`; preserve unrelated local changes and the pre-existing untracked `Cargo.lock` exactly.

## Review Focus

- Configuration selects an absent/unknown implementation: reject it before generation; test unknown variant.
- Configuration changes after wires exist: reject stale input/output/field connections explicitly; test stale source and target ports.
- Optional input is absent: represent optionality in the selected Rust adapter contract, and emit the exact configured invocation; test disabled and enabled forms.
- Inputs of different types or multiple outputs are wired: validate by selected schema and preserve port order; test a variant swap that changes a port type.
- Graph node IDs or display order differ from codegen order: preserve deterministic dependency order and display it; test authored order scrambled relative to dependencies.

---

### Task 1: Finish and commit the value-flow slice

**Files:** `crates/content/usf-poc-composition/src/{graph.rs,codegen.rs,lib.rs}`, `crates/content/usf-poc/build.rs`, graph TOML, POC adapters, compile-time editor, direction docs.

- [ ] Correct editor composition order to show effective topological order.
- [ ] Replace the stale data-flow hint and expose an actionable connection repair path.
- [ ] Add a scrambled-authored-order regression covering dependency ordering and generation.
- [ ] Resolve Rust-token trust explicitly: catalogue and saved graph are trusted developer-authored build inputs; document this boundary. Do not claim arbitrary Rust text is sandboxed.
- [ ] Run focused and workspace tests using the repository’s available toolchains; preserve `Cargo.lock` byte-for-byte.
- [ ] Review the diff and commit only this slice.

### Task 2: Resolve configured node variants into effective Rust schemas

**Files:** composition `catalog.rs`, `graph.rs`, TOML schemas, POC graph/catalogue, tests, research/direction docs.

- [ ] Add serializable node configuration that selects an authored variant with a backwards-compatible default for existing nodes.
- [ ] Add Rust-unit variants with their own Rust call path and ordered value input/output/field declarations. Each variant is a real callable Rust implementation, not a graph interpreter opcode.
- [ ] Resolve `Node + RustUnit` into one effective schema used by validation, dependency ordering, call construction, and the editor.
- [ ] Reject unknown variants, duplicate effective ports, stale edges, and stale field uses with specific graph errors.
- [ ] Add tests proving configuration changes exposed ports and Rust types, unavailable ports are rejected, and output/input order is stable.
- [ ] Compile at least one concrete POC variant path through the build script.

### Task 3: Make configured ports legible and editable in the workbench

**Files:** `crates/apps/usf-comptime-workbench/src/graph_editor.rs`, focused editor tests, docs.

- [ ] Show each node’s selected configuration and only its effective ports, with type labels and connection state.
- [ ] Provide controls to change configuration and connect/disconnect a selected compatible output/input; refresh the displayed schema immediately.
- [ ] Surface stale or ambiguous connections as actionable validation feedback; never silently prune a user’s wire.
- [ ] Add UI-state tests for variant change, connect/disconnect, and a type mismatch.
- [ ] Run focused and workspace tests; review and commit this slice.

### Task 4: Review against the Geometry Nodes / Shader Graph direction

- [ ] Inspect the resulting workbench against the user’s direction: Rust-authored units, typed visible sockets, configuration-driven socket changes, saved graph composition, compile-checked output.
- [ ] Update the Living Research Map and direction checkpoint with only demonstrated behavior and remaining open work.
- [ ] Run final review of all uncommitted changes and verify `Cargo.lock` matches its preserved hash.
