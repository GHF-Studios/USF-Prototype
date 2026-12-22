# Two-Body Gravity POC Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Replace the scale-mass placeholder with a runnable 3D two-body gravity demonstration whose bodies move at Scale 0 and are printed after each Bevy-backed host update.

**Architecture:** Keep `Field<K>` as the typed per-scale store. Store the two bodies together at Scale 0 and keep mass, position, and velocity in each body record. The normal `gravity` module owns the small 3D value types and softened Newtonian velocity-Verlet step; `definition/gravity.rs` seeds the field and adapts it to the private Bevy runtime at Scale 0.

**Tech Stack:** Rust 2021, existing Bevy 0.20 app/ECS backend, standard library only.

**Spec:** User-approved conversation direction: three-dimensional gravity, two point masses initially at Scale 0, scales 1–35 empty, one simulation update per host tick, and positions/velocities printed after each update. Current execution boundary: `docs/USF-Pseudo-Architecture.md`.

## Global Constraints

- Preserve the existing untracked `Cargo.lock`.
- Keep Bevy types out of the authored POC definition and gravity function.
- Keep the gravity step explicitly two-body; do not introduce a general n-body, multi-field, or UniverseState registry API for this experiment.
- Keep all physical updates at Scale 0; scales 1–35 remain configured and empty.
- Compute both updated body states from the same before-tick state.

## Review Focus

- Coincident positions: softening must keep acceleration finite; test this input.
- Symmetry: equal masses at mirrored positions must remain mirrored with opposite velocities; test this behavior.
- Three-dimensional direction: a non-axis-aligned pair must accelerate along x, y, and z; test all three components.
- Scale isolation: a host update must evolve Scale 0 while leaving higher scales empty; test this behavior.
- Tick visibility: printed values must be read after `Universe::update`, not before it.
- Bounded example: use a finite fixed tick count and fixed `dt`, not wall-clock frame time.

---

### Task 1: Replace the scale summary with the 3D gravity example

**Files:**
- Create: `crates/content/usf-poc/src/definition/gravity.rs`
- Create: `crates/content/usf-poc/src/gravity.rs`
- Modify: `crates/content/usf-poc/src/definition.rs`
- Delete: `crates/content/usf-poc/src/definition/matter.rs`
- Modify: `crates/usf-core/src/runtime.rs`
- Modify: `crates/content/usf-poc/src/main.rs`
- Modify: `crates/content/usf-poc/src/definition/tests.rs`
- Modify: `docs/USF-Pseudo-Architecture.md`

**Interfaces:**
- `PointMass { mass: f64, position: Vec3, velocity: Vec3 }`
- `Vec3([f64; 3])`, with only the arithmetic needed by the gravity step.
- `FieldKey for PointMasses { type Value = [PointMass; 2]; type Domain = PerScale; }`
- `DefinitionContext::add_field<K>(&mut self, field: Field<K>)`
- `DefinitionContext::add_scale_system<K>(&mut self, scales, run)` (remove the unused field handle parameter)
- `step_masses(masses: &[PointMass; 2], dt: f64, gravitational_constant: f64, softening: f64) -> [PointMass; 2]`
- Initial bodies: unit masses at `(-1, 0, 0)` and `(1, 0, 0)`, both at rest.
- Configuration: scales `0..=35`, fixed `dt = 0.01`, softening `0.1`, `G = 1.0`, and 100 host updates.

- [x] **Step 1: Write a failing gravity behavior test**

Test that one step from mirrored, stationary bodies moves each body toward the origin, yields opposite velocities, and keeps total momentum zero. Also test coincident bodies produce finite positions and velocities.

- [x] **Step 2: Run the focused test and confirm it fails because `step_masses` is not implemented**

Run: `cargo test -p usf-poc gravity -- --nocapture`
Expected: compile failure naming the missing gravity module/function.

- [x] **Step 3: Implement `Vec3`, `PointMass`, and `step_masses` in `crates/content/usf-poc/src/gravity.rs`**

Compute softened acceleration from pairwise displacement using `r / (|r|² + ε²)^(3/2)`. Use velocity-Verlet: derive initial accelerations, advance all positions, derive accelerations at the new positions, then complete all velocity updates. Do not mutate one body before deriving the other's initial acceleration.

- [x] **Step 4: Run focused gravity tests and confirm they pass**

Run: `cargo test -p usf-poc gravity -- --nocapture`
Expected: all gravity behavior tests pass.

- [x] **Step 5: Let the definition register an initialized field directly**

In `runtime.rs`, change `add_field` to accept a `Field<K>` and insert it as the resource. Remove `FieldHandle<K>` and the unused handle parameter from `add_scale_system`; the key type `K` already selects the field resource. Update the independent-field test to use the smaller registration API.

- [x] **Step 6: Register initial state and the Scale 0 update in the integration module**

In the domain module, seed only Scale 0 in a `Field<PointMasses>` with the two initial bodies, pass it to `add_field`, and register the step only for `SpatialScale::new(0)..=SpatialScale::new(0)`. Keep scales 1–35 without a field value.

- [x] **Step 7: Add an integration test for scale isolation and per-host-tick evolution**

Create a universe, assert Scale 0 has the two initial bodies and Scale 1/35 have none, call `update()` once, and assert Scale 0 moved while Scale 1/35 remain empty.

- [x] **Step 8: Run the focused and workspace test suites**

Run: `cargo test -p usf-poc` then `cargo test --workspace`
Expected: both commands pass.

- [x] **Step 9: Print both body positions and velocities after every one of 100 updates**

In `main.rs`, call `universe.update()` before reading the field and printing both records. Keep output limited to tick number and each body's position/velocity.

- [x] **Step 10: Run the executable once and inspect the first and last updates**

Run: `cargo run -p usf-poc`
Expected: 100 updates print; positions begin at x = -1/+1 and move toward each other initially, with matching opposite velocities; higher-scale fields are not populated.

- [x] **Step 11: Update the active architecture checkpoint and remove the old matter initializer**

Replace the mass-summary description/module tree with the two-body example and current `add_field`/`add_scale_system` contract. Delete `definition/matter.rs`, which is fully replaced by `definition/gravity.rs`.

- [x] **Step 12: Commit the scoped checkpoint**

Stage only this plan and the files listed under Task 1. Commit on `main` with a descriptive message such as `Add 3D two-body gravity POC`.
