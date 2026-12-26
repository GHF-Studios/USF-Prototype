# USF Content and Runtime Reality Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task.

**Goal:** Make the POC Universe composition the one source for authored content, hosted runtime behavior, and truthful workbench observation, so new content follows a small Rust-first path.

**Architecture:** Keep content-specific types and algorithms in focused `usf-content/` Rust modules. Keep `POC.universe.rs` as authored configuration/composition and move Bevy installation/transition plumbing into the POC runtime adapter. Remove inspection inventory from Core lifecycle; let the hosted state expose descriptors from the exact retained Universe Definition. Preserve typed runtime identity, relationship, and mechanism facts through the host boundary; have UI pages project those facts without owning simulation meaning.

**Tech Stack:** Rust 1.97.0 (Vapor toolchain), Bevy ECS/App, egui/eframe, existing Core and workspace crates.

**Spec:** `docs/superpowers/specs/2026-12-25-usf-content-and-runtime-reality-design.md`

## User-directed refinement — 26 December 2026

The approved plan's original “same selected content-unit list” wording is superseded. Preserve the user's explicit preference for typed, homogeneous composition groups rather than a heterogeneous `PocContentUnit` enum/list. `PocContent` currently groups initial data/configuration, not executable modules. Inventory projection and hosted installation remain separately explicit Rust; document that gap rather than claiming the typed data structure guarantees agreement. Do not introduce fake entries for stateless algorithms. The identified `MassContribution` path and `PocTransitionState` ownership are part of the current implementation evidence. PointMass property/ECS-component decomposition remains open.

## Global Constraints

- `usf-core` remains backend-neutral; Bevy belongs to `usf-bevy-host`.
- Each Core `UniverseDefinition` declares its own unconstrained scale identity type and scale domains; the host may define scheduling semantics.
- POC concepts and simulation authority belong to `usf-poc`; presentation belongs to the workbench UI.
- The Universe explicitly composes content; compilation alone does not register it.
- Preserve the current Scale 0 gravity/orbital behavior; do not implement electrostatics or multiscale simulation.
- Do not add tests or restore deleted examples.
- Preserve all unrelated dirty and staged changes; do not reset, clean, or stage unrelated paths.
- Treat declaration, active runtime binding, execution/evidence, and accepted state as distinct facts.

## Review Focus

- The typed content groups, static inventory descriptions, and direct host installation are reviewed as separate facts; do not claim they cannot drift. Any future unification must use a real behavioral contract rather than a second descriptive list.
- Universe/context grouping does not acquire a fake Phenomenon identity.
- Semantic subjects retain their actual type and source Field relationship through observation and selection.
- Stateless and stateful mechanisms remain honestly distinct; a declaration alone is not shown as active execution.
- A failed POC transition leaves all currently covered accepted state intact and the UI reports that state rather than a partially published candidate.

---

### Task 1: Make one POC composition drive inventory and host installation

**Files:**
- Modify: `crates/usf-poc/usf-content/universes/POC.universe.rs`
- Modify: `crates/usf-poc/src/usf_content/universes.rs`
- Modify: `crates/usf-poc/src/runtime/gravity_poc.rs`
- Modify: `crates/usf-poc/src/lib.rs`
- Modify: callers in `crates/usf-runtime-workbench/src/main.rs` and `crates/usf-runtime-workbench-ui/src/ui/runtime.rs`

**Interfaces:**
- `PocUniverseDefinition` remains the user-facing authored configuration and initial-state constructor.
- Add one private or public-as-needed typed `PocComposition` assembled by the Universe definition. It owns/references the selected content definitions and provides `inventory()` plus `install(DefinitionContext)` from that same set.
- Remove parallel descriptor collection and independently selected install lists. Preserve one explicit composition point.

- [ ] Move Bevy installation and transition publication out of `POC.universe.rs` into a focused POC runtime adapter; keep the Universe file as authored scene/configuration.
- [ ] Remove `DefinitionInventory` from Core lifecycle and expose the definition inventory through `RuntimeAccess` from the exact definition retained by live state.
- [ ] Remove the separately supplied app inventory argument so the UI gets definitions through its hosted state/session.
- [ ] Update app construction to pass the composed definition/runtime boundary, not a separately authored inventory list.
- [ ] Remove now-unused composition adapters and imports without keeping compatibility re-exports.
- [ ] Review the authored file path from one existing content module through the Universe into installed runtime state.

### Task 2: Preserve canonical runtime identity and typed semantic subjects

**Files:**
- Modify: `crates/usf-bevy-host/src/runtime_interface.rs`
- Modify: `crates/usf-poc/src/runtime/observation.rs`
- Modify: `crates/usf-poc/usf-content/semantic_states/Orbit.semantic_state.rs` only if a narrow inspection projection is needed
- Modify: affected UI selection/inspector code under `crates/usf-runtime-workbench-ui/src/ui/`

**Interfaces:**
- Add host-neutral owned snapshot data for Universe identity/context and content-authored Semantic-State subjects. Subject data must preserve at least `Universe` and `Pair { source_field, pair }` for the POC.
- Keep `PhenomenonId` exclusively for actual Phenomena. A UI hierarchy/group row may reference Universe context but does not become a Phenomenon.
- Keep logical IDs stable; do not expose Bevy entity IDs.

