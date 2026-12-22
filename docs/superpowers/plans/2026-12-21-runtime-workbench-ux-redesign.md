# Runtime Workbench UX Redesign Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Make every runtime-workbench page follow a coherent browse/view/inspect interaction model and repair the blank Universe canvas.

**Architecture:** Keep simulation transport and app navigation in persistent chrome. Replace the always-on global inspector with workspace-owned, resizable browse and inspection areas around the primary view. Keep selection and display behavior in the workbench, use existing Core snapshot/command contracts, and add Core or POC contracts only when an existing user action cannot be represented.

**Tech Stack:** Rust, eframe/egui, existing `usf-core` runtime snapshots and commands, existing Bevy-backed `usf-poc` gravity scene.

**Spec:** `docs/superpowers/specs/2026-12-21-runtime-workbench-ux-design.md`

## Global Constraints

- Keep all changes on `main`; preserve unrelated local state.
- Keep the runtime workbench UI cordoned off from USF Core and POC content.
- Keep simulation transport global and place view/data controls with the workspace they affect.
- Keep multi-selection workbench-owned and expose only actions valid for the selected items.
- Keep permanent POC Phenomena protected by existing POC rules.
- Do not add a generic docking/plugin framework or broad third-party UI dependency without evidence it is needed.
- Keep Core/POC changes small and justify them with an existing user interaction the current contract cannot represent.
- Verify the actual native UI at normal and constrained window sizes; report any environment limit precisely.

## Review Focus

- **The startup viewport could collapse despite a full-size window.** Test the viewport canvas rectangle under the same root-panel layout used by `WorkbenchApp::ui` and assert a substantial non-zero width and height.
- **The snapshot may contain masses while the view silently drops them.** Test the default Universe view through provider resolution and drawing; assert two interactive mass targets and no provider/draw errors.
- **A failed source/render could look like an empty universe.** Test a missing or malformed source and assert an explicit visible diagnostic rather than a silent blank state.
- **Selection actions could target stale or protected Phenomena.** Test removed/stale IDs and permanent Mass A/B before allowing a state-changing group action.
- **A narrow window could recreate stacked, nested scroll pages.** Test pane visibility/allocation at the constrained size and verify the main view keeps a useful minimum area.

---

## File map

- `crates/apps/usf-runtime-workbench/src/runtime.rs`: app chrome, current workspace, transport, and per-page dispatch; remove the global observation/details panel.
- `crates/apps/usf-runtime-workbench/src/workspace_layout.rs` (new): shared responsive browse/view/inspect pane allocation and local toolbar slots.
- `crates/apps/usf-runtime-workbench/src/selection.rs` (new): workbench-owned selection identity, click/toggle/range/clear rules, and selection summaries.
- `crates/apps/usf-runtime-workbench/src/pages/fields.rs`: Fields browser, view-local sampling/settings, and field inspector.
- `crates/apps/usf-runtime-workbench/src/pages/phenomena.rs`: hierarchy, selection, spatial view, and contextual actions.
- `crates/apps/usf-runtime-workbench/src/pages/semantic_state.rs`: classification view, selected state inspector, and live orbital controls.
- `crates/apps/usf-runtime-workbench/src/pages/scales.rs` (new): move scale browsing/details out of `runtime.rs` into a focused workspace.
- `crates/apps/usf-runtime-workbench/src/viewport_ui.rs`: Universe canvas sizing, active layer controls, picking, and selected-object presentation.
- `crates/apps/usf-runtime-workbench/src/visualization/representations/`: existing typed provider/method seams; change only for specific presentation needs.

## Task 1: Repair and guard Universe startup rendering

**Files:**
- Modify: `crates/apps/usf-runtime-workbench/src/viewport_ui.rs`
- Modify: `crates/apps/usf-runtime-workbench/src/runtime.rs`
- Test: `crates/apps/usf-runtime-workbench/src/viewport_ui.rs` (or a focused `runtime` layout test module)

**Interfaces:**
- Preserve the public workbench call shape of `viewport_ui::draw` unless a small return value is needed to expose canvas allocation/render diagnostics to its caller.
- The Universe default remains `ViewState::default()` with Grid, PointMasses, ComputedVectors, and Trajectories selected as currently authored.

