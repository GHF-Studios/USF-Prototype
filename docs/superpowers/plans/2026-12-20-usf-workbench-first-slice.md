# USF Workbench First Slice Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Replace the terminal-only gravity POC with an editor-like native workbench that can inspect and edit its real state and show the selected scale from a precise viewpoint.

**Architecture:** Keep `Universe` and its Bevy `App` as the simulation backend. Add a POC-owned typed session/inspection adapter and an eframe/egui shell; the adapter owns explicit access to the current gravity state and does not expose the Bevy `World`. The central viewport is a 2D x/y radar projection with exact x/y/z viewpoint controls, while scale selection remains a separate USF scale choice.

**Tech Stack:** Rust 2021, Vapor Rust 1.97, existing Bevy 0.20.1 core, eframe/egui 0.38.1.

**Spec:** `docs/USF-Workbench-Design.md`

## Global Constraints

- Work on `main`; create no feature branch or worktree.
- Preserve unrelated local changes, including the pre-existing untracked `Cargo.lock`.
- Keep `usf-core` free of eframe/egui and keep the Bevy `World` private.
- Display current concepts honestly; do not imply Phenomena or Semantic State exist in the executable.
- Keep the viewpoint as UI state in the gravity example’s coordinate frame; do not make it an engine entity or canonical location API.
- The first implementation stays specific to the existing two-body gravity POC; no general reflection or inspector registry.
- Apply edits to gravity-definition parameters by rebuilding from the current seed; a single Step advances exactly one `Universe::update()`.

## Review Focus

- A UI viewpoint change must not mutate simulated state.
- Selecting scales 1–35 must not imply that an absent PointMasses value proves universal emptiness.
- Editing one mass must preserve the other mass and only affect Scale 0.
- Running and manual stepping must each advance the displayed update count exactly once per host update.
- Reset or applying rule settings must restore the edited initial definition and clear the update count.
- The window must remain a UI workbench without adding a Bevy 3D scene renderer.

---

### Task 1: Add a typed workbench session around the gravity universe

**Files:**
- Modify: `crates/usf-core/src/runtime.rs`
- Modify: `crates/content/usf-poc/src/gravity.rs`
- Modify: `crates/content/usf-poc/src/definition/gravity.rs`
- Create: `crates/content/usf-poc/src/workbench/session.rs`
- Test: `crates/content/usf-poc/src/workbench/session.rs`

**Interfaces:**
- `Universe::field_mut<K: FieldKey>(&mut self) -> &mut Field<K>` for typed mutation without exposing Bevy.
- `GravitySettings { dt: f64, gravitational_constant: f64, softening: f64 }`.
- `WorkbenchSession { seed, settings, initial_masses, universe, update_count }`.
- `step()`, `reset()`, `apply_settings(settings) -> bool`, and `edit_body(index, body) -> bool`.
- Settings accept finite `dt > 0`, finite `gravitational_constant >= 0`, and finite `softening >= 0`. Body edits accept finite vectors and finite `mass > 0`.

- [x] **Step 1: Write `session_step_advances_once`, `body_edit_is_scale_local_and_reset_restores_edited_initial_state`, `invalid_edit_is_rejected`, and `reset_rebuilds_using_applied_settings`**

Assert a step increments the count and moves both bodies; editing one body only changes Scale 0 state; reset reconstructs from the current settings and edited initial masses and clears the count. Invalid values and body indexes are rejected without changing state.

- [x] **Step 2: Run the focused session tests and confirm they fail**

Run with Vapor Rust 1.97: `cargo test -p usf-poc workbench::session -- --nocapture`.

- [x] **Step 3: Add typed mutable field access and implement `WorkbenchSession`**

Keep control and editing methods typed to the existing `PointMasses` field. The UI must not get a Bevy resource or world handle.

- [x] **Step 4: Run focused session tests and confirm they pass**

Run: `cargo test -p usf-poc workbench::session -- --nocapture`.

### Task 2: Define viewpoint and navigator state

**Files:**
- Create: `crates/content/usf-poc/src/workbench/view.rs`
- Modify: `crates/content/usf-poc/src/workbench/mod.rs`
- Test: `crates/content/usf-poc/src/workbench/view.rs`

**Interfaces:**
- `Viewpoint { scale: SpatialScale, position: Vec3, view_radius: f64 }`.
- `WorkbenchPage` variants for Universe, Definition, Scales, Fields, Phenomena, and SemanticState.
- Viewpoint defaults to Scale 0 at `[0.0, 0.0, 0.0]` with a 2.0-unit half-width and remains independent of the session.

- [x] **Step 1: Write `viewpoint_defaults_to_scale_zero`, `selecting_scale_preserves_exact_position`, and `radar_click_maps_xy_and_preserves_z`**
- [x] **Step 2: Run `cargo test -p usf-poc workbench::view -- --nocapture` and confirm the missing types fail**
- [x] **Step 3: Implement typed workbench navigation and viewpoint state**
- [x] **Step 4: Run `cargo test -p usf-poc workbench::view -- --nocapture` and confirm they pass**

### Task 3: Add a native workbench shell

**Files:**
- Modify: `crates/content/usf-poc/Cargo.toml`
- Modify: `crates/content/usf-poc/src/main.rs`
- Create: `crates/content/usf-poc/src/workbench/ui.rs`
- Modify: `crates/content/usf-poc/src/workbench/mod.rs`

**Interfaces:**
- eframe/egui 0.38.1 with native window support and glow renderer; no `bevy_render`, `bevy_pbr`, or 3D scene setup.
- `WorkbenchApp` owns a `WorkbenchSession`, selected page, selected mass, and `Viewpoint`.
- Simulation transport actions are Run/Pause, Step, and Reset. While running, each requested 10 ms UI repaint advances one host Update.

- [x] **Step 1: Add the minimal native dependency and launch a blank workbench window**
- [x] **Step 2: Add a resizable navigator, central workspace, inspector, and transport bar**
- [x] **Step 3: Verify the native binary builds and opens in the current desktop session when available**

### Task 4: Add scale radar and typed inspectors

**Files:**
- Modify: `crates/content/usf-poc/src/workbench/ui.rs`
- Modify: `crates/content/usf-poc/src/workbench/view.rs`

- [x] **Step 1: Draw a top-down x/y radar view with a marked viewpoint and both current masses**
- [x] **Step 2: Add scale selection and numeric x/y/z viewpoint controls; make viewport clicks update x/y only while preserving z**
- [x] **Step 3: Show the selected scale’s PointMasses data and allow safe typed editing of mass, position, and velocity**
- [x] **Step 4: Show gravity update settings in Definition and apply edits by rebuilding the session**
- [x] **Step 5: Show Phenomena and Semantic State as not represented in this executable**
- [x] **Step 6: Run the app and inspect the first screen; session/viewpoint behavior is covered by tests, while direct pointer/key UI automation was unavailable**

### Task 5: Verify and commit the first workbench checkpoint

**Files:**
- Modify: `docs/USF-Pseudo-Architecture.md`

- [x] **Step 1: Run focused and workspace test suites with Vapor Rust 1.97**
- [x] **Step 2: Run the workbench and inspect the screen; session/viewpoint state transitions are tested, while direct pointer/key UI automation was unavailable**
- [x] **Step 3: Review the staged diff and commit on `main` as `Add initial USF workbench UI`**
