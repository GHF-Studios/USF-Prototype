# Bevy Workbench Viewport Renderer Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Keep the workbench's existing egui UI while rendering its in-world viewport through Bevy.

**Architecture:** Bevy becomes the native app and renderer host; `bevy_egui` runs the existing UI. A Bevy scene camera renders directly to the central viewport's physical-pixel rectangle, with the egui camera composited above it.

**Tech Stack:** Rust, Bevy 0.20, `bevy_egui` 0.43, egui 0.36, Bevy render/material APIs.

**Spec:** `docs/superpowers/specs/2026-12-31-bevy-workbench-viewport-renderer-design.md`

## Global Constraints

- Preserve the current workbench UI layout and interactions.
- Keep simulation and content authority outside the renderer.
- Preserve translucent geometry and depth testing; port aperture clipping in a later material pass.
- Do not use a CPU surface fallback.
- Avoid adding authored tests; validate with compilation and a runnable visual check.

## Review Focus

- Window and egui frame ownership: one Bevy loop must keep existing panel input and timing functional.
- Render-target resize and scale factor: the image must match the central viewport without stale dimensions.
- f64 chart coordinates: conversion to Bevy mesh/camera coordinates must remain bounded and local.
- Transparency and depth: overlapping surfaces must keep correct occlusion with translucent fill.
- Aperture clipping: child-region cutouts must preserve current semantics in a Bevy material/shader.

---

### Task 1: Host the existing workbench UI in Bevy

**Files:**
- Modify `crates/usf-runtime-workbench-ui/Cargo.toml`
- Modify `crates/usf-runtime-workbench-ui/src/ui/runtime.rs`
- Modify `crates/usf-runtime-workbench-ui/src/ui/mod.rs`
- Modify UI imports from `eframe::egui` to the egui version exposed by `bevy_egui`

**Interfaces:**
- Consumes: current `WorkbenchApp::draw_ui(&mut egui::Ui)` and `WorkbenchScenario` API.
- Produces: a Bevy app launcher that keeps the same UI drawing entry point and stores non-`Send` runtime state on the main thread if required.

- [x] Add narrowly selected Bevy 0.20 and `bevy_egui` 0.43 dependencies; remove eframe-only app hosting.
- [x] Replace `eframe::App` hosting with a Bevy system that invokes the existing egui UI in the primary egui pass.
- [x] Adapt egui version-specific APIs without changing panel behavior.
- [x] Compile the UI crate and workbench binary.

### Task 2: Add a Bevy-owned viewport camera

**Files:**
- Modify `crates/usf-runtime-workbench-ui/src/ui/runtime.rs`
- Modify `crates/usf-runtime-workbench-ui/src/ui/viewport_ui.rs`

**Interfaces:**
- Consumes: `ViewState`, the actual central viewport rect, and current observation data.
- Produces: a main-thread viewport render request and a Bevy camera restricted to that rect.

- [x] Create and maintain the scene camera and mesh entities through Bevy.
- [x] Synchronize the camera's physical viewport and projection from the egui canvas rect and window scale factor.
- [x] Preserve camera modes, yaw/pitch, boom, and chart rebasing through the existing `ViewState` controls.
- [x] Composite Bevy's scene camera under the egui camera in the existing central viewport region.
- [x] Compile and confirm the camera update path.

### Task 3: Move spatial surfaces to Bevy meshes and materials

**Files:**
- Create `crates/usf-runtime-workbench-ui/src/ui/visualization/bevy_surfaces.rs`
- Modify `crates/usf-runtime-workbench-ui/src/ui/visualization/representations/canvas.rs`
- Modify `crates/usf-runtime-workbench-ui/src/ui/visualization/representations/surfaces.rs`
- Remove `crates/usf-runtime-workbench-ui/src/ui/visualization/representations/depth_surface.rs` after its data conversion responsibility moves

**Interfaces:**
- Consumes: `SpatialGeometrySnapshot`, scale/aperture projection data, selection state.
- Produces: Bevy `Mesh`/material scene items with depth-tested translucency and aperture clipping.

- [x] Convert the surface batch into Bevy mesh assets and reusable material instances.
- [ ] Port aperture clipping into a Bevy material/shader path; current Bevy depth testing and order-independent transparency cover ordinary mesh occlusion.
- [ ] Update Bevy scene entities only when the submitted geometry/appearance changes.
- [x] Remove the Glow callback, custom OpenGL resource cache, and CPU fallback.
- [ ] Run and visually inspect the Cube scenario in the workbench.

### Task 4: Move world-space visualization primitives into the Bevy scene

**Files:**
- Modify `crates/usf-runtime-workbench-ui/src/ui/visualization/representations/{grid,points,vectors,scalars,magnitudes,paths}.rs`
- Modify `crates/usf-runtime-workbench-ui/src/ui/visualization/representations/canvas.rs`
- Modify `crates/usf-runtime-workbench-ui/src/ui/viewport_scene.rs`

**Interfaces:**
- Consumes: typed provider datasets and representation settings.
- Produces: Bevy mesh/material batches for the existing world-space grid, points, vectors, scalar/magnitude samples, and paths.

- [ ] Preserve provider and representation configuration while routing world-space primitives to the scene batch.
- [ ] Keep screen-space labels, selection handles, and crosshair as egui overlays.
- [ ] Preserve existing visibility, color, selection, and line-width behavior as closely as Bevy material/mesh APIs allow.
- [ ] Compile and inspect each existing visualization family in the workbench.

### Task 5: Add renderer diagnostics to the inspector

**Files:**
- Modify `crates/usf-runtime-workbench-ui/src/ui/inspector.rs`
- Modify `crates/usf-runtime-workbench-ui/src/ui/viewport_scene.rs`

**Interfaces:**
- Consumes: Bevy render state and most recent viewport scene submission.
- Produces: a collapsed, read-only inspector section with backend, target size, entity/primitive counts, and any initialization/render error.

- [x] Replace temporary Glow-specific diagnostics with Bevy viewport diagnostics.
- [ ] Verify missing scene geometry, uninitialized render target, camera absence, and material creation failures are distinguishable in the inspector.

### Task 6: Visual validation and integration cleanup

**Files:**
- Modify documentation in `docs/USF-Architecture-Decisions.md` and `docs/USF-Living-Research-Map.md`
- Update any affected lockfile and UI crate documentation

- [ ] Run `cargo fmt --check` and focused `cargo check` commands.
- [ ] Run the workbench and inspect Cube, empty, and representative visualization scenarios.
- [ ] Confirm resizing and existing viewport controls still work.
- [ ] Record any visual behavior that needs the user's interactive review.
