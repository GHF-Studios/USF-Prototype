# Runtime Camera Tracking and Selection

> **Status:** Historical design note. The current branch mirrors active focus
> through `ObservationContext` while retaining page-local selection memory;
> the “selection stays out of ObservationContext” constraint below no longer
> describes the implementation. See `docs/usf-todo.md` §6 and the Living
> Research Map's workbench request and selection lifetime review for current
> behavior and the unresolved realization-focus scope.

## Intent

Make viewport camera behavior and selection consistent across runtime-workbench tabs. A selected Phenomenon or Semantic State can be tracked while its live spatial extent changes, and viewport picking should select the domain item shown by the active tab.

## Goals

- Add distinct shared Camera and Selection toolbar menus.
- Enable selected-subject tracking by default.
- Keep tracking through orbit and zoom; release tracking on manual pan or free-fly translation.
- Route Semantic State viewport picks from Phenomena to related semantic states using snapshot `subject_ids`.
- Select a single match directly; show a chooser for multiple matches; preserve only the Phenomenon selection when no semantic state matches.

## Constraints and non-goals

- Camera and selection remain workbench-owned; no USF Core or POC changes.
- Preserve existing viewport gestures, view projections, and selection model outside the semantic viewport routing.
- Do not add tests or dependencies.
- Selection does not imply semantic ownership or authority.

## Approach

Use shared toolbar controls, a semantic selection in the workbench's `SelectionState`, and a small camera tracking target in each `ViewState`. Resolve target extents from the current `UniverseSnapshot` so tracking follows simulation updates. Keep semantic selection out of `ObservationContext`, which is passed into content observation. The Semantic State page routes viewport picks through `subject_ids` and exposes disambiguation only when a picked Phenomenon is associated with more than one semantic value.

## Open implementation details

Reuse existing shared UI and snapshot contracts. Keep target resolution and menu actions local to the runtime workbench; do not broaden `ObservationContext` into a general selection ontology.
