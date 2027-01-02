# Bevy Workbench Viewport Renderer

## Intent

Render the workbench's in-world viewport through Bevy's renderer while keeping the existing workbench panels, controls, inspector, and browser in egui. This gives authored geometry and spatial visualizations a Bevy camera, mesh/material pipeline, depth testing, and shader extension points without making the workbench UI itself a Bevy UI rewrite.

## Goals

- Bevy owns the native window and render loop.
- The current egui workbench layout and interaction code remains the visible UI.
- The viewport scene is rendered by Bevy and displayed within the existing central viewport region.
- Existing camera controls, selection, scale navigation, surface transparency, and aperture behavior remain observable.
- The Inspector exposes renderer readiness, submitted scene counts, and initialization errors.
- The viewport has no CPU surface-render fallback.

## Non-goals

- Replacing workbench panels with Bevy UI.
- Moving simulation authority or POC behavior into the renderer.
- Redesigning scale semantics or adding new multi-scale behavior.
- Changing the visual language or layout of the workbench.

## Current evidence

The workbench launches with `eframe::Renderer::Glow`. Spatial surfaces are collected as a `SurfaceBatch`, projected on the CPU, and sent through an `egui_glow::CallbackFn` using a custom GLSL program. The workbench does not currently depend on Bevy's renderer. Its other UI and viewport controls are egui code.

## Approaches considered

1. Keep eframe/Glow and its custom OpenGL callback. This preserves the current host but leaves viewport meshes outside Bevy's render/material pipeline, so it does not meet the request.
2. Make Bevy own the window and renderer, integrate the existing egui UI with `bevy_egui`, and restrict a Bevy scene camera to the central viewport rectangle. This preserves panel code and renders the scene directly into that region of the window without a texture readback or a second window. **Selected.**
3. Run a second Bevy window or copy GPU textures between independent eframe and Bevy renderers. This does not reliably place the scene inside the current viewport and adds a fragile cross-device boundary.

## Architecture

- `bevy_app` hosts the workbench state and render plugins; a Bevy egui context runs the existing UI drawing code.
- The egui viewport continues to own user-facing camera controls and layout. Each frame it publishes a bounded render description: viewport size, camera projection/pose, scene geometry/visualization inputs, and selection styling.
- Bevy synchronizes that description into a dedicated camera whose physical-pixel viewport matches the egui canvas rectangle. A second Bevy camera renders the egui overlay over the scene; egui remains responsible for screen-space labels, crosshair, and workbench controls.
- Spatial surface geometry is submitted as Bevy meshes and materials with depth testing and Bevy's order-independent transparency. Aperture clipping remains explicitly incomplete until its per-fragment volume test is ported into a Bevy material.
- Other egui-drawn viewport indicators currently use `bevy_egui`'s Bevy/WGPU render path but are not yet scene meshes and do not participate in 3D depth testing.
- Renderer diagnostics are read-only inspector information. They report the selected backend, target dimensions, scene counts, and renderer/callback errors; they do not influence simulation state.

## Compatibility and dependency call

Use the Bevy 0.20-compatible `bevy_egui` 0.43 line. Its supported egui line is 0.36, so the workbench UI will depend on the same egui version through `bevy_egui` and only adapt APIs that actually differ. Keep Bevy feature selection narrow to native windowing, rendering, camera, mesh/material, and the integration required by the viewport.

## Acceptance

- The existing workbench opens with its current panel arrangement and navigation.
- The Cube scenario renders a translucent, depth-tested mesh in the central viewport through Bevy.
- Empty-scene and non-surface visualizations remain visible through the Bevy egui overlay path; their migration into depth-tested scene primitives is still open.
- Camera input and viewport resizing continue to affect the scene camera/target.
- The inspector reports whether the Bevy renderer and viewport target are ready and what scene data was submitted.
- No CPU surface fallback or egui Glow surface callback remains.
