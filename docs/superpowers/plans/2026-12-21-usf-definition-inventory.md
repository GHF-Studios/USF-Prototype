# USF Definition Inventory Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task.

**Goal:** Give USF-based content one explicit, inspectable inventory of Phenomenon types, stored/computed Fields, semantic classifiers, and semantic-state schemas while keeping domain behavior in the POC and Core small.

**Architecture:** Core supplies backend-neutral descriptor types, a `UniverseDefinition` inventory accessor, and a Semantic State observation channel separate from Fields. The POC owns the concrete gravity definitions and implementations; the existing runtime workbench only adapts to the corrected Core projection.

**Tech Stack:** Rust, Vapor-managed Rust 1.97.0, existing `usf-core`, `usf-poc`, and `usf-runtime-workbench` crates.

**Spec:** `docs/superpowers/specs/2026-12-21-usf-definition-inventory-design.md`

## Global Constraints

- Keep `usf-core` backend-neutral and smaller than the POC; no Bevy, gravity, orbit mathematics, or UI in Core.
- Keep definitions and domain behavior in `usf-poc`; concrete Rust implementations remain authoritative.
- Preserve distinct Phenomenon identity/type/instance, Field definition/value, classifier implementation, and Semantic State responsibilities.
- Do not infer schemas from Rust reflection or runtime values, and do not claim compiler reflection.
- Do not settle classifier-as-primitive versus classifier-as-kernel-role, Semantic State persistence, Q24 authority, or Phenomenon materialisation ontology.
- Keep work on `main`; commit each reviewed task separately and preserve unrelated local changes.

## Review Focus

1. Duplicate or dangling inventory IDs/references must be caught by the POC inventory regression; cover with catalog consistency tests.
2. A computed Field must remain distinguishable from its stored inputs and must not allocate a stored Field; cover with a PointMasses → gravitational acceleration inventory test.
3. Orbital semantic state must not appear in `UniverseSnapshot.fields`; cover with real POC snapshot tests while preserving stored mass and computed gravity behavior.
4. Reset and runtime edits must preserve the authored inventory while resetting only Universe State; cover with a definition/state lifecycle test.
5. Unsupported or absent orbital classification must remain observable without fabricating elements or losing error/empty status; cover with fallback-state projection tests.

---

### Documentation checkpoint

Before product code, commit only the approved design and this plan as `record USF definition inventory design`. The user approved the Core/POC direction and directed implementation; the exact public contract is recorded in the linked spec and Task 1 interfaces below.

### Task 1: Add the minimal Core definition-description contract

**Files:**
- Create: `crates/usf-core/src/definition.rs`
- Modify: `crates/usf-core/src/lib.rs`
- Modify: `crates/usf-core/src/runtime.rs`
- Test: unit tests in `crates/usf-core/src/definition.rs` and `runtime.rs`

**Interfaces:**
- Produces `DefinitionInventory { phenomenon_types: Vec<PhenomenonTypeDefinition>, fields: Vec<FieldDefinition>, classifiers: Vec<ClassifierDefinition>, semantic_states: Vec<SemanticStateDefinition> }` as owned, backend-neutral description data.
- `PhenomenonTypeDefinition { id: String, name: String, rust_type: String, description: String, properties: Vec<DefinitionProperty>, manifested_by_fields: Vec<String> }`.
- `FieldDefinition { id: String, name: String, rust_type: String, address_type: String, value_type: String, description: String, kind: FieldDefinitionKind, source_field_ids: Vec<String> }`; `FieldDefinitionKind` is exactly `Stored | Computed`.
- `ClassifierDefinition { id: String, name: String, rust_type: String, description: String, input_field_ids: Vec<String>, output_semantic_state_id: String }`.
- `SemanticStateDefinition { id: String, name: String, rust_type: String, description: String, properties: Vec<DefinitionProperty> }` and `DefinitionProperty { name: String, rust_type: String, description: String }`.
- `UniverseDefinition::inventory(&self) -> DefinitionInventory` exposes the explicit authored inventory.
- Definitions use stable content IDs, descriptive names, Rust implementation type names, descriptions, and explicit references. Stored/computed Field kind and semantic-state properties are represented directly. This API describes content; it contains no registration runtime, callback, or reflection mechanism.

- [x] **Step 1: Write failing Core tests** for descriptor construction, preservation of category-specific relationships and properties, and a `UniverseDefinition` implementation returning an inventory.
- [x] **Step 2: Run the focused Core tests and confirm they fail** because the contract types/accessor are not present.
- [x] **Step 3: Implement the data-only descriptors and accessor** in the exact files above; export them from `usf_core::lib`.
- [x] **Step 4: Run focused Core tests, the complete `usf-core` crate tests, scoped rustfmt, and `git diff --check`.**
- [x] **Step 5: Commit the Core contract only** as `add USF definition inventory contracts`.

### Task 2: Author the POC inventory and separate orbital classifier from state

