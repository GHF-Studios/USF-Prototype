# Math and Geometry Boundary Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task.

**Goal:** Move reusable math and geometry machinery into one source-owned API and make authored shape content simple and independent of Field and runtime presentation internals.

**Architecture:** `usf-poc/src/math/` owns reusable mathematical types and geometry algorithms; `usf-content/geometry/` owns small authored shape descriptions. Fields and Phenomena consume that API while POC runtime and workbench retain only their respective residency and rendering responsibilities.

**Tech Stack:** Rust, existing POC crate and dependencies, Bevy ECS only where current POC integration requires it.

**Spec:** `docs/superpowers/specs/2026-12-30-math-geometry-boundary.md`

## Global Constraints

- Keep USF Core and physical-domain semantics unchanged.
- Do not add or run tests; compile-check only.
- Do not add a crate or dependency.
- Preserve POC behavior except for removing the accidental Field-to-mesh dependency.
- Update the Living Research Map and `docs/usf-todo.md` with current evidence, not speculative completion claims.

## Review Focus

- Cube and Box geometry must retain the same local coordinates, extents, mesh winding, and accepted chart bounds.
- Sphere geometry helpers must not silently change mass-field sampling or the physical definition of a uniform sphere.
- Shape partition candidates remain mathematical; frustum filtering and resident chart allocation remain runtime-owned.
- Hyperbolic geometry stays distinct from Euclidean vector/shape assumptions while living under the unified math/geometry namespace.
- Workbench drawing remains downstream and must not become a dependency of the geometry API.

**Boundary ruling:** Pure math values remain independent of `usf-core`, while a
math/geometry library may depend on Core to implement reusable Field behavior.
Core does not depend on that library. This pass keeps the code in the existing
POC crate and does not add a package boundary before multiple consumers justify
one.

---

### Task 1: Source-side math tree

**Files:** `crates/usf-poc/src/math.rs`, `crates/usf-poc/src/geometry.rs`, `crates/usf-poc/src/geometry/hyperbolic3.rs`, `crates/usf-poc/src/lib.rs`, new `crates/usf-poc/src/math/` modules.

- [x] Move `Vec3` into `math/` without changing numerical behavior; expose the operations used by content through the public `math` surface.
- [x] Establish `math::geometry`; move hyperbolic geometry beneath it while preserving its independent model boundary.
- [x] Add source-owned `Cuboid3`, `Sphere3`, `OrientedBox3`, and `TriangleMesh3` types with the validity, containment, bounds, frustum, and mesh operations exercised by current Cube/Box/Sphere use.
- [x] Run `cargo check --locked -p usf-poc -j 2`.
- [x] Commit this structural slice (`e14244f`).

### Task 2: Shape and Field ownership

**Files:** `usf-content/geometry/CubePartition.geometry.rs`, `CubeSurfacePartition.geometry.rs`, `fields/Box.field.rs`, `phenomena/Cube.phenomenon.rs`, `runtime/cube/editing.rs`, `runtime/cube/surface_chunks.rs`, new `Cube.geometry.rs` and `Sphere.geometry.rs`.

- [x] Put Cube/Sphere shape data in focused content files backed by source-owned geometry types.
- [x] Move box containment and mesh construction out of `Box.field.rs`; keep `BoxProcedure` responsible only for Box Field contribution data and sampling semantics.
- [x] Change Cube manifestation and edits to consume geometry/semantic input directly instead of calling a Box Field procedure.
- [x] Move cube surface patch mathematics and its geometric region type behind `math::geometry`; keep frustum culling, chart ID allocation, and resident patch publication in runtime.
- [x] Make patch subdivision count an explicit input to reusable partitioning rather than an implicit fixed algorithm constant.
- [x] Remove old content files once all callers use the new owners.
- [x] Run `cargo check --locked -p usf-poc -j 2`.
- [x] Commit the ownership change with the final integration slice.

### Task 3: Repository coherence and record

**Files:** `crates/usf-poc/src/usf_content/geometry.rs`, `docs/USF-Living-Research-Map.md`, `docs/usf-todo.md`.

- [x] Make content module wiring match the new shape files and remove obsolete aliases/path imports.
- [x] Record what is implemented and explicitly list remaining multiscale/rendering limitations.
- [x] Run `cargo check --locked -p usf-poc -j 2` and inspect the final diff for geometry ownership, stale paths, and accidental behavior changes.
- [x] Commit the final integration slice (`9dcb669`) and push the branch.
