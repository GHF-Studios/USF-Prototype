# USF POC Field-First Redesign Implementation Plan

> **Direction superseded in part (28 December 2026):** this plan's initial-field-only starting assumption is no longer current. The POC now supports explicit cross-layer creation alongside Field-originating input, and initial Phenomena are removable. See [the cross-layer design](../specs/2026-12-28-usf-cross-layer-transition-authoring.md) and [`docs/usf-todo.md`](../../usf-todo.md). This file remains implementation history for the field/procedure and publication work.

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task.

**Goal:** Replace the PointMass-first gravity demo with a field-first POC whose temporary Mass Field procedures are classified into accepted Semantic State, materialized as Phenomena in one transition, and then sustained and evolved through change-focused updates.

**Architecture:** Keep `usf-core` ECS-independent and use the existing `usf-ecs` / `usf-app` substrate. The POC owns its root Field baselines, bootstrap contributions, classifiers, semantic types, kernels, materialization rules, and accepted transition; the workbench remains a consumer of POC/Core observations and commands.

**Tech Stack:** Rust, `usf-core`, `usf-ecs`, `usf-app`, current eframe runtime workbench.

**Spec:** `docs/superpowers/specs/2026-12-28-usf-poc-field-first-redesign-design.md`

## Global Constraints

- Keep the scenario at Scale 0 with two spherical mass sources.
- Every Field has a durable root baseline; the POC Mass baseline samples zero density and the Gravity baseline samples zero acceleration.
- A non-root contribution remains temporary until accepted Semantic State and a Phenomenon both back it.
- Required bootstrap classification and materialization happen in the initial transition; do not retain pending classifications across ticks. Fail fast if required state cannot be established.
- Removing an originating procedure removes its contribution; it does not revert to pending.
- Do not add a generic registry, graph authoring, reflection, generalized relation lifecycle, or new universal participant contract.
- Keep `usf-core` ECS-independent. Make only the required runtime-contract correction: Field contribution operations identify procedures, not source Phenomena.
- Do not add automated tests. Preserve or write concise invariant documentation only where it guards a real transition rule.
- The simulation is change-focused; workbench observation snapshots are allowed, full-domain snapshot comparison is not the normal update mechanism.
- Keep the runtime workbench usable. Do not redesign its overall UI in this pass.

## Review Focus

- Bootstrap procedure cannot be classified/materialized in the first accepted transition: fail fast without publishing a partial Universe.
- A contribution loses its originating procedure: its Field contribution is removed, with linked accepted state handled in the same authored transition.
- A Field has no non-root contributions: its root baseline still samples correctly.
- Gravity changes the source procedures: gravity samples the Mass Field procedure representation, not a workbench grid or a PointMass collection used as a parallel source of truth.
- A runtime command edits a visible Phenomenon: the POC resolves that edit through its accepted Semantic State and publishes the corresponding Field/Phenomenon changes together.

---

## File ownership map

- `crates/usf-poc/usf-content/fields/Mass.field.rs`: zero-density baseline, Mass contribution data, and analytical Mass sampling.
- `crates/usf-poc/usf-content/fields/Gravity.field.rs`: zero-acceleration baseline and Gravity Field derived from Mass procedures.
- `crates/usf-poc/usf-content/classifiers/Mass.classifier.rs`: one-transition recognition from Mass Field procedures to spherical-mass classification.
- `crates/usf-poc/usf-content/semantic_states/SphericalMass.semantic_state.rs` (new): accepted sphere classification and its stable subject identity.
- `crates/usf-poc/usf-content/phenomena/PointMass.phenomenon.rs`: Phenomenon components/materialization derived from accepted spherical-mass state.
- `crates/usf-poc/usf-content/kernels/Gravity.kernel.rs`: gravity sampling/evolution against current Mass procedures.
- `crates/usf-poc/usf-content/classifiers/Orbit.classifier.rs` and `semantic_states/Orbit.semantic_state.rs`: retain orbital classification as a distinct semantic result; do not let it rewrite physical state on entry.
- `crates/usf-poc/usf-content/universes/POC.universe.rs`: typed authored groups, explicit Scale 0, root Fields, two bootstrap procedures, and mechanism configuration. Remove Phenomenon-owned initial mass records and the MassFieldSources relation as the Mass Field source of truth.
- `crates/usf-poc/src/ecs_integration/mod.rs` and `src/runtime/transition*.rs`: POC installation, system registration, change preparation, destination preflight, and one accepted publication boundary.
- `crates/usf-poc/src/runtime/commands.rs`: route runtime edits through accepted Semantic State, then derive Field procedure and Phenomenon changes.
- `crates/usf-poc/src/runtime/observation.rs` and related projection modules: observe the accepted authored state for the workbench; never construct or rebuild authoritative Fields.
- `crates/usf-poc/src/orbit/` and `src/fields/`: retain only algorithms that still have a clear owner after the field-first transition; remove forwarding/reconstruction paths made redundant by authored content.
- `crates/usf-poc/src/usf_content/`: keep only module-path declarations that include the separate `usf-content/` authored files.
- `crates/usf-core/src/runtime.rs`: express Field contribution identity without source-Phenomenon membership.
- `crates/usf-runtime-workbench-ui/src/ui/pages/fields.rs`: display procedure IDs/payloads and remove them by procedure identity.

