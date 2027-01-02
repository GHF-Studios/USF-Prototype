# Addressed Shape Description Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Replace clipped copies of an authored root mesh with one shape description sampled independently in each bounded scale-local chart, while preserving the exact child-region aperture relationship.

**Architecture:** `usf-poc` defines a small implicit-shape contract and samples it in local charts using `AddressedPosition`; the authored cube selects a root-cell box and a local sampling resolution. The workbench keeps the parent and child in their existing scale charts and subtracts the exact child volume from parent primitives before scene submission. No world-global float coordinate is introduced.

**Tech Stack:** Rust, `usf-core::AddressedPosition`, existing POC model/materialization, Bevy 0.20 workbench renderer.

**Spec:** `docs/superpowers/specs/2027-01-01-addressed-shape-description-design.md`

## Global Constraints

- Spatial scale and local mesh sampling density are independent.
- Shape evaluation receives hierarchical address plus bounded local coordinates; no flattened global coordinate.
- Child aperture replaces exactly one addressed child volume; surrounding parent remains visible.
- Keep the proof limited to the single cube and the existing POC universe.
- Do not add or run tests in this pass; use compilation and direct code-path inspection for verification.

## Review Focus

- A deep child chart on a cube face still produces a nonempty local surface without losing its path digits.
- A chart fully outside the shape produces no mesh and no empty Bevy mesh asset.
- Sampling resolution changes tessellation inside a chart without changing scale/address identity.
- Parent and child local vertices remain in their own bounded charts through projection.
- Composite masking is derived from the exact child address, not parent mesh vertex spacing.

---

### Task 1: Address-aware implicit geometry and scale-local sampling

**Files:**
- Modify: `crates/usf-poc/src/geometry.rs`
- Modify: `crates/usf-poc/src/runtime.rs`
- Modify: `crates/usf-poc/usf-content/geometry/Cube.geometry.rs`
- Modify: `crates/usf-poc/usf-content/universes/Cube.scenario.rs`
- Modify: `crates/usf-poc/src/usf_content/mod.rs`

**Interfaces:**
- `ImplicitShape::signed_distance(&self, at: &AddressedPosition) -> f64`, negative inside and positive outside, measured in the addressed chart's local units.
- `GeometryDefinition` stores the shared shape, its root-scale bounds, and `samples_per_axis`; it creates a `SurfaceMesh` for a supplied `ScalePathAddress`.
- The cube content provides one root-cell unit-box description and a sampling density greater than one point per local axis.

- [x] Replace root-mesh clipping and `child_region` cache derivation with address-aware sampling of the same shape description for each requested model address.
- [x] Implement the unit-box signed-distance calculation from root-cell identity, path digits, and bounded local coordinates; compute boundary distance from digit prefixes/suffixes so fine-scale surface detail does not depend on flattening a global coordinate.
- [x] Extract the local isosurface with a fixed, content-selected sample resolution and clip generated triangles to the model's `[0,1]^3` chart.
- [x] Set the cube scenario's anchor on a cube face so successive finer charts continue to exercise a visible surface.
- [x] Remove the incompatible vertex-defined alternate scenario and registration; keep this proof cube-only.
- [x] Run `cargo check -p usf-poc` with the configured Rust 1.101 toolchain; successful check.

### Task 2: Preserve child-volume replacement through the Bevy scene path

**Files:**
- Modify: `crates/usf-runtime-workbench-ui/src/ui/visualization/representations/surfaces.rs`
- Modify: `crates/usf-runtime-workbench-ui/src/ui/visualization/representations/depth_surface.rs`
- Modify: `crates/usf-runtime-workbench-ui/src/ui/viewport_scene.rs`

**Interfaces:**
- Each submitted surface primitive retains optional child-aperture data in parent-chart coordinates.
- The Bevy scene renderer receives positions rebased into the active camera chart before conversion to `f32`.
- A parent surface primitive is hidden only where a ray enters its exact child volume; child geometry keeps normal depth testing and the parent remains visible outside that volume.

- [x] Trace the existing `ApertureVolume` fields from `child_aperture` and retain only the parent-chart volume transform needed by exact clipping.
- [x] Split parent triangles and edges against the six child-volume planes; no parent vertex needs to coincide with the aperture boundary.
- [ ] Rebase scene vertices and camera position to a shared bounded view origin before `f32` conversion; this is deferred because it is a separate projection contract and interactive precision review is still required.
- [x] Run `cargo check -p usf-runtime-workbench`; expected: successful check.

### Task 3: Record the accepted boundary and verification state

**Files:**
- Modify: `docs/USF-Architecture-Decisions.md`
- Modify: `docs/USF-Living-Research-Map.md`
- Modify: `docs/usf-todo.md`

- [x] Record the distinction between scale chart size and local sample resolution, and the exact addressed child-volume masking contract.
- [x] Record that deep view projection precision and visual seam quality remain unverified.
- [x] Run `cargo check -p usf-poc -p usf-runtime-workbench`; expected: both packages check successfully.
