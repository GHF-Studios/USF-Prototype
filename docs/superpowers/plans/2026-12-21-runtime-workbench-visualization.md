# Runtime Workbench Visualization Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Replace coupled runtime-workbench drawing with typed reusable data providers and representation methods, and make all inspection pages meaningfully interactive.

**Architecture:** Keep providers, visualization datasets, typed spatial method descriptors, settings, and page composition private to `usf-runtime-workbench`. Providers adapt Core snapshots; representations consume typed datasets and camera/view context. No Core or POC ontology changes.

**Tech Stack:** Rust, eframe/egui 0.38, existing Core snapshot/command contracts.

**Spec:** `docs/superpowers/specs/2026-12-21-runtime-workbench-visualization-design.md`

## Global Constraints

- Preserve Core/POC/workbench ownership boundaries from the spec.
- Keep probe locations in an explicit workbench-owned world plane/volume, independent of camera or viewport size; preserve the fixed perspective world grid.
- Do not assign physical units to G=1 POC values.
- Keep per-view configuration typed and workbench-local; no dynamic reflection or plugin loading.

## Review Focus

- Grid hidden state suppresses all grid/axis drawing in both orthographic and perspective views; test dispatch/state.
- Vector magnitude and direction remain distinct; test linear world scaling, zero vectors, and max-length clamping.
- Camera changes do not mutate source coordinates or data samples; retain and extend world-coordinate tests.
- Invalid/unsupported provider-to-method combinations are rejected or omitted without panics; test catalog compatibility.
- Field edits and page selection remain synchronized with live State and the Universe viewport; test routing/source identity where possible.

---

### Task 1: Workbench visualization data and catalogs

**Files:** Create `crates/apps/usf-runtime-workbench/src/visualization/mod.rs`, `providers.rs`, and `representations/mod.rs`; update `main.rs` module declarations as needed.

- [x] Define typed dataset variants for stored values, world points/vectors/scalars, trajectories, orbital semantics, and Phenomenon hierarchy/details.
- [x] Define a static provider catalog and a single typed descriptor per spatial method for compatibility, defaults, settings UI, and drawing.
- [x] Add tests for source identity, compatible combinations, and rejection of incompatible combinations.
- [x] Implement providers that adapt existing Core snapshot data without renderer-side field-ID parsing.
- [x] Run focused runtime-workbench tests.

### Task 2: Shared viewport and quantitative representations

**Files:** Split/update `viewport.rs` and `viewport_ui.rs`; add `representations/vectors.rs` and `representations/paths.rs`.

- [x] Add independently configurable grid visibility and preserve fixed world-space grid/probe behavior; make the layer toggle read `Grid`.
- [x] Add vector glyph options for linear magnitude-scaled world length, direction-only mode, scale, and maximum world length; remove the fixed normalized 2-world-unit arrow behavior.
- [x] Add unitless/declared-unit display metadata and remove hardcoded `kg` from POC mass labels.
- [x] Move grid, points, vectors, scalars, and trajectories behind reusable spatial method descriptors.
- [x] Add regression checks for projection, scale changes, clamping, zero vectors, and grid visibility.

### Task 3: Fields inspection and visualization

**Files:** Add `pages/fields.rs`; move generic nested-value editing out of `runtime.rs`; compose provider/method view controls in the Fields page.

- [x] Add a field/provider navigator with address selection, current value inspector, and compatible representation/method selection.
- [x] Support editing stored values through existing Core commands and source computed samples through their provider.
- [x] Make selected source, address, errors, and applied edits visible without coupling value-tree editing to spatial renderers.
- [x] Add focused edit/provider routing checks.

### Task 4: Semantic State and Phenomena views

**Files:** Add `pages/semantic_state.rs` and `pages/phenomena.rs`; move page composition out of `runtime.rs`; add `representations/orbit.rs` and `representations/hierarchy.rs`.

- [x] Show orbital semantic summary and controls beside a reusable interactive orbit map using the same trajectory/point methods as Universe.
- [x] Show Phenomenon hierarchy plus selected-item state, spatial representation, and synchronization with shared selection.
- [x] Keep the semantic provider explicitly labeled as an adapter over the current POC field-shaped snapshot encoding.
- [x] Add source/selection synchronization checks; add camera-only drag/orbit/zoom navigation to Fields, Semantic State, and Phenomena.

### Task 5: Integration, documentation, and verification

**Files:** Update `runtime.rs`, `viewport_ui.rs`, Living Research Map, Pseudo-Architecture, and Workbench Direction.

- [x] Remove obsolete page-specific layer wiring and stale comments.
- [x] Update the map with implemented evidence and explicit limits; keep Q24/R02.4/R14/R24.3 open.
- [x] Run `cargo test -p usf-runtime-workbench --locked`, the non-comptime workspace unit/binary tests, and `git diff --check`.
- [x] Review the entire diff for cross-layer coupling, hardcoded units, screen/world coordinate leaks, stale docs, and unrelated changes.
- [x] Commit the implementation on `main` with descriptive messages; leave unrelated user changes untouched.

**Verification note:** The runtime-workbench package passes 41/41 tests with Rust 1.97.0. Core + POC + runtime-workbench unit/binary tests pass 114/114. A full workspace run is not green: the unchanged `usf-comptime-workbench` test `save_and_reload_preserve_graph_edits` reproducibly loads an empty graph from a zero-byte temp file, and the non-comptime doctest invocation could not write a temporary argument file because of disk quota. No changed file belongs to the failing comptime test. Native-window interaction could not be visually smoke-tested here. See `.superpowers/sdd/2026-12-21-runtime-workbench-visualization/task-5-report.md`.
