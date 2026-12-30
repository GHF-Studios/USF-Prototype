# One-Cube Scale Refinement Proof

## Purpose

Make the smallest convincing multiscale geometry proof in the existing POC: one static, non-fractal cosmic cube authored at S+35, inspected through bounded local charts down to S-35. This is the acceptance gate for the current multiscale branch. Gravity, orbits, cube fractals, and additional universes are not prerequisites.

## Owner-directed requirements

- The POC still has one Universe. The proof is one scenario in that Universe, not a second CubeUniverse or another POC.
- There is one canonical cube object. Finer geometry represents bounded regions/partitions of that object; it must not be a repeated stack of smaller cube objects or six attached cubes.
- Scale labels cover every integer from S+35 through S-35. S+35 is the coarse/root chart; S-35 is the finest chart. One local unit at S*s* represents 10^s metres.
- The observer can start at S+35 and navigate or zoom through every adjacent scale to S-35, then reverse to S+35. Coordinate changes stay bounded in the active local chart.
- Surface/mesh refinement preserves the same underlying cube geometry. Neighboring chunks share exact boundary positions and do not leave cracks, overlaps, or duplicate faces.
- Nested finer representations enter through mapped apertures and are correctly depth/stencil composed. A visible child replaces the corresponding parent region for presentation.
- Camera frustum, anchor, and scale floor are demand inputs. POC content owns the domain-specific decision about which stable regions those inputs request.
- Canonical geometry, semantic state, and Phenomenon membership do not depend on camera traversal or view-service order. View demand can affect only explicitly view-scoped chunk preparation/residency.
- The Bevy-hosted tick cadence does not change. View servicing is not a simulation tick and cannot advance simulation state.
- Existing branch work is preserved and the research map, checklist, and invariants document the decisions and evidence.

## Proposed implementation direction

Keep the cube's canonical extent and geometry definition independent of its rendered chunks. Build a deterministic, content-owned partition path in bounded chart coordinates. A stable chunk key is derived from the authored cube region, scale, and local partition address, never from discovery order. The POC's Bevy geometry service translates a view demand into chunk requests using the cube content's partition rule; it maintains only the requested prepared/resident set, with deterministic prioritization and a coarse parent available until replacement chunks are ready.

Use the existing chart mapping and nested depth/stencil compositor where its contracts fit. Replace the six-face attachment semantics and the current behavior that publishes view-discovered chunks as canonical Phenomena, Semantic States, Field procedures, relations, and mappings. Keep the rendering path downstream of the accepted cube definition and POC-owned geometry data.

## Code-size and complexity constraint

- Replace the existing six-face path; do not keep both implementations active behind scenario switches merely to avoid deleting the old model.
- Reuse bounded chart transforms, existing POC schedules, and the depth/stencil surface renderer where their current contracts fit. Do not introduce a general terrain engine, arbitrary geometry DSL, or a new universal chunking framework to prove one cube.
- Remove dead cube-generation state and helpers as their responsibilities move to deterministic chunk addressing/residency.
- Record code-line counts for the touched POC geometry and renderer areas before and after the pass. Prefer a net reduction; where correct chunk continuity needs additional code, state the precise tradeoff rather than hiding it in abstraction layers.

## Current source facts motivating the change

- `CubeContent::scenario(CosmicSolid)` currently creates scales S0 through S+35, two realizations for the same logical cube at S+35 and S0, and no refinement below S0. `CubeSceneKind::initial_scale` selects S0 for every cube scenario.
- `CosmicFractal` creates S+35 through S-35 but enables the six-face attachment kernel. That is a different geometric meaning from partitioning one solid.
- `CubeFaceGenerationKernel` returns six attached child cube regions. `PocUniverseState::service_generation_view` filters them by frustum, and `expand_generation_task` publishes admitted children into Field procedures, ECS entities, semantic state, and chart topology. The global generated-realization cap therefore makes accepted membership dependent on view-service order.
- Scale navigation follows adjacent chart mappings but `step` calls `focus_extent` after each transition, resetting the observer's framing to the child bounds instead of preserving the transformed local pose.
- The depth-surface renderer already has recursive nested stencil and depth composition and can remain the presentation foundation, subject to proving 71-level behavior and aperture/mesh continuity.

## Explicitly out of scope

- Fractal generation, attached cubes, terrain noise, non-cubic domains, portals, wrapping topology, non-Euclidean geometry, relativistic time, and physics.
- Changing the simulation tick rate or adding a new simulation domain.
- A general-purpose world-generation or chunking framework beyond what the cube proof demonstrates.
- Adding a new pile of tests. Document the invariants; use compilation and interactive inspection as verification, and add an automated test only if a specific invariant cannot be reliably checked otherwise.

## Acceptance evidence

The proof is not accepted by scale labels or chart counts alone. Evidence must show the one cube at S+35, each adjacent transition through S-35, bounded chart-local coordinates, stable geometry at shared chunk boundaries, correct nested visibility in perspective and orthographic view, reverse navigation, and unchanged simulation cadence. The UI must report the active scale/chart and the chunk residency must be repeatable for the same demand independent of service order.
