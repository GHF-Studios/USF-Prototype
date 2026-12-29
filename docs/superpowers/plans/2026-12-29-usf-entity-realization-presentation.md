# USF Entity, Realization, and Presentation Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Make the cube POC distinguish stable logical Phenomena, scale-local realizations, and view-only projections while preserving bounded local geometry and existing gravity behavior.

**Architecture:** Keep `PhenomenonId` as logical identity and add a separate stable realization identity to the backend-free observation contract. The POC stores logical Phenomena once, stores scale-local realization and semantic data separately, and exports scale relations and local geometry explicitly. The runtime workbench derives per-view projections from those observations; it never writes projection data back to simulation state.

**Tech Stack:** Rust workspace, `usf-core` snapshot contracts, `usf-ecs`/`usf-app` ECS integration, eframe/egui runtime workbench.

**Spec:** `docs/superpowers/specs/2026-12-29-usf-entity-realization-presentation-design.md`

## Global Constraints

- Keep USF Core backend-free and add only identity/observation contracts required by the POC.
- Keep cube meanings, realization relations, and synchronization policy in POC content/runtime.
- Keep presentation projection view-owned and non-authoritative.
- Keep local geometry bounded; never compose scale ratios into an unbounded global floating-point coordinate.
- Preserve host tick cadence and existing gravity behavior.
- Do not add tests unless specifically requested; verify with formatting, workspace compilation, and focused interactive inspection where available.

## Review Focus

- Same logical Phenomenon at multiple scales: each realization must remain distinguishable in observations and edits.
- Multiple realizations at one scale: keys and projection selection must not collapse them by Phenomenon ID alone.
- Missing or disconnected scale mappings: a view must omit or clearly isolate them, not invent physical adjacency.
- Extreme scale separation: projection must remain finite and bounded and must not mutate canonical state.
- Existing gravity snapshots: they must remain representable without requiring cube-specific realization data.

---

### Task 1: Add explicit realization identity to generic observations

**Files:**
- Modify: `crates/usf-core/src/phenomenon.rs`
- Modify: `crates/usf-core/src/lib.rs`
- Modify: `crates/usf-core/src/runtime.rs`
- Modify: POC snapshot construction sites in `crates/usf-poc/src/runtime/`

**Interfaces:**
- Produce `RealizationId`, a stable opaque `u64`-backed identity distinct from `PhenomenonId`.
- Add `Option<RealizationId>` to `PhenomenonSnapshot`, `SemanticStateSnapshot`, and `SpatialGeometrySnapshot`. `None` means the content does not expose a distinct scale-local realization identity.
- Keep logical relations keyed by `PhenomenonId`; realization relations remain separately available as content-authored mappings.

- [x] Add the Core identity wrapper and re-export without introducing a Bevy dependency.
- [x] Update all snapshot constructors; leave existing non-cube content at `None`.
- [x] Add realization identity to cube geometry and semantic/phenomenon observations in Task 2.
- [x] Run formatting and the locked workspace check.

### Task 2: Separate cube logical Phenomena from scale-local realization entities

**Files:**
- Modify: `crates/usf-poc/usf-content/phenomena/Cube.phenomenon.rs`
- Modify: `crates/usf-poc/usf-content/universes/Cubes.universe.rs`
- Modify: `crates/usf-poc/src/runtime/cube_universe_state.rs`
- Modify: `crates/usf-poc/src/usf_content/phenomena.rs` only if a module export is needed

**Interfaces:**
- Add a content-owned realization definition with `RealizationId`, logical `PhenomenonId`, scale, and local geometry/procedure.
- Add a POC ECS component that associates one realization entity with its logical Phenomenon and scale.
- Spawn one logical `Phenomenon<Cube>` entity per logical ID, and a distinct realization entity for each scale-local instance. Store accepted scale-local geometry state on a separate semantic-state entity linked to that realization.
- Preserve the existing `CubePhenomenonRelation` meaning for logical `part-of`/`refines` relations and make scale-to-scale realization mappings explicitly address the source and target realization IDs.

- [x] Define realization identity and mapping data in cube content, keeping all local geometry values in bounded chart coordinates.
- [x] Change ECS installation so repeated scale manifestations no longer duplicate `Phenomenon<Cube>` identity components.
- [x] Route edits by realization identity, not only `(PhenomenonId, scale)`; keep field procedure, accepted semantic state, and geometry update coherent for that realization.
- [x] Update observation builders to emit logical ID plus realization ID and preserve mapping provenance.
- [x] Run formatting and the locked workspace check.

### Task 3: Build stable, bounded per-view projections from realization mappings

**Files:**
- Modify: `crates/usf-runtime-workbench-ui/src/ui/visualization/providers.rs`
- Modify: `crates/usf-runtime-workbench-ui/src/ui/visualization/representations/canvas.rs`
- Modify: `crates/usf-runtime-workbench-ui/src/ui/viewport_ui.rs` only if the projection result needs viewport integration

**Interfaces:**
- Replace scale-only identity assumptions in geometry visualization with `(PhenomenonId, RealizationId, scale)` provenance.
- Add a view projection result owned by the workbench visualization layer: source realization, view-local projected vertices, visibility/clipping reason, and draw ordering.
- Use explicit realization mappings to place related geometry. Do not treat atlas offsets or `Transform` as world topology. Unmapped scales may remain separate in the composite overview.

- [x] Trace the existing `All`-scale path and route it through the projection builder while retaining the current selectable per-scale local-chart view.
- [x] Compose bounded adjacent mappings; reject invalid/non-finite results before drawing and report an omission reason.
- [x] Keep projection, visibility, and draw order in workbench presentation; projection changes emit no runtime commands.
- [x] Keep all-scales as observation scope, not as a fabricated scale domain.
- [x] Run formatting and the locked workspace check.
- [ ] Inspect the four cube scenarios and an existing gravity scenario interactively. The composite currently anchors in the coarsest mapped chart, so fine geometry may not be visible at that zoom.

### Task 4: Remove obsolete assumptions and document the seam

**Files:**
- Modify: `docs/superpowers/specs/2026-12-29-usf-entity-realization-presentation-design.md`
- Modify: `docs/usf-todo.md` only where current checklist wording contradicts the implemented seam
- Modify: affected cube/runtime modules identified by `rg` during implementation

- [x] Remove stale helpers that identify realization state only by logical ID where the new realization identity is available.
- [x] Document that chart conversion, world embedding/topology, and view projection are distinct, and state which POC layer owns each current mapping.
- [x] Review the final diff for unrelated edits, duplicate state ownership, UI authority over simulation, and accidental gravity/tick changes.
- [x] Run formatter, `git diff --check`, and `cargo check --locked --workspace`.
- [ ] Commit the coherent entity/realization/projection change on the existing feature branch.

