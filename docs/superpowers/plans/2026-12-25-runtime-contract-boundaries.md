# Runtime Contract Boundaries Implementation Plan

> **For agentic workers:** Implement natively in this session. Keep work on `main`, preserve existing uncommitted changes, and do not add tests.

**Goal:** Remove the redundant runtime API crate by placing each runtime contract with its actual owner.

**Architecture:** Core defines backend-neutral Universe lifecycle; the existing Bevy host defines runtime interaction; the workbench UI is a dedicated eframe library; the app composes POC state and UI.

**Tech Stack:** Rust, Bevy ECS/App, eframe already used by the workspace.

**Spec:** `docs/superpowers/specs/2026-12-25-runtime-contract-boundaries-design.md`

## Global Constraints

- Do not put observation, sampling, or mutation DTOs in Core.
- Do not put gravity/orbit behavior in the host or UI.
- Do not make the POC depend on the workbench UI crate.
- Preserve existing staged and unstaged work; do not stage or commit.
- Do not add or run automated tests. Run focused `cargo check`, scoped `rustfmt`, and `git diff --check`.

## Review Focus

- The associated state type stays usable through the workbench's host interaction boundary.
- Reset and step preserve current POC behavior and error display.
- The POC's spatial scale setup remains explicit after removing it from the generic definition trait.
- The UI crate receives every eframe dependency and the app no longer owns UI modules.
- The API crate is removed from workspace and lockfile without deleting other changes.

---

### Task 1: Establish Core Universe lifecycle contracts

**Files:**
- Create: `crates/usf-core/src/universe.rs`
- Modify: `crates/usf-core/src/lib.rs`
- Modify: `crates/usf-poc/src/runtime/gravity_poc.rs`
- Modify: `crates/usf-poc/usf-content/universes/POC.universe.rs` only if required by scale ownership

**Interfaces:**
- `UniverseDefinition` has an associated `State: UniverseState`, returns `DefinitionInventory`, and instantiates from a seed.
- `UniverseState` exposes `step` and `reset` with an associated error type.
- No spatial traversal, observation, sampling, or commands appear in these contracts.

- [x] Add the two Core lifecycle traits with a backend-independent associated state error.
- [x] Implement the definition and lifecycle traits for the POC state; keep scale traversal inside POC composition.
- [x] Confirm the POC's existing inventory is returned through Core's `DefinitionInventory`.

### Task 2: Move runtime interaction to the Bevy host

**Files:**
- Create: `crates/usf-bevy-host/src/runtime_interface.rs`
- Modify: `crates/usf-bevy-host/src/lib.rs`
- Modify: POC runtime modules currently importing `usf_runtime_api`

**Interfaces:**
- The host module owns observation context/snapshots, inspectable values, runtime commands, runtime errors, and a `RuntimeAccess` trait extending Core lifecycle.
- The POC implements `RuntimeAccess`; the UI crate accepts the concrete state through that host-interaction bound and erases it internally.
- No DTO or trait requires eframe, UI crate types, or gravity-specific host code.

- [x] Move existing runtime exchange declarations into the host module with minimal semantic change.
- [x] Split POC's current combined `UniverseState` implementation into Core lifecycle and host `RuntimeAccess` implementations.
- [x] Update UI and POC imports to the host module/Core contracts; remove the app-local protocol re-export.

### Task 3: Extract the workbench UI crate

**Files:**
- Create: `crates/usf-runtime-workbench-ui/Cargo.toml`
- Move: `crates/usf-runtime-workbench/src/ui/**` to the UI crate
- Modify: workspace manifest and both workbench manifests
- Modify: `crates/usf-runtime-workbench/src/main.rs`
- Remove: app `src/lib.rs` and UI source copies after the move

- [x] Move all eframe UI modules as one library crate, preserving their internal organization.
- [x] Keep `usf-runtime-workbench` as the POC composition/startup package.
- [x] Ensure only the UI crate depends on eframe and the host; the app depends on Core, POC, and UI.

### Task 4: Remove obsolete crate references and reconcile docs

**Files:**
- Remove: `crates/usf-runtime-api/**`
- Modify: root `Cargo.toml` and `Cargo.lock`
- Modify: Core, POC, host invariant docs
- Modify: `docs/USF-Living-Research-Map.md`
- Modify: `docs/USF-Changeset-Checklist-Review.md`
- Modify: existing boundary design and plan notes where their ownership model changed

- [x] Remove all workspace/dependency/import references to `usf-runtime-api`.
- [x] Correct stale Core invariants that currently assign runtime exchange to the app.
- [x] Record the lifecycle/host/UI ownership split and update checklist evidence only for demonstrated requirements.

### Task 5: Validate the boundary move

- [x] Format changed Rust files only.
- [x] Run `cargo check --locked --workspace --offline` after the final documentation edits (passed; build output used `/tmp/usf-prototype-target` because the repository target directory is read-only).
- [x] Run `git diff --check` and inspect status/diff to confirm no unrelated staged or unstaged work was staged, overwritten, or deleted. Existing staged and unstaged work was preserved; nothing was staged or committed.
- [x] Report any runtime validation gap separately from compilation: the app was not launched for visual/runtime inspection in this pass.