- [ ] Replace the fake Universe Phenomenon snapshot and `UNIVERSE_ID` uses that serve only as UI grouping with an explicit Universe/context representation.
- [ ] Preserve Orbital Semantic State subject variant and its source Field across the runtime snapshot.
- [ ] Update selection/inspection resolution to use actual snapshot identity and typed subject values.
- [ ] Remove obsolete ID conversion and special-case glue.
- [ ] Record concise invariants beside the runtime boundary for logical identity and subject preservation.

### Task 3: Expose truthful mechanism and relationship runtime facts

**Files:**
- Modify: `crates/usf-bevy-host/src/runtime_interface.rs`
- Modify: `crates/usf-poc/src/runtime/observation.rs`
- Modify: `crates/usf-poc/src/runtime/gravity_poc.rs` and adjacent POC runtime modules as needed
- Modify: mechanism content files under `crates/usf-poc/usf-content/{classifiers,kernels}/`
- Modify: `crates/usf-poc/usf-content/fields/MassContributors.field.rs`
- Add: `crates/usf-poc/usf-content/relations/MassFieldSources.relation.rs`
- Modify: `crates/usf-poc/src/usf_content/` module adapters
- Add or update: `crates/usf-poc/INVARIANTS.md`

**Interfaces:**
- Runtime projection distinguishes authored mechanism definition, active POC binding, and current runtime result/evidence where the content actually has such data.
- Stateless Mass classification and Gravity Kernel behavior are not given fabricated retained state. The stateful Orbital Classifier exposes its actual persistence evidence/results.
- Relationships retain typed role and endpoints for the POC’s Mass Field contributors and Orbital Semantic State subject; avoid a universal relation registry unless the concrete path requires one.

- [ ] Trace one tick and each relevant user command through candidate preparation, validation, publication, and observation.
- [ ] Expose the active gravity/orbital execution facts from the same POC state that drives transition decisions.
- [ ] Project contributor membership and semantic subject as typed runtime relationships, not disconnected ID arrays.
- [ ] Move the contributor set into the relationship category and rename it for its actual Mass Field-to-Phenomenon role.
- [ ] Remove workbench-side authoritative Field rebuilding or other POC-specific interpretation found along this path.
- [ ] Document the accepted-transition and failure invariants in the POC invariant document.

### Task 4: Rebuild runtime navigation and inspection around the observed model

**Files:**
- Modify: `crates/usf-runtime-workbench-ui/src/ui/runtime.rs`
- Modify: `crates/usf-runtime-workbench-ui/src/ui/pages/{mod,fields,phenomena,semantic_state,scales}.rs`
- Modify: shared browser/inspector/selection/view modules only where required by the common projection
- Remove: page-local presentation paths made redundant by the shared runtime projection

**Interfaces:**
- Browser and inspector resolve through the same stable runtime IDs and typed relationships.
- Keep filtered task views only when they offer a distinct action or data scope. Avoid a one-tab-per-concept rule.
- Runtime controls request state changes through `RuntimeAccess`; the UI does not synthesize simulation state.

- [ ] Map every existing page to an actual user task and data source; remove duplicate or misleading page-local state.
- [ ] Present Universe context, actual Phenomena, Fields, Semantic State, mechanisms, and relationships using the shared projection.
- [ ] Make the two-mass POC inspectable end to end: the masses, Mass/Gravity Fields, orbital state/subject/evidence, Gravity Kernel, and contributor relationship.
- [ ] Fix the known Scale Field filtering bug by filtering on the Field snapshot’s scale, not sample address.
- [ ] Remove labels and controls that imply unsupported editing, active execution, or canonical hierarchy.
- [ ] Ensure each remaining view has one owner for selection and inspection identity.

### Task 5: Reconcile architecture docs and verify the actual changed surface

**Files:**
- Modify: `docs/USF-Changeset-Checklist-Review.md`
- Modify: `docs/USF-Pseudo-Architecture.md`
- Modify: `docs/USF-Living-Research-Map.md`
- Modify: `crates/usf-core/INVARIANTS.md` and `crates/usf-poc/INVARIANTS.md` only where current ownership/invariants changed

- [ ] Re-read every changeset row touched by the implementation and update status only from source evidence.
- [ ] Record new research-map evidence and keep unresolved Core semantics, broad relationship ontology, multi-writer arbitration, and later scenarios explicitly open.
- [ ] Review the complete diff against the preexisting staged and unstaged work to ensure unrelated edits were preserved.
- [ ] Run `cargo fmt --all -- --check`.
- [ ] Run `cargo check --locked --workspace --offline` using the Vapor Rust toolchain.
- [ ] Run `git diff --check` and inspect the resulting status/diff summary.
- [ ] Launch the runtime workbench if the desktop environment is available and inspect the actual two-mass observation; report separately whether visual review was possible.
- [ ] Do not claim tests or runtime success unless those actions were actually run.
