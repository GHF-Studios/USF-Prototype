# USF Runtime Workbench v2 Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Make the runtime workbench an independent UI package that can inspect a live USF demo, its typed fields, and its Phenomenon hierarchy.

**Architecture:** Keep `usf-core` as the simulation-facing crate. Put the runtime UI and a narrow host interface in a separate package; let `usf-poc` provide the gravity backend and demo-specific presentation data. Add stable identities for the two demo Phenomena and expose gravity as an explicitly sampled vector field view, keeping UI state separate from Universe State.

**Tech Stack:** Rust 1.97, Bevy App/ECS 0.20, eframe/egui 0.38.

**Spec:** `docs/USF-Workbench-Direction.md`

## Global Constraints

- `usf-core` owns simulation-facing concepts and execution, not desktop UI, editor layout, or generic presentation metadata.
- The runtime workbench is a separate application and does not import the node editor, graph authoring schema, or compiler.
- Field storage does not require `PartialOrd` or `Ord`.
- Fields, Semantic State, and Phenomena remain distinct. Phenomenon hierarchy nodes describe identifiable world actors; kernel graph nodes describe authored computation.
- Universe Definition is authored rules/composition. Universe State is the live evolving instance created from a particular Definition and seed. UI viewpoint and selection are workbench-local.
- Concepts without a runtime representation remain clearly marked as absent.
- Keep `Cargo.lock` and unrelated working-tree state untouched.

## Review Focus

- Editing one Phenomenon updates exactly its underlying point-mass state and survives Reset as the authored initial state. Test this in the POC session.
- A field with no ordering capability remains inspectable. Test display on the current floating-point point-mass values.
- Vector-field sampling near a source remains finite under softening and reports its 3D vector. Test a known location and coincident-source case.
- Runtime UI view changes do not mutate Universe State. Test a viewpoint change against unchanged field and Phenomenon snapshots.
- Runtime UI package has no dependency on `usf-poc`, node graph schema, or compiler. Verify dependency graph with `cargo tree`.

---

### Task 1: Extract the runtime workbench UI package

**Files:**
- Create: `crates/apps/usf-runtime-workbench/Cargo.toml`
- Create: `crates/apps/usf-runtime-workbench/src/lib.rs`
- Create: `crates/apps/usf-runtime-workbench/src/app.rs`
- Create: `crates/content/usf-poc-workbench/Cargo.toml`
- Create: `crates/content/usf-poc-workbench/src/main.rs`
- Create: `crates/content/usf-poc/src/lib.rs`
- Modify: `Cargo.toml`
- Modify: `crates/content/usf-poc/Cargo.toml`
- Modify: `crates/content/usf-poc/src/workbench/mod.rs`
- Remove: `crates/content/usf-poc/src/main.rs`
- Move UI shell code from `crates/content/usf-poc/src/workbench/ui.rs` into `crates/apps/usf-runtime-workbench/src/app.rs`

**Interfaces:**
- `usf_runtime_workbench::WorkbenchBackend` provides a read-only `snapshot()` and explicit `apply(WorkbenchCommand)` for Step, Reset, and demo inspection actions.
- `WorkbenchSnapshot` contains the current universe summary, field descriptions/values, phenomenon tree, and optional sampled field data. It has no Bevy types.
- `WorkbenchApp::new(backend: impl WorkbenchBackend)` owns the backend and renders the shared runtime shell.
- `usf-poc` becomes a library that implements the backend; `usf-poc-workbench` is the POC launcher. The runtime UI package has no dependency on either package or on `usf-core`.

- [x] Add a compile-time boundary check that the runtime UI package can build without `usf-poc` or `usf-core`.
- [x] Extract the reusable window shell and controls; keep gravity-specific radar/inspector code in the POC adapter and keep the POC runnable through its launcher.
- [x] Run `cargo check -p usf-runtime-workbench -p usf-poc -p usf-poc-workbench` and confirm the default app target remains the POC runtime workbench.

### Task 2: Give the two point masses stable Phenomenon identity and hierarchy

**Files:**
- Create: `crates/content/usf-poc/src/phenomena.rs`
- Modify: `crates/content/usf-poc/src/lib.rs`
- Modify: `crates/content/usf-poc/src/workbench/session.rs`
- Modify: `crates/apps/usf-runtime-workbench/src/app.rs`

**Interfaces:**
- `PhenomenonId` is a stable demo ID, distinct from Bevy entity IDs and from any array index used by the gravity calculation.
- A phenomenon snapshot has `id`, display name, kind, and optional `parent_id`; the runtime UI renders the supplied parent/child relation without inventing one from scale relationships.
- The two mass records are exposed as sibling children of the Universe root and resolve their changing quantitative state from the existing typed gravity field.

- [x] Add a session test that both IDs persist across updates and Reset, while positions/velocities evolve.
- [x] Expose the two Phenomena and their current field-backed values through the POC backend snapshot.
- [x] Render the supplied hierarchy separately from the field view and preserve selection between simulation updates.
- [x] Run the focused POC and workbench package tests.

### Task 3: Expose and visualize the gravity vector field

**Files:**
- Modify: `crates/content/usf-poc/src/gravity.rs`
- Modify: `crates/content/usf-poc-workbench/src/app.rs`
- Modify: `crates/content/usf-poc/src/workbench/session.rs`
- Modify: `crates/apps/usf-runtime-workbench/src/app.rs`

**Interfaces:**
- The gravity model exposes `GravitationalField::sample(position)`, shared by simulation and the workbench adapter.
- `GravitationalField` computes a continuous spatial vector field from the current `PointMasses`; presentation data records its sample coordinates and vectors without relying on ordering of vector values or storing a spatial grid.
- The runtime view renders sampled arrows in the selected x/y slice and shows the exact sampled vector components and z location in the inspector. Any computed display is labeled as a sample of the gravity field.

- [x] Add unit tests for symmetry, finite softened samples at a source location, and zero-gravity behavior through the computed `GravitationalField`.
- [x] Show sampled gravity vectors around the two Phenomena and keep the point-position radar available in the Universe view.
- [x] Verify `PartialOrd` and `Ord` are not introduced as bounds on `FieldKey::Value` or generic workbench field presentation.
- [ ] Launch the app for an interactive visual check. The executable builds, but this environment cannot connect to its X display (`XOpenDisplayFailed`), including through `xvfb-run`.

### Task 4: Review and checkpoint

**Files:**
- Modify: `docs/USF-Workbench-Direction.md`
- Modify: `docs/USF-Pseudo-Architecture.md`

- [x] Update existing docs to describe the actual runtime workbench boundary and explicitly leave compile-time node authoring as a separate tool.
- [x] Review the complete diff against `docs/USF-Workbench-Direction.md` and `docs/USF-Living-Research-Map.md`.
- [ ] Preserve the existing `Cargo.lock` state and commit only authored source/docs changes on `main` with a descriptive message.
- [ ] Present the runtime checkpoint and ask for a brief vibe reaction before implementing Node composition in the separate `usf-comptime-workbench`.
