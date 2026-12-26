# USF Boundary and Authority Cleanse Implementation Plan

> **For agentic workers:** Implement natively in this session. Keep work on `main`, preserve existing uncommitted authoring changes, and do not add tests.

**Goal:** Make the POC's simulation tick a single POC-authored transition over its Phenomena, Semantic State, Fields, and gravity runtime bookkeeping, with one visible owner and a clear failure boundary.

**Architecture:** Keep `usf-core` backend-neutral. Make `usf-bevy-host` expose the typed ECS participant wrappers and the scale-update schedule as integration mechanisms, rather than providing several domain-shaped staged-system helpers. The POC Universe owns one Bevy system that builds and validates every candidate before publishing the affected participants; the workbench invokes the POC transition and observes the published result.

**Tech Stack:** Rust, Bevy ECS/App/Schedule already used by the workspace, `usf-core` contracts.

**Spec:** `docs/superpowers/specs/2026-12-24-usf-boundary-authority-cleanse-design.md`

## Global Constraints

- Keep `usf-core` backend-neutral and small; do not add a generic transaction or authority framework.
- Keep gravity and orbital transition rules in `usf-poc`; keep `App`, `World`, and schedule ownership in `usf-bevy-host`.
- Keep the workbench as a command/observation adapter; it must not rebuild authoritative Fields after an accepted tick.
- Preserve existing uncommitted content-authoring changes and do not stage or commit unrelated files.
- Do not add tests. Use compiler and existing runnable behavior only where available.
- Do not claim `Clone` guarantees isolated candidate state for interior-mutable payloads.

## Review Focus

- A failed Field build must leave Phenomena, Semantic State, gravity coordinator state, and hosted Fields at the prior accepted tick.
- A successful tick must publish Fields derived from exactly the candidate Phenomenon and Semantic State values it accepts.
- Missing or wrong-typed participant entities must fail before any candidate is published.
- A second scheduled system must not silently become an unordered second writer for the same POC transition participants.
- Commands that replace masses or source membership must use the same POC transition/publication boundary as a tick.

---

### Task 1: Make the Bevy host a direct integration surface

**Files:**
- Modify: `crates/integrations/usf-bevy-host/src/lib.rs`
- Modify: `crates/integrations/usf-bevy-host/src/field.rs`
- Modify: `crates/integrations/usf-bevy-host/src/phenomena.rs`
- Modify: `crates/integrations/usf-bevy-host/src/semantic_state.rs`

**Interfaces:**
- Expose the scale update schedule through a public schedule label and one `DefinitionContext::add_update_systems` method that accepts ordinary Bevy schedule configurations exactly once per Universe definition.
- Expose typed hosted Phenomenon, Field, and Semantic-State component wrappers with read/write accessors and stable USF identity/scale access; Bevy entity handles remain host-local.
- Keep host setup, entity creation, traversal, and `App` ownership inside this crate.

- [ ] Inspect and remove only host registration/storage APIs with no live workspace callers, including the competing `FieldResource<K>` storage path if its lack of consumers is reconfirmed.
- [ ] Make the existing hosted ECS wrapper types the only typed path used by the POC's scheduled transition; retain behavior needed by observation and direct runtime commands.
- [ ] Add one generic system-registration entry point for the host-owned scale schedule; reject a second registration call. Multiple systems must be composed explicitly inside the one Bevy schedule configuration, with ordering declared where writes conflict. Do not add a USF-level transaction abstraction.
- [ ] Ensure schedule registration exposes actual Bevy systems, not cloned `Vec<Phenomenon<T>>` domain callbacks with hidden publication behavior.
- [ ] Compile `usf-bevy-host` and dependent crates after this task.

### Task 2: Put the complete simulation transition in POC content

**Files:**
- Modify: `crates/content/usf-poc/usf-content/universes/POC.universe.rs`
- Modify: `crates/content/usf-poc/src/gravity_runtime.rs`
- Modify: `crates/content/usf-poc/src/gravity_runtime/fields.rs`
- Modify: POC-authored concept files only where their current typed accessors prevent the system

