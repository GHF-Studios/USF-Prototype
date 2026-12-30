# SDD ledger — plan: docs/superpowers/plans/2026-12-30-one-cube-scale-refinement.md

## Pre-flight

- Current branch: `usf-multiscale-worlds-and-compositor`, based on `usf-poc-ecs-integration`.
- Starting working tree was clean. Existing branch commits are preserved.
- User authorized proceeding with the recommended one-canonical-cube/surface-partition direction and asked to address the connected problems, not merely tune the old path.
- User requested LOC control. The plan replaces old generation and scenario behavior rather than adding a parallel framework.
- User's testing direction forbids casual test growth. This pass will not add tests or run `cargo test`; it will use documented invariants, `cargo check`, and interactive inspection.
- The ignored `.superpowers/sdd` workspace is not writable through the shell sandbox, so the ledger is tracked beside the plan instead.
- Shared-interface preflight: completed. The proof uses the existing `PocScaleDomain`, chart snapshots/mappings, `SpatialGeometrySnapshot`, and the nested depth/stencil compositor. Dynamic resident chunks can be projected through the existing chart-mapping snapshot contract; no Core extension is needed for the planned geometry work.

## Rulings

- Ruling: Treat the user's “address those 17 quintillion problems” as authorization to take the recommended approach and proceed without another design-choice pause — the user explicitly asked for autonomous work and accepted the direction instead of choosing a different option — cost if wrong: implementation may encode an unstated preference, mitigated by the source-backed spec and this ledger.
- Ruling: Remove the alternate cube scene variants during the proof pass — they preserve the rejected fractal/attached-cube model and make the scenario inventory harder to read — cost if wrong: useful non-acceptance experiments are lost; the pre-pass branch commits remain recoverable.
- Ruling: Remove the one-off `CubeSceneKind` wrapper too — there is only one cube scenario, so the wrapper duplicates the POC scenario catalog without adding a choice — cost if wrong: future cube experiments need an explicit scenario addition, which is clearer than restoring a misleading geometry enum.

## Tasks

- Task 1: complete in source. One authored S+35 root and 71 adjacent scale domains remain; the duplicate S0 root and four alternate cube variants are removed.
- Task 2: complete in source. `CubeSurfacePartitionKernel` uses stable face/tile addresses, shared lower/upper tile-bound calculations, bounded parent-chart regions, frustum intersection, and scale ratios read from adjacent `ScaleSpacetime` domains. Numeric continuity and rendering still need interactive proof.
- Task 3: complete in source. The 1,193-line generation module set, schedule, canonical child materialization, tombstones, and global cap are removed. `CubeSurfaceResidency` retains presentation-only geometry and mappings along the active chart path; it does not touch the root Phenomenon, Semantic State, or Field. Patches are rebuilt from the accepted root Box procedure after edits, and residency is cleared after root/procedure removal.
- Task 4: code changed. Finer-scale entry now keeps the affine-transformed camera pose instead of calling `focus_extent`; reverse navigation already uses the inverse transform. Interactive traversal and pose preservation remain unverified.
- Task 5: not visually verified. The existing depth/stencil compositor is unchanged and the current cube patch output has not been exercised in the workbench.
- Task 6: crate-source diff removes 1,971 net lines at the current checkpoint (2,645 tracked deletions and 674 total additions, including 456 lines in four new source modules). The live POC invariants and `usf-todo.md` no longer describe the removed recursive path as current. The All-scales observer forwards the requested scale floor, builds geometry in one ECS projection instead of repeating that walk for each scale, and reads Fields without cloning their indexes. `cargo check -p usf-poc -p usf-runtime-workbench-ui` passes with the observer changes; scoped formatting and whitespace checks pass. Remaining: workbench traversal/render validation and branch integration decision.

## Follow-up cleanup checkpoint (30 December 2026)

- `UniverseComposition::install` now installs both gravity and authored geometry into the same `WorldMut`; the host no longer performs a second geometry installation. This closes the direct geometry-only composition gap. Geometry setup is still inline during installation rather than part of a general fallible prepare phase; current validation/classifier assumptions make that path infallible, so no transaction framework was added.
- All-scales observation now creates shared Universe metadata once and appends gravity projections directly. It no longer creates a full Universe snapshot for each gravity scale and merges it, eliminating duplicate scale/clock metadata construction; the refactor removed 57 lines and added 33 (24 fewer net) in `runtime/observation.rs`.
- The runnable workbench now opens `CosmicCube` at its authored default S+35 view. The gravity and nested-scale scenes remain selectable. This makes the acceptance scene directly reviewable at launch, but is not evidence that the scene renders or traverses correctly.
- Cube view service now skips an identical consecutive `ViewDemand` after checking that the root procedure still exists. Changed demand retains only the active chart ancestry and reuses stable patch-address IDs; it no longer clones the full previous residency set. Content edit/materialize/remove paths clear the demand key. This avoids repeated paused-redraw preparation but has not been measured interactively and does not establish a performance target.
- `cargo check --workspace -j 2` passed after composition-install consolidation; `cargo check -p usf-poc -p usf-runtime-workbench-ui -j 2` passed after observation consolidation. No tests were added or run. The real GUI could not be captured: the isolated virtual display capture failed to open X display `:99`, and the initialized CUA surface has separately failed from local kernel asset quota pressure. Interactive all-70-scale proof remains outstanding.