## Task 1: Make Mass Field procedures the authored bootstrap state

**Files:**
- Modify `usf-content/fields/Mass.field.rs`
- Modify `usf-content/universes/POC.universe.rs`
- Modify `crates/usf-core/src/runtime.rs` to replace the `source_phenomenon_id` request/observation contract with Field procedure identity.
- Modify `crates/usf-runtime-workbench-ui/src/ui/pages/fields.rs` to render and remove Field procedures by their own IDs.
- Modify `usf-content/relations/MassFieldSources.relation.rs` only if removing it requires a compile-safe staged deletion; otherwise delete it and its module declaration.
- Modify the corresponding `src/usf_content/*.rs` module declarations.

**Interfaces:**
- `MassField` owns a zero-density root baseline plus identified analytical spherical procedures.
- The POC Universe declares the two initial procedure values directly. It does not declare initial PointMass Phenomena or a relation selecting Phenomena into the Mass Field.
- Core's runtime exchange carries a contribution identity and inspected payload; it has no source-Phenomenon membership contract.
- Sampling at any finite 3D address returns baseline plus the contributions whose domains contain that address.
- Stable source identity is carried by the procedure so the next task can produce matching accepted Semantic State and materialization without claiming the Field contains a Phenomenon.

- [x] Replace the Mass Field's source-Phenomenon membership with an identity for each Field procedure.
- [x] Add the explicit zero baseline and make an empty procedure set sample to zero.
- [x] Change `PocContent` and `PocUniverseDefinition` to author the two temporary sphere procedures instead of `PointMassBody` values and `MassFieldSources`.
- [x] Validate procedure identities and numerical inputs at composition time; fail the definition construction on malformed required bootstrap input.
- [x] Remove the source relation path and replace source-Phenomenon-based runtime Field contribution operations with contribution-identity operations.
- [x] Compile the workspace and inspect the resulting content definition for a direct, readable Field-first authoring path.

## Task 2: Classify procedures into accepted spherical-mass Semantic State and materialize Phenomena

**Files:**
- Modify `usf-content/classifiers/Mass.classifier.rs`
- Create `usf-content/semantic_states/SphericalMass.semantic_state.rs`
- Modify `usf-content/phenomena/PointMass.phenomenon.rs`
- Modify `usf-content/universes/POC.universe.rs`
- Modify `src/ecs_integration/mod.rs`

**Interfaces:**
- Mass classification consumes an identified Mass procedure, not `PointMassState`.
- Accepted spherical-mass Semantic State contains the data required to materialize the PointMass and its supported physical properties.
- Initial install performs classification and materialization as one transition. No pending state survives to the next tick.
- The resulting Phenomenon uses the stable identity associated with the classified procedure; the Field procedure remains distinct storage/representation.

- [x] Define a typed `SphericalMass` accepted Semantic-State value and subject carrying the procedure's stable logical identity and all sphere/kinematic values required by the POC.
- [x] Rework `MassClassifier` to validate and classify the procedure into that complete semantic value in one call.
- [x] Materialize `Phenomenon<PointMass>` plus its independently stored properties from the accepted Semantic State.
- [x] Install the Mass Field, accepted mass Semantic State, and corresponding Phenomena in one POC-owned setup transition using `usf-ecs`.
- [x] Make failure to classify an authored bootstrap procedure fatal before runtime installation; do not publish a partial Universe.
- [x] Remove initial `PointMassBody` data as an independent authored source.
- [x] Compile and confirm inventory/installation both describe the new Mass classifier, semantic state, Field, and Phenomenon.

