# Runtime Viewport Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Replace the missing radar with one interactive runtime viewport that supports XY/XZ/YZ and perspective 3D views, real sampled gravity vectors, selection, translation gizmos, and validated live-state edits.

**Architecture:** The workbench owns viewport mode, camera, probe-grid generation, painting, and gestures. Core carries generic requested field probes and per-sample results; the POC evaluates requests using its existing computed gravitational field and retains authority over state validation and Phenomenon IDs. One view is shipped now, with view state isolated for future multi-pane layouts.

**Tech Stack:** Rust, egui/eframe 0.38.1 Painter, existing USF Core and Bevy-backed POC. Do not add a renderer or a gizmo dependency in this pass.

**Spec:** `docs/superpowers/specs/2026-12-21-runtime-radar-design.md`

## Global Constraints

- Keep Definition editing in the comptime workbench and live State mutation in the runtime workbench.
- Keep gravity computation and mass identity/validation in `usf-poc`; do not add camera, projection, or gizmo concepts to Core.
- Render the current 3D gravitational interaction field from POC-computed samples; do not duplicate gravity math in the UI.
- Provide one configurable viewport now with XY, XZ, YZ, and Perspective modes; do not build a four-pane layout now.
- Apply one validated State edit at the end of a translation gesture; identity stays read-only.
- Keep the edit loop safe while running: pause on active manipulation and resume after commit only if the simulation was running before the gesture.
- Preserve `Cargo.lock` as an existing unrelated untracked file.

## Review Focus

- Invalid or failed gravity samples: preserve each error and display a clear gap/error instead of confusing it with an unrequested point. Test at least one failing probe alongside a successful probe.
- Probe ordering/correlation: a viewport probe ID must return with the same sample even when sample values are equal. Test duplicate locations with distinct IDs.
- Projection degeneracy: camera distance and viewport dimensions must never cause division by zero or non-finite screen coordinates. Test minimum distance and zero-sized/very small rectangles.
- View-plane state mapping: XY/XZ/YZ must move only the two visible world axes; the hidden axis remains the selected slice. Test all three.
- Mutation race/rejection: editing a permanent ID or submitting a duplicate/invalid body must leave live state intact and surface the rejection. Reuse/extend POC runtime mutation tests.
- Gesture interruption: pointer cancellation or release outside the viewport must discard the staged edit and restore the prior run/pause state. Test cancellation through a pure gesture-state helper.

---

### Task 1: Add generic runtime field probes and sample outcomes

**Files:**
- Modify: `crates/usf-core/src/runtime.rs`
- Test: Core unit tests in `crates/usf-core/src/runtime.rs`

**Interfaces:**
- Add `FieldProbe { id: u64, location: Vec<f64> }`.
- Add `field_probes: Vec<FieldProbe>` to `ObservationContext`.
- Add `probe_id: Option<u64>` and change `ComputedFieldSample.value` to `result: Result<InspectableValue, String>`.
- `None` identifies the regular center sample; `Some(id)` identifies a requested probe.

- [ ] **Step 1: Write a failing Core test** asserting a requested probe can retain its ID/location and independently represent a value or sample error in `ComputedFieldSample`.
- [ ] **Step 2: Run the focused Core test and confirm it fails because the DTO fields do not exist.**
- [ ] **Step 3: Add the minimal probe and result DTO fields in `runtime.rs`; update Core test fixtures.**
- [ ] **Step 4: Run `cargo test -p usf --locked` and confirm all Core tests pass.**

### Task 2: Evaluate requested probes in the POC

**Files:**
- Modify: `crates/content/usf-poc/src/gravity_poc.rs`
- Test: `gravity_poc` unit tests in the same file

**Interfaces:**
- `GravityState::observe` evaluates the center sample plus every `ObservationContext.field_probes` entry against the active scale's current `PointMasses` and `GravitationalField`.
- Every requested sample echoes `probe_id`, address, and exact 3D location; calculation failures populate `result: Err(...)` without replacing the snapshot-wide runtime status.

- [ ] **Step 1: Write a failing test** requesting multiple probe points and asserting the returned values match direct `GravitationalField::sample` results and preserve IDs/locations.
- [ ] **Step 2: Write a failing test** with a successful probe and a numerically invalid sample, asserting the result list contains both success and explicit error.
- [ ] **Step 3: Run the focused POC tests and confirm they fail for the missing probe behavior.**
- [ ] **Step 4: Implement requested-probe evaluation in the POC adapter only.**
- [ ] **Step 5: Run `cargo test -p usf-poc --locked` and confirm POC tests pass.**

### Task 3: Build testable viewport state and projection math

**Files:**
- Create: `crates/apps/usf-runtime-workbench/src/viewport.rs`
- Modify: `crates/apps/usf-runtime-workbench/src/main.rs`
- Test: `viewport` unit tests in the new module

**Interfaces:**
- `ViewMode`: `Xy`, `Xz`, `Yz`, `Perspective`.
- `ViewState`: mode, world-space center/range, perspective yaw/pitch/distance, and workbench-owned render-layer flags.
- `build_probes(&ViewState, Rect) -> Vec<FieldProbe>` creates a bounded coarse grid on the active 2D world plane or a fixed 5×5×5 world-space volume for Perspective. IDs are unique and stable within that request. (The implemented perspective design supersedes the original camera-parallel plane noted during planning.)
- Projection helpers convert world points to screen points using a 55-degree perspective field of view and map in-plane drag deltas back to world coordinates. Perspective orbit uses primary-drag on empty space, pan uses secondary-drag, and wheel zoom is clamped to a finite positive distance; orthographic pan uses primary-drag and wheel zoom changes visible range. Perspective pan changes camera target, not object position.
- Orthographic zoom changes visible world units per viewport height while preserving the selected slice; panning changes the two in-plane center coordinates and leaves the hidden-axis slice unchanged. Tests cover each plane and both zoom directions.
- Perspective axis drags use closest-point projection onto each projected screen axis. Axes shorter than a 10 px hit target are not draggable and are visibly marked unavailable, avoiding unstable world deltas for edge-on axes.

