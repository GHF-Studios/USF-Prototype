# Runtime Workbench Downstream Consolidation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans or superpowers:subagent-driven-development to implement this plan task-by-task. Steps use checkbox syntax.

**Goal:** Keep the existing orbital behavior while making the runtime workbench a coherent, generic consumer of Core definition inventory and POC observations, and reduce duplicated POC/UI code.

**Architecture:** Core and the POC remain authoritative for concepts and behavior. The POC adapter projects definition and runtime state through the existing app integration protocol. UI pages derive labels, inspectable properties, and renderable values from that protocol instead of recognizing POC type IDs or Rust records. Core changes are limited to a concrete missing USF contract, not workbench or inspection needs.

**Tech Stack:** Rust, Bevy ECS 0.20, eframe/egui 0.38, existing `usf-core` DefinitionInventory and runtime-workbench exchange types.

**Spec:** `docs/USF-Changeset-Checklist-Review.md`, `docs/USF-Living-Research-Map.md`, and the user’s latest direction: preserve orbit behavior; keep the UI downstream; treat UI and POC simplification as coupled work.

## Global Constraints

- Preserve the current Scale 0 two-mass gravity and orbit behavior.
- Keep POC content separate from UI layout and widgets.
- Do not add tests or run existing tests.
- Do not grow Core to host UI, serialization, or workbench exchange contracts.
- Prefer deleting duplicated paths over adding generic frameworks without current consumers.
- Keep the work on `main`, preserve unrelated changes, and use focused commits.

## Review Focus

- Missing or malformed definition metadata must not panic or silently bind the wrong property.
- UI selection must survive ordinary observation refreshes and clear when its target is removed.
- Orbital trajectories and live orbital-element editing must remain available through generic values.
- Unsupported commands must not be presented as working controls.
- Field address/value rendering must remain content-described and preserve sample errors.

---

### Task 1: Carry authored inventory into the runtime session

**Files:** `main.rs`, `ui/mod.rs`, `ui/runtime.rs`, `ui/session.rs`, and `runtime_api/mod.rs` only if a narrow adjustment is required.

- [x] Pass `DefinitionInventory` from the selected `UniverseDefinition` into the workbench app at startup.
- [x] Keep runtime state observation and definition inventory distinct; remove it from the mutable session.
- [x] Confirm workspace/example compilation; inventory is passed as immutable app definition data.

### Task 2: Remove POC knowledge from visualization providers

**Files:** `ui/visualization/providers.rs`, `ui/visualization/mod.rs`, `ui/visualization/representations/mod.rs`, and focused caller updates.

- [x] Replace PointMass-specific provider decoding with property-driven world-point/vector projection from `PhenomenonSnapshot` values.
- [x] Remove the viewport's OrbitalElements-specific record decoder; preserve trajectory/geometry display through existing trajectory snapshots.
- [ ] Generate provider choices from observed fields, Phenomenon properties, computed samples, and trajectories rather than a fixed POC menu.
- [x] Remove the unused Phenomena dataset variant and duplicate PointMass decoding branch.
- [x] Compile the workbench and inspect the existing gravity comparison output; generic UI rendering still needs a launched-window review.

### Task 3: Make inspection and editing follow authored definitions

**Files:** `ui/pages/fields.rs`, `ui/pages/phenomena.rs`, `ui/pages/semantic_state.rs`, `ui/pages/value_editor.rs`, and `ui/runtime.rs`.

- [x] Drive Phenomenon and Field labels from `DefinitionInventory`; expose only content-accepted Semantic State properties as editable.
- [x] Render Semantic State as its declared record and subjects; retain generic typed edits without page-specific orbital parsing.
- [x] Use authored Phenomenon and Field inventory descriptions in their inspectors.
- [ ] Keep Field membership, sample probing, and value inspection in one consistent selection/command flow.
- [x] Hide Semantic State edit controls for observed values the active content does not accept.
- [ ] Remove duplicated page-local parsing, selection reconciliation, or mutation feedback only where a shared path already serves the actual content.
- [ ] Compile and confirm the two-mass runtime app starts and key selection/edit/orbit paths remain exposed.

### Task 4: Reconcile the POC adapter and record the boundary

**Files:** `poc_runtime/*.rs`, `crates/content/usf-poc/INVARIANTS.md`, `docs/USF-Changeset-Checklist-Review.md`, and `docs/USF-Living-Research-Map.md`.

- [x] Validate full-record Semantic State updates in the POC adapter while keeping non-editable properties read-only, without moving app protocol or widgets into content.
- [x] Remove dead alternate graph plumbing and POC adapter scale loops for uninstalled scales.
- [x] Route Mass Field membership changes through the shared POC transition validation/publication path.
- [x] Remove unused generated runtime composition-inspection metadata while preserving build-time graph validation and Rust registration generation.
- [x] Share the duplicated read-only `InspectableValue` rendering while retaining the distinct editable Semantic State and Field paths.
- [x] Build one candidate Mass Field and pass that exact Field instance to the gravity Kernel in definition validation and runtime replacement.
- [x] Remove the duplicate cached GravitySettings value from runtime state; use the retained GravityDefinition as its source.
- [ ] Keep orbit classification, model handoff, trajectory generation, and gravity evolution authored in the POC.
- [x] Update the living map and changeset checklist with actual contracts, remaining gaps, and current LOC.
- [x] Run workspace/example compilation and the existing 240-tick gravity comparison; no tests were run.