## Task 3: Drive Gravity and orbital classification through the Field-first state

**Files:**
- Modify `usf-content/fields/Gravity.field.rs`
- Modify `usf-content/kernels/Gravity.kernel.rs`
- Modify `usf-content/classifiers/Orbit.classifier.rs`
- Modify `usf-content/semantic_states/Orbit.semantic_state.rs`
- Modify only the necessary algorithms in `src/orbit/` and `src/fields/`.

**Interfaces:**
- Gravity Field construction/evaluation consumes Mass Field procedures directly; no grid is the source of truth.
- Gravity evolution reads accepted spherical-mass Semantic State and emits changes to those states/procedures, not a replacement authoritative PointMass vector.
- Orbital classification remains separate from physical evolution and preserves current position/velocity when semantic model classification changes.

- [x] Make the Gravity Field's empty baseline return zero acceleration and derive arbitrary-address samples from current Mass procedures.
- [x] Reuse the current gravity law while changing the defining source path to authored/accepted Mass procedures rather than a Phenomenon-membership relation.
- [x] Change the gravity transition to compute from accepted mass semantic values and emit per-identity procedure/semantic Upsert or Remove changes. The derived Gravity Field builds a spatial hierarchy from those procedures; nearby cells are exact and distant cells may be aggregated under its Barnes–Hut opening criterion.
- [x] Keep orbit detection as classification with retained evidence and preserve live body state on classification entry.
- [ ] Remove redundant orbit/field helpers that only exist to reconstruct canonical Mass Field input from all Phenomena.
- [x] Compile after each coherent content slice; add no tests.

## Task 4: Make the POC transition apply explicit changes coherently

**Files:**
- Modify `src/ecs_integration/mod.rs`
- Modify `src/runtime/transition.rs` and `src/runtime/transition_fields.rs`
- Modify `src/runtime/commands.rs`
- Modify `src/runtime/observation.rs`, `src/runtime/semantic_state_projection.rs`, and `src/runtime/trajectory_observation.rs` only as required by the new accepted state.
- Restructure/delete overlapping `src/runtime/`, `src/orbit/`, and `src/fields/` modules where tasks 1–3 leave redundant ownership.

**Interfaces:**
- One POC-authored transition prepares typed changes to Field procedures, accepted Semantic State, Phenomenon components, and mechanism memory.
- It validates all destination entities/components before the first accepted-state write, then publishes those changes together.
- Failed transitions publish none of the prepared changes. Bootstrap inability to complete the first recognition/materialization is fatal; later invalid runtime commands return the existing runtime error contract.
- Simulation updates operate over live accepted state and explicit changes. Full observations are read-only projections only.

- [x] Replace parallel participant candidate lists and publication-time identity diffing with a typed POC change set for procedure additions/removals/edits, semantic updates, and materialization updates. The orbit solver still returns the complete candidate body set because the current gravity interaction computes over that set.
- [x] Keep computation over the physically affected source set and do not claim constant-time incremental gravity.
- [x] Make procedure removal and linked Semantic-State/Phenomenon effects part of the same accepted change.
- [x] Route PointMass edits from runtime commands through the associated accepted `SphericalMass` Semantic State and have the POC derive the Field procedure and Phenomenon changes.
- [x] Ensure workbench observation projects the accepted Field procedures and semantic/phenomenon state without authoritatively rebuilding any of them.
- [ ] Delete duplicate, unreferenced, or perspective-overlapping helpers and keep the surviving module path aligned with each responsibility.
- [x] Compile and review the change flow from command/kernel through accepted state to observation.

## Task 5: Verify the runnable POC and document its actual boundary

**Files:**
- Modify `usf-content/universes/POC.universe.rs` or a focused POC architecture note only if needed to document invariants at their owner.
- Modify runtime workbench adapter code only if its existing Core contract needs to display the new POC observations or express supported commands.

- [x] Run `cargo check --workspace --offline` using the installed Rust toolchain.
- [ ] Launch the existing runtime workbench and inspect the default two-body scene; verify motion changes the accepted state and the Mass/Gravity Fields remain sampleable through the POC contract.
- [x] Verify in code that runtime edits target accepted semantic state and are reflected by Field procedures and Phenomenon observations.
- [x] Keep broad workbench visual changes outside this POC pass.
- [x] Record precisely which no-skip, authority, and lifecycle rules are enforced by this POC and which remain content policy rather than Core-wide guarantees.