- [ ] **Step 1: Write failing tests** for XY/XZ/YZ probe placement and axis-only drag mapping.
- [ ] **Step 2: Write failing tests** for perspective center projection, stable probe IDs, and finite projection at minimum camera distance.
- [ ] **Step 3: Run focused viewport tests and confirm they fail because the module/functions do not exist.**
- [ ] **Step 4: Implement view state, bounded probe generation, and projection helpers with no POC dependency.**
- [ ] **Step 5: Run `cargo test -p usf-runtime-workbench --locked` and confirm viewport tests pass.**

### Task 4: Restore and render the configurable field viewport

**Files:**
- Create: `crates/apps/usf-runtime-workbench/src/viewport_ui.rs`
- Modify: `crates/apps/usf-runtime-workbench/src/runtime.rs`
- Modify: `crates/apps/usf-runtime-workbench/src/main.rs`

**Interfaces:**
- The Universe page renders a viewport toolbar with XY/XZ/YZ/Perspective and independent Points, Gravity vectors, Gravity magnitude, and Velocity vectors layer toggles.
- The active `ViewState` generates `ObservationContext.field_probes` before snapshotting.
- The viewport painter draws axes/grid, visible masses, labels, and returned gravity vectors. It draws arrows from actual samples and scales only screen-space arrow length. Gravity magnitude uses a monotone color ramp and a visible min/max legend derived from successful sample magnitudes; velocity arrows are projected from the mass record values.
- The inspector shows scale, active slice/center, range, selected Phenomenon data, and the exact center-sample result.
- `viewport_ui.rs` owns egui painting and snapshot-to-viewport presentation; `runtime.rs` owns app layout, session orchestration, and page navigation rather than drawing the full viewport inline.

- [ ] **Step 1: Add a failing pure rendering-data test** that associates returned samples with their probe IDs and ignores failed samples for arrow geometry while retaining their errors.
- [ ] **Step 2: Run the focused test and confirm it fails before the sample-to-drawing adapter exists.**
- [ ] **Step 3: Implement the viewport painter and controls using `egui::Painter`; keep field math in POC.**
- [ ] **Step 4: Run `cargo check -p usf-runtime-workbench --locked` and `cargo test -p usf-runtime-workbench --locked`.**

### Task 5: Add selection, translation gizmos, and safe state editing

**Files:**
- Modify: `crates/apps/usf-runtime-workbench/src/viewport.rs`
- Modify: `crates/apps/usf-runtime-workbench/src/viewport_ui.rs`
- Modify: `crates/apps/usf-runtime-workbench/src/runtime.rs`
- Modify: `crates/apps/usf-runtime-workbench/src/session.rs` only if a narrow helper is needed
- Test: viewport gesture helpers and POC state-mutation tests

**Interfaces:**
- Clicking a projected mass selects its Core `PhenomenonId`.
- The selected mass gets projected translation axes: the two visible axes in orthographic views and X/Y/Z in Perspective. Axis drag changes only its corresponding world coordinate.
- 2D canvas gestures pan/zoom. Perspective gestures orbit/pan/zoom without consuming gizmo drags.
- A drag stages a field replacement and applies one `RuntimeCommand::SetFieldValue` on release. The session reports whether `apply` succeeded. If Run was active, pause for manipulation and resume after a successful commit; leave the simulation paused and show the POC error after rejection. If the drag is cancelled or pointer capture is lost, discard the staged edit and restore the previous running state without issuing a command.
- Remove direct editing of `PhenomenonRef`; make it read-only. Keep existing add/remove sequence actions and surface command errors in the status/inspector.

- [ ] **Step 1: Write failing viewport helper tests** for projected gizmo axis hit-testing and translation along only the chosen axis.
- [ ] **Step 2: Run the focused tests and confirm they fail for missing gizmo/gesture behavior.**
- [ ] **Step 3: Implement selection, drag staging, axis gizmos, and camera gestures; apply edits only on release.**
- [ ] **Step 4: Add/extend POC tests** proving valid mass movement changes live/reset state and rejected edits preserve the previous field and remain observable as an error.
- [ ] **Step 5: Run `cargo test -p usf-poc -p usf-runtime-workbench --locked`.**

### Task 6: Align current architecture docs and verify the whole workspace

**Files:**
- Modify: `docs/USF-Living-Research-Map.md`
- Modify: `docs/USF-Pseudo-Architecture.md`
- Modify: `docs/USF-Workbench-Direction.md`
- Modify: `docs/USF-Workbench-Design.md` only to mark superseded material if needed

- [ ] **Step 1: Update current docs** to describe the configurable 2D/3D viewport, selectable render layers, POC-sampled computed field, and runtime-only state edits; remove claims that a missing radar is already implemented.
- [ ] **Step 2: Run `cargo test --workspace --locked`, `cargo check --workspace --locked`, and `git diff --check`.**
- [ ] **Step 3: Verify `Cargo.lock` checksum is unchanged and inspect the final diff/status.**
- [ ] **Step 4: Run the native workbench if a display is available; visually check each projection, field vectors, selection, gizmo drag, pan/zoom, and edit feedback. Record any unavailable manual checks rather than claiming them.**
- [ ] **Step 5: Commit the spec, plan, implementation, and docs together on `main` with a descriptive message.**