**Files:**
- Create: `crates/content/usf-poc/src/definition/inventory.rs`
- Modify: `crates/content/usf-poc/src/definition.rs`
- Modify: `crates/content/usf-poc/src/gravity_poc.rs`
- Modify: `crates/content/usf-poc/src/phenomena.rs`
- Modify: `crates/content/usf-poc/src/gravity.rs`
- Modify: `crates/content/usf-poc/src/orbital.rs`
- Test: POC inventory and orbital tests

**Interfaces:**
- `GravityPoc::inventory()` returns the Core `DefinitionInventory` authored in `definition/inventory.rs`.
- The inventory explicitly lists the concrete PointMass Phenomenon type, stored PointMasses Field, computed gravitational-acceleration Field and its source dependency, the orbital classifier and declared input/output, and the `OrbitalSemanticState` schema.
- `OrbitalSemanticState` contains active classification and the pair/elements/barycenter values that directly drive evolution. Entry evidence remains private classifier bookkeeping; reason and perturbation ratio are diagnostics; simulation time and trajectory segment remain runtime/provenance data. Mark the state as derived current-run POC state without generalizing Core authority or persistence policy.
- The gravity runtime uses the same authored POC definition for inventory and instantiation. The display Universe grouping root remains a POC presentation association; it does not assert a universal Universe-Phenomenon ontology.

- [x] **Step 1: Write failing POC tests** asserting exact inventory categories and IDs, correct Field/classifier references, and the semantic-state versus classifier-bookkeeping split.
- [x] **Step 2: Run the focused POC tests and confirm the current ad hoc/scattered implementation fails those assertions.**
- [x] **Step 3: Implement the explicit POC catalog and split `OrbitalClassifier` behavior from `OrbitalSemanticState`** while preserving current entry hysteresis, handoff behavior, and field values.
- [x] **Step 4: Run focused gravity/definition tests, the complete `usf-poc` crate tests, scoped formatting, and `git diff --check`.**
- [x] **Step 5: Commit the POC definitions and classifier/state split** as `declare POC phenomenon field and classifier definitions`.

### Task 3: Project Semantic State separately through Core and adapt the runtime workbench

**Files:**
- Modify: `crates/usf-core/src/runtime.rs`
- Modify: `crates/content/usf-poc/src/gravity_poc.rs`
- Modify: `crates/content/usf-poc/src/orbital.rs`
- Modify: `crates/apps/usf-runtime-workbench/src/visualization/providers.rs`
- Modify: `crates/apps/usf-runtime-workbench/src/pages/semantic_state.rs`
- Test: Core runtime, POC snapshot, and workbench provider/page tests

**Interfaces:**
- Add `SemanticStateSnapshot { definition_id: String, subject_ids: Vec<PhenomenonId>, value: InspectableValue }` and `UniverseSnapshot::semantic_states: Vec<SemanticStateSnapshot>`. Subject IDs describe which Phenomena the value concerns; they do not declare ownership or authority.
- POC observation emits the orbital result through `semantic_states`; `fields` contains stored fields only. Computed gravity continues through `computed_field_samples`.
- Workbench Semantic State reads the new collection. Fields providers continue to read stored `fields` and computed samples; no UI redesign or ontology-specific inference is added.

- [x] **Step 1: Write a failing POC snapshot test** asserting orbital state appears only in `semantic_states`, PointMasses remains in `fields`, and computed gravity remains in computed samples.
- [x] **Step 2: Run the focused snapshot test and confirm it fails** against the current pseudo-Field projection.
- [x] **Step 3: Add the Core Semantic State snapshot contract and migrate POC projection/workbench consumption.**
- [x] **Step 4: Run focused runtime/provider/page tests, all tests for `usf-core`, `usf-poc`, and `usf-runtime-workbench`, scoped formatting, and `git diff --check`.**
- [x] **Step 5: Commit the projection migration** as `separate semantic state from field observations`.

### Task 4: Final independent review and ledger closeout

**Files:**
- Modify: `.superpowers/sdd/2026-12-21-usf-definition-inventory/progress.md`
- Create: `.superpowers/sdd/2026-12-21-usf-definition-inventory/task-1-report.md`
- Create: `.superpowers/sdd/2026-12-21-usf-definition-inventory/task-2-report.md`
- Create: `.superpowers/sdd/2026-12-21-usf-definition-inventory/task-3-report.md`

- [x] Run the complete affected-crate suite with the Vapor-managed Rust 1.97.0 toolchain; record exact results.
- [x] Obtain an independent review of the final Core/POC/runtime diff. Resolve every important finding or document an explicit scoped ruling.
- [x] Verify `git status` preserves unrelated work and every implementation commit is on `main`; update the living SDD ledger with review and validation evidence.

## Validation command

Use the already installed Vapor-managed Cargo and target cache:

```bash
export CARGO_HOME=/mnt/storage_alpha/Vapor/tools/cargo
export RUSTUP_HOME=/mnt/storage_alpha/Vapor/tools/rustup/home
export CARGO_TARGET_DIR=/home/leslieghf/Vapor/tmp/usf-viewport-target
export PATH=/mnt/storage_alpha/Vapor/tools/rustup/home/toolchains/1.97.0-x86_64-unknown-linux-gnu/bin:$PATH
cargo test --locked -p usf -p usf-poc -p usf-runtime-workbench
```
