# Minimal USF Core Boundary Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Keep `usf-core` as a small backend-free typed field primitive while moving runtime execution, scale policy, and Bevy integration into `usf-poc`.

**Architecture:** `usf-core` contains `FieldKey { type Address: Ord; type Value; }` and `Field<K>` only. The POC owns `SpatialScale`, the Bevy `App`, schedules, resource wrappers, graph adapter, and the two-mass definition. The Living Research Map keeps B01–B08 as whole-system research scenarios and separately states what the core itself currently guarantees.

**Tech Stack:** Rust nightly (Vapor toolchain), Cargo workspace, Bevy 0.20 in `usf-poc`, existing Rust-authored graph build pipeline.

**Spec:** `docs/USF-Stage-1-Proposal.md` and `docs/USF-Living-Research-Map.md`; revised in Task 1 to separate POC scenarios from core guarantees.

## Global Constraints

- Work on existing `main`; preserve the untracked `Cargo.lock` exactly.
- Keep `usf-core` free of Bevy dependencies and runtime/scheduler concepts.
- Preserve graph-composed two-mass behavior, stepping, and the configured Scale 0–35 range.
- Do not claim that POC behavior proves reusable USF runtime semantics.
- Preserve field value generality; only addresses need `Ord` for `BTreeMap` storage.

## Review Focus

- Graph-generated initialization/update must retain a typed field path after the core runtime is removed; test the generated graph through the POC session.
- POC Bevy resource bounds must be local to its adapter; test that ordinary `usf_core::Field` has no Bevy dependency and accepts non-ordered values.
- Reverse scale update order must remain deliberate and observable; test scale traversal and that only Scale 0 contains point masses.
- Same-seed behavior must not be overstated; preserve current seed metadata behavior without asserting generated differences.
- Graph TOML `PerScale` labels must not accidentally imply a USF core domain contract; update their documentation or vocabulary and test graph parsing/building.

---

### Task 1: Correct the research and architecture boundary

**Files:**
- Modify: `docs/USF-Stage-1-Proposal.md`
- Modify: `docs/USF-Living-Research-Map.md`
- Modify: `docs/USF-Pseudo-Architecture.md`
- Modify: `docs/USF-Workbench-Direction.md` only where it attributes runtime ownership to `usf-core`

**Interfaces:**
- Preserve B01–B08 as research scenarios.
- State that POC evidence and core guarantees are separate.
- Split B08 into whole-system/backend experiments and a core portability check for the actual small API.
- Promote an abstraction only with concrete reuse evidence and a stable contract smaller/clearer than POC-local implementations.

- [x] Revise Stage 1 scope and success wording without deleting historical rationale or marking research IDs closed.
- [x] At the initial docs pass, describe the target boundary as proposed while the pre-migration implementation was still current.
- [x] Review all references to `usf_core::Universe`, core `SpatialScale`, and core Bevy ownership for stale claims.

### Task 2: Specify and test the backend-free field primitive

**Files:**
- Modify: `crates/usf-core/src/field.rs`
- Modify: `crates/usf-core/src/lib.rs`
- Remove: `crates/usf-core/src/domain.rs`
- Remove: `crates/usf-core/src/scale.rs`
- Remove: `crates/usf-core/src/runtime.rs`
- Modify: `crates/usf-core/Cargo.toml`

**Interfaces:**
- `FieldKey { type Address: Ord; type Value; }`
- `Field<K: FieldKey>` stores `BTreeMap<K::Address, K::Value>` and exposes `Default`, `read(&K::Address) -> Option<&K::Value>`, and `write(K::Address, K::Value)`.
- No Bevy or thread-safety bounds in the portable primitive.

- [x] Add field tests for missing reads, replacement writes, ordered address independence, and a value type that does not implement `Ord` or `PartialOrd`.
- [x] Run the focused `usf-core` tests and confirm the test module imports no Bevy types.
- [x] Remove Bevy dependencies and the obsolete runtime/domain/scale modules.

### Task 3: Move runtime and scale ownership into the POC

**Files:**
- Create: `crates/content/usf-poc/src/runtime.rs`
- Modify: `crates/content/usf-poc/Cargo.toml`
- Modify: `crates/content/usf-poc/src/lib.rs`
- Modify: `crates/content/usf-poc/src/gravity.rs`
- Modify: `crates/content/usf-poc/src/composition.rs`
- Modify: `crates/content/usf-poc/src/definition.rs`
- Modify: `crates/content/usf-poc/src/definition/gravity.rs`
- Modify: `crates/content/usf-poc/src/definition/tests.rs`
- Modify: `crates/content/usf-poc/src/workbench/session.rs`
- Modify: `crates/content/usf-poc-workbench/src/app.rs`
- Modify: `crates/content/usf-poc-workbench/Cargo.toml`
- Modify: `crates/content/usf-poc-composition/src/{catalog.rs,graph.rs,lib.rs}` and `crates/content/usf-poc/graphs/{gravity.toml,rust-units.toml}`
- Modify: `crates/apps/usf-comptime-workbench/src/graph_editor.rs`

**Interfaces:**
- POC-local `SpatialScale` retains the current `new(i32)` and `index()` behavior.
- POC-local `FieldResource<K>(Field<K>)` is the Bevy `Resource` adapter.
- POC-local `DefinitionContext` retains the generated graph adapter calls for registering typed fields and scale-local systems.
- POC-local `Universe` retains create/update/read/write/scale-range operations used by `WorkbenchSession`.
- `PointMasses::Address = SpatialScale`.
- Compile-time graph field metadata calls the address property `address_type` and uses `SpatialScale`, not the removed core domain label `PerScale`.

- [x] Add POC runtime tests for reverse scale traversal and one host update invoking the registered scale systems.
- [x] Move Bevy dependencies from `usf-core` to `usf-poc`; adapt fields through `FieldResource<K>`.
- [x] Preserve the generated graph’s initialization and update path and update all scale imports.
- [x] Rename graph field metadata from domain to address type throughout its catalog, validation, editor, and TOML definitions; preserve value-wire typing and graph semantics.
- [x] Keep existing gravity, session, graph, reset, edit, hierarchy, and scale-zero-only tests.
- [x] Run focused `usf-poc` tests; then run the default runtime workbench to confirm it still starts and steps.

### Task 4: Verify, review, and commit the boundary change

**Files:** current-state sections in `docs/USF-Stage-1-Proposal.md`, `docs/USF-Living-Research-Map.md`, `docs/USF-Pseudo-Architecture.md`, and `docs/USF-Workbench-Direction.md`; this plan and the SDD ledger.

- [x] Update current-state docs from “pending migration” to implemented, preserving the historical `6719e14` record and open scenario status.
- [x] Check `cargo tree -p usf` and confirm Bevy is absent; use the recorded final Task 3 GUI evidence and fresh workspace suite.
- [x] Recheck the Cargo.lock baseline hash and ensure it remains untracked and unstaged.
- [x] Ask an independent reviewer to inspect the complete diff for core creep, graph behavior loss, and stale research claims; address concrete findings.
- [x] Commit coherent changes on `main` with descriptive messages; do not stage unrelated files.