- [ ] **Step 1: Add a failing root-layout regression test.** Construct an egui context at the default 1440×900 workbench size, lay out the same top/bottom/left/right/central panels as `WorkbenchApp::ui`, invoke the Universe viewport, and assert the resulting canvas rect has at least 500×350 points. Assert the default draw returns two point selection targets and no source/render errors.
- [ ] **Step 2: Run the targeted test and verify it fails against the current blank-canvas layout.** Run `cargo test -p usf-runtime-workbench --locked universe_startup -- --nocapture`. Expected: the canvas-size assertion or the point-target assertion fails, reproducing the user-visible blank state.
- [ ] **Step 3: Fix the measured allocation/render cause.** Make the central viewport claim the available workspace size; do not infer a camera-only fix. Ensure provider/draw failures have an on-canvas diagnostic and that valid empty results have an explicit empty state.
- [ ] **Step 4: Add a malformed-source assertion.** Assert a missing PointMasses source produces a visible diagnostic in the draw result rather than an empty success.
- [ ] **Step 5: Run the targeted and full workbench tests.** Run `cargo test -p usf-runtime-workbench --locked`. Expected: all tests pass, including the startup layout and visible-diagnostic cases.
- [ ] **Step 6: Launch and inspect the native UI.** Confirm the initial Universe page visibly shows the world grid and both masses; toggle the grid and vector layer; click a mass and confirm the selection state. Capture screenshots in temporary memory only.
- [ ] **Step 7: Commit the isolated repair.** Use a message such as `fix runtime universe viewport startup rendering`.

## Task 2: Establish shared workbench pane grammar

**Files:**
- Create: `crates/apps/usf-runtime-workbench/src/workspace_layout.rs`
- Modify: `crates/apps/usf-runtime-workbench/src/main.rs`
- Modify: `crates/apps/usf-runtime-workbench/src/runtime.rs`
- Test: `crates/apps/usf-runtime-workbench/src/workspace_layout.rs`

**Interfaces:**
- `WorkspaceLayoutState` stores only workbench UI state: visibility of browse/inspect panes and their user-resizable widths.
- `WorkspacePaneRects` returns the browse, primary-view, and inspector rectangles that are visible at the current available size.
- Workspace pages consume these rectangles; no viewport camera or observation value is stored in this layout type.

- [ ] **Step 1: Test pane allocation at 1440×900.** Assert browse, main view, and inspector are visible and non-overlapping, and the main view is at least 500×350 points.
- [ ] **Step 2: Test constrained allocation at 960×640.** Assert secondary panes are collapsed into tab/drawer affordances and the main view remains at least 500×350 points.
- [ ] **Step 3: Implement `WorkspaceLayoutState::allocate(available: Rect) -> WorkspacePaneRects`.** Use egui panel/child-UI APIs already in the dependency; keep widths user-resizable and clamp them to leave the main view its minimum size.
- [ ] **Step 4: Move shared shell state into `WorkbenchApp`.** Keep only workspace navigation, Run/Pause, Step, Reset, update count, and status in persistent chrome. Remove the global observation, view, probe, selected-mass, and computed-field inspector blocks.
- [ ] **Step 5: Wire Universe into the shared pane layout.** Place its hierarchy/scale context in browse, viewport/layers/camera/probe settings in the view region, and selected-object/sample details in inspector.
- [ ] **Step 6: Run layout and workbench tests.** Expected: both sizes satisfy the rectangle assertions and the existing runtime behavior tests remain green.
- [ ] **Step 7: Commit the shared shell.** Use a message such as `add shared runtime workspace layout`.

## Task 3: Add predictable selection and contextual actions

**Files:**
- Create: `crates/apps/usf-runtime-workbench/src/selection.rs`
- Modify: `crates/apps/usf-runtime-workbench/src/main.rs`
- Modify: `crates/apps/usf-runtime-workbench/src/pages/phenomena.rs`
- Modify: `crates/apps/usf-runtime-workbench/src/viewport_ui.rs`
- Test: `crates/apps/usf-runtime-workbench/src/selection.rs`

**Interfaces:**
- `SelectionKey` identifies a selectable workbench record, including `Phenomenon(PhenomenonId)` and typed field/address targets where those lists opt in.
- `SelectionState` exposes `select_only`, `toggle`, `extend_range`, and `clear`; range selection is anchored to the ordered IDs currently displayed by a list.
- `SelectionSummary` exposes stable selected keys and count. Conversion to `ObservationContext::selected_phenomenon` happens only when one Phenomenon is the focused target.

