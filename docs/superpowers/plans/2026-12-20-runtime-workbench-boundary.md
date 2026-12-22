# Runtime Workbench Boundary Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Keep USF runtime contracts in Core, POC world content in the POC library, and the runtime workbench UI generic over Core snapshots.

**Architecture:** Core owns the backend-neutral Phenomenon identity, runtime host interfaces, state-mutation command, observation context, and snapshot DTOs. The POC implements those contracts and adapts its existing Bevy state into snapshots and validated runtime field edits. The single `usf-runtime-workbench` executable statically selects the POC definition; its UI and session code only consume Core contracts.

**Tech Stack:** Rust workspace, Bevy in POC, egui/eframe in runtime workbench, serde/TOML for authored graph data.

**Spec:** User-approved boundary decisions in the current USF Chatter continuation; `docs/USF-Living-Research-Map.md`.

## Global Constraints

- Keep changes on `main`; preserve the pre-existing untracked `Cargo.lock`.
- Core stays backend-free and owns concepts such as Phenomenon; POC owns concrete Universe content.
- UI and editor concerns remain outside Core and POC.
- Do not claim unsettled identity, lifecycle, or authority research is resolved.
- Do not run broad formatting or tests; compile-check only if the lockfile can be preserved.

## Review Focus

- Snapshot DTOs must not leak Bevy or POC types: enforce with dependency/import inspection.
- POC snapshot adaptation must match its actual live computed fields and actor data: compile-check the POC/workbench integration.
- Runtime stepping and reset must remain usable from the generic UI: compile-check event/action wiring.
- Existing compositor graph callers must still use the Core API: compile-check workspace.

---

### Task 1: Finish Core Runtime Concepts

**Files:** `crates/usf-core/src/phenomenon.rs`, `crates/usf-core/src/runtime.rs`, `crates/usf-core/src/lib.rs`

- [ ] Make Core Phenomenon identity the shared type; keep its minimal identity contract and backend-neutral observation DTOs.
- [ ] Remove or revise fields that mix build provenance into live runtime state unless the generic UI actually consumes them.
- [ ] Keep module exports explicit and compile-check `usf-core`.
- [ ] Keep mutation in `UniverseState::apply(RuntimeCommand)`, with `SetFieldValue` changing an instantiated state entry and never the definition.

### Task 2: Adapt POC Content

**Files:** `crates/content/usf-poc/src/phenomena.rs`, `crates/content/usf-poc/src/gravity.rs`, `crates/content/usf-poc/src/runtime.rs`, new POC adapter module

- [ ] Replace the duplicate POC identity type with Core `PhenomenonId`; retain POC hierarchy labels and permanence policy locally.
- [ ] Implement Core `UniverseDefinition` and `UniverseState` for the POC while keeping Bevy and gravity types private to POC.
- [ ] Project fields, computed gravity samples, phenomena, and scale labels into Core snapshot values.
- [ ] Validate Core field replacement commands against gravity/body invariants, then update both live and reset state.

### Task 3: Make Runtime Workbench Generic

**Files:** `crates/apps/usf-runtime-workbench/src/main.rs`, `app.rs`, `runtime.rs`, `session.rs`, `crates/apps/usf-runtime-workbench/Cargo.toml`

- [ ] Keep one binary named `usf-runtime-workbench`; select the POC definition in its entrypoint.
- [ ] Make session control and UI consume only Core `UniverseDefinition`, `UniverseState`, `RuntimeCommand`, and snapshot types.
- [ ] Present a plain generic overview of scales, fields, phenomena, and computed samples; retain step/reset behavior and edit state through `SetFieldValue`.
- [ ] Confirm UI modules contain no POC or Bevy imports.

### Task 4: Reconcile Architecture Evidence

**Files:** `docs/USF-Living-Research-Map.md`, `docs/USF-Workbench-Direction.md`, workspace manifests as needed

- [ ] Update dependency-boundary claims and implementation evidence to match source.
- [ ] Leave open research questions visibly open.
- [ ] Compile-check affected crates/workspace and inspect final diff/status, including lockfile preservation.
