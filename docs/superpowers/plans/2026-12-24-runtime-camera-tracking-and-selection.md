# Runtime Camera Tracking and Selection Implementation Plan

> **Status:** Historical plan. Its selection boundary predates the current
> branch behavior; active focus is also carried through `ObservationContext`.
> Do not use this plan as current guidance for selection ownership. Current
> behavior and the open choice are recorded in `docs/usf-todo.md` §6 and the
> Living Research Map's workbench request and selection lifetime review.

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task.

**Goal:** Add reusable camera tracking and selection controls, including semantic-aware viewport picking.

**Architecture:** Keep selection meaning in the runtime workbench's `SelectionState`. Extend each shared `ViewState` with a tracking toggle and target, resolve target extents from snapshots, and expose shared Camera and Selection menus. Semantic State viewport picks map through `subject_ids` and offer a chooser when ambiguous; semantic selection stays out of the content observation context.

**Tech Stack:** Rust, egui/eframe, existing runtime-workbench snapshot and viewport APIs.

**Spec:** `docs/superpowers/specs/2026-12-24-runtime-camera-tracking-and-selection-design.md`

## Global Constraints

- No changes to USF Core or POC.
- Tracking is enabled by default.
- Orbit and zoom preserve tracking; pan and free-fly translation release it.
- Semantic matching uses the existing snapshot `subject_ids` relation.
- Do not add tests or dependencies.

## Review Focus

- Selection changes in any tab must not make a stale camera target follow a removed item; clear or resolve targets against the current snapshot.
- A semantic state associated with multiple Phenomena must be selected by clicking any participating Phenomenon; multiple matching states require disambiguation.
- Manual pan/fly movement must unlock tracking without changing the selected item.
- View mode changes and zoom must preserve a valid tracked target.

---

### Task 1: Shared camera tracking state and behavior

**Files:**
- Modify: `crates/apps/usf-runtime-workbench/src/ui/viewport.rs`
- Modify: `crates/apps/usf-runtime-workbench/src/ui/canvas_navigation.rs`
- Modify: `crates/apps/usf-runtime-workbench/src/ui/viewport_ui.rs`

- [x] Add a typed tracking target for Phenomenon and Semantic State IDs, plus an enabled-by-default tracking flag on `ViewState`.
- [x] Resolve a target's current spatial extent from `UniverseSnapshot`; update the view focus while tracking and clear missing targets.
- [x] Release tracking on camera pan and free-fly translation. Preserve tracking during orbit and zoom.
- [x] Keep observation origin synchronized after camera updates.

### Task 2: Shared Camera and Selection toolbar menus

**Files:**
- Modify: `crates/apps/usf-runtime-workbench/src/ui/viewport_toolbar.rs`
- Modify: `crates/apps/usf-runtime-workbench/src/ui/view_controls.rs`
- Modify: `crates/apps/usf-runtime-workbench/src/ui/menu.rs`
- Modify: runtime-workbench page callers that draw the shared toolbar.

- [x] Add a Camera menu with tracking toggle, selected-subject tracking action, and a clear tracking state.
- [x] Add a Selection menu showing the active selection and a clear-selection action, with controls relevant to the active page.
- [x] Ensure all viewport tabs use the same shared menu and retain existing View and layer controls.

### Task 3: Semantic State selection routing

**Files:**
- Modify: `crates/apps/usf-runtime-workbench/src/ui/pages/semantic_state.rs`
- Modify: `crates/apps/usf-runtime-workbench/src/ui/runtime.rs` only if shared selection synchronization requires it.

- [x] On viewport hit, find semantic snapshots whose `subject_ids` contain the hit Phenomenon ID.
- [x] Select the sole match immediately; for multiple matches, present an inline popup/chooser and select only after the user chooses.
- [x] Keep the Phenomenon selected as the workbench-wide focus and update Semantic State selection independently.
- [x] Make list selection, viewport selection, inspector content, and camera tracking agree.

### Task 4: Format and compile

**Files:** changed Rust files only.

- [x] Run rustfmt on changed Rust files.
- [x] Run `cargo check -p usf-runtime-workbench` with the configured Rust toolchain and target directory.
- [x] Review the diff for unrelated edits, duplicate state, and accidental Core/POC coupling.