- [ ] **Step 1: Test click, Ctrl/Cmd toggle, Shift range, Escape/clear, and changing list order.** Assert no stale key is selected after the displayed source list changes.
- [ ] **Step 2: Implement the selection model as workbench-only state.** Keep Core `ObservationContext` unchanged; derive its single focused Phenomenon from the workbench selection when the renderer needs one.
- [ ] **Step 3: Add a visible selection toolbar.** Show selection count and only actions valid for the current page; expose per-row actions consistently on hover/focus and in the overflow menu.
- [ ] **Step 4: Add safe first group actions.** Support focusing/showing selected representations where valid. Before any state-changing bulk action, check existing POC command semantics for every selected ID; permanent Mass A/B remain disabled with a reason.
- [ ] **Step 5: Test stale/protected selections and the action gate.** Ensure invalid IDs and permanent Phenomena cannot enter destructive commands and rejected actions produce visible feedback.
- [ ] **Step 6: Run the selection and workbench test suites, then commit.** Use a message such as `add runtime workbench selection semantics`.

## Task 4: Migrate Fields, Phenomena, Scales, and Semantic State

**Files:**
- Create: `crates/apps/usf-runtime-workbench/src/pages/scales.rs`
- Modify: `crates/apps/usf-runtime-workbench/src/pages/mod.rs`
- Modify: `crates/apps/usf-runtime-workbench/src/pages/fields.rs`
- Modify: `crates/apps/usf-runtime-workbench/src/pages/phenomena.rs`
- Modify: `crates/apps/usf-runtime-workbench/src/pages/semantic_state.rs`
- Modify: `crates/apps/usf-runtime-workbench/src/runtime.rs`

**Interfaces:**
- Each page draws into `WorkspacePaneRects` provided by Task 2 and owns its inspector/view controls locally.
- Fields keeps `SourceChoice` identity and provider/method instances; page selection and sampling state do not leak into unrelated workspaces.
- Phenomena uses Task 3 selection keys and keeps hierarchy association diagnostics as display-only.
- Semantic State retains existing runtime commands and shows only supported orbital edits.
- Scales gets a focused page state type and does not create multi-selection without a comparison operation.

- [ ] **Step 1: Move scale browsing/detail rendering into `pages/scales.rs`.** Add tests that selecting a scale updates observation context and that a missing field value is stated explicitly.
- [ ] **Step 2: Migrate Phenomena to browse/view/inspect.** Keep hierarchy filter and association diagnostics in browse; centralize spatial view controls and representation list with the viewport; show selected item details and supported actions in the inspector.
- [ ] **Step 3: Migrate Fields to browse/view/inspect.** Remove its three fixed-width nested columns; keep source selection in browse, visualization/sample settings with the view, and source/sample values in inspector.
- [ ] **Step 4: Migrate Semantic State to browse/view/inspect.** Keep classification, orbit map, live element controls, and edit feedback together; remove duplicated camera and representation controls.
- [ ] **Step 5: Add per-page behavior tests.** Cover field-source replacement, hierarchy selection/filtering, scale selection, semantic command feedback, and page-local camera/settings persistence.
- [ ] **Step 6: Run all workbench tests and commit the page migration.** Use a message such as `align runtime workspaces around shared inspectors`.

## Task 5: Visual hierarchy, density, and final interaction review

**Files:**
- Modify: `crates/apps/usf-runtime-workbench/src/runtime.rs`
- Modify: shared layout and page files only where visual review identifies a clear issue
- Test: targeted tests in the owners above

- [ ] **Step 1: Review the whole workbench at 1440×900 and 960×640.** Check navigation, transport, selection, pane collapses, view area, tab order, and all page empty/error states.
- [ ] **Step 2: Fix verified hierarchy and density problems.** Use consistent type scale, spacing, row heights, labels, selected/focused states, and stable color meanings. Put low-frequency camera/sampling details in named collapsible sections.
- [ ] **Step 3: Verify complete flows.** Run/Step/Reset, change scale, pick a mass, edit supported state, switch each layer, navigate each page, and confirm the selected object and status remain understandable.
- [ ] **Step 4: Run `cargo test -p usf-runtime-workbench --locked` and `git diff --check`.** Expected: all relevant tests pass and the diff has no whitespace errors.
- [ ] **Step 5: Commit the visual/interaction review.** Use a message such as `refine runtime workbench interaction hierarchy`.

## Review notes

- The visual smoke check is required because the current blank-canvas defect is not covered by the existing isolated provider/renderer tests.
- The proposed selection API must remain small; do not turn it into a generic command or identity framework.
- Keep the user-visible words aligned with the runtime model: fields, semantic state, Phenomena, and their current manifestations remain distinct.
- The existing unrelated comptime save/reload test failure and doctest disk quota issue from previous work are not part of this plan; record them if they recur, but do not modify those areas as part of this UI pass.