**Interfaces:**
- The POC registers one Bevy schedule configuration. Its gravity transition is the sole writer for the affected participant set; additional gravity/orbit mechanisms are composed by that owner rather than registered as competing state writers.
- The system reads the currently hosted typed participants, constructs candidate Phenomena, Semantic State, Fields, and coordinator state, validates the entire candidate, then writes all affected participants only on success.
- On failure, it records a typed POC transition error while preserving the previous accepted simulation participants and mechanism state.

- [ ] Replace the current callback that immediately updates staged Phenomena/Semantic State with a POC-owned Bevy system that has direct typed access to the POC participants it coordinates.
- [ ] Build both Mass and Gravity Field candidates from the same candidate Phenomenon state and contributor set used by the candidate orbit transition.
- [ ] Validate participant identity, scale, representation type, and field construction before the first state write.
- [ ] Publish the accepted Phenomenon values, Semantic State, Field representations, and coordinator state in the same exclusive Bevy system execution.
- [ ] Keep classification, orbital model selection, gravity evaluation, and transition failure meanings POC-owned; do not move them into the host or Core.
- [ ] Remove candidate/pending-step layers that become redundant after the single system owns preparation and publication.

### Task 3: Make the workbench adapter stop owning transition assembly

**Files:**
- Modify: `crates/apps/usf-runtime-workbench/src/poc_runtime/gravity_poc.rs`
- Modify: `crates/apps/usf-runtime-workbench/src/poc_runtime/gravity_poc_commands.rs`
- Modify: `crates/apps/usf-runtime-workbench/src/poc_runtime/gravity_poc_observation.rs`
- Modify: `crates/content/usf-poc/usf-content/universes/POC.universe.rs`

- [ ] Route tick execution through the POC Universe's transition entry point and remove post-update Field reconstruction from `GravityState::step`.
- [ ] Move reusable POC transition publication for edits into the POC Universe boundary so the adapter submits a validated candidate rather than sequencing participant writes itself.
- [ ] Keep UI-specific command decoding and snapshot projection in the app adapter; do not let it calculate authoritative simulation state.
- [ ] Confirm observation samples the same hosted Field representations updated by the accepted transition.

### Task 4: Remove adjacent competing ownership paths and reconcile architecture notes

**Files:**
- Modify: `crates/integrations/usf-bevy-host/src/lib.rs`
- Modify: `crates/content/usf-poc/usf-content/universes/POC.universe.rs`
- Modify: `crates/content/usf-poc/INVARIANTS.md`
- Modify: `docs/USF-Living-Research-Map.md`
- Modify: `docs/USF-Changeset-Checklist-Review.md`

- [ ] Re-run workspace searches for host system-registration and Field-storage callers; remove duplicate host paths only when no live caller remains.
- [ ] Ensure the POC Universe's inventory and executable composition cannot silently describe different participant sets; use one explicit composition source or document the remaining distinction accurately.
- [ ] Document the accepted tick boundary, failure semantics, and the exact boundary of the host's scheduling authority.
- [ ] Update checklist evidence only for requirements this concrete slice actually demonstrates; leave broader authority, independent-host, and multi-domain requirements open.

### Task 5: Validate the complete boundary change

**Files:**
- Review all changed paths; no new tests

- [ ] Inspect the final diff against the pre-existing working-tree changes and confirm no unrelated staged or unstaged work was overwritten.
- [ ] Run focused formatting on changed Rust files only.
- [ ] Run `cargo check --locked --workspace --offline` using the repository's configured Rust toolchain.
- [ ] Run the existing executable/runtime comparison only if it remains in the current tree and directly exercises the changed path; report it separately from compilation.
- [ ] Run `git diff --check` and report exact verification results. Do not run or add automated tests.
