# Recursive Scale Worlds: Implementation Plan

> **Superseded plan:** This recursive-generation proposal predates the approved one-cube refinement proof. It is retained as design history, not as the active implementation sequence. Follow `docs/superpowers/plans/2026-12-30-one-cube-scale-refinement.md` and `docs/usf-todo.md` for current requirements.

## Stage 1 — Replace repeated cube authoring with recursive content

- Define the cube child rule as a focused content function: parent procedure + direct finer scale + stable seed/path -> six child procedures and bounded mappings.
- Give generated children stable path-based IDs and explicit parent/refinement relations.
- Keep full scale ancestry, but represent unchanged steps as pass-through; do not make six new siblings at each scale.
- Add a content-configured bounded generation frontier that materializes at most the authored work budget during each ordinary host transition; generation does not change host tick rate.
- Remove stale descendants when a parent is edited or removed; queue a surviving edited parent for deterministic regeneration from accepted geometry and the authored rule.

## Stage 2 — Expose nested render relationships

- Carry direct parent realization, bounded aperture region, and child-local chart relation into the workbench geometry dataset.
- Replace root-only flattened affine projection for composite surfaces with a recursive render tree; keep per-scale views local.
- Preserve existing surface vertex/triangle/edge representation and labels.

## Stage 3 — Add GPU aperture composition

- Request an 8-bit stencil buffer in the Glow native options.
- Group the surface batch by realization; rasterize the mapped region's actual parent-chart faces to produce aperture coverage.
- Depth-test aperture faces against the parent surface, then render finer surfaces through matching stencil coverage with a child-local depth range.
- Isolate depth between independent root charts and rebuild parent depth inside each aperture after its child chart, so siblings never compare unrelated local depth values.
- Preserve the selected current-scale floor in All mode and filter out finer geometry before building the render tree.
- Preserve scissor and UI composition boundaries; restore/leave GL state as expected by egui's Glow callback.
- Keep stencil nesting within the requested 8-bit buffer capacity and keep non-composite surfaces on the current depth path.

## Stage 4 — Reconcile docs and inspect

- Update the Living Research Map and USF checklist with what the prototype actually proves and the remaining limits.
- Verify focused formatting, locked workspace compilation, and clean diff checks. Do not add or run tests in this pass.
- Review the final change for authority leaks: viewport state must not drive POC generation; presentation transforms must not mutate accepted state.
