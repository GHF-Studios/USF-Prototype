# Storage-Independent Fields and Kernels Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Represent Phenomenon state, scalar/vector Fields, and typed Rust Kernels distinctly while keeping Field access independent of storage.

**Architecture:** Core supplies a neutral read contract, Kernel/Field inventory data, and generic Phenomenon observation/mutation DTOs. The POC owns live PointMass Phenomena, mass and gravity Field implementations, the gravitational Kernel, and all validation/step policy. The runtime workbench consumes Core snapshots and commands, and its Fields view uses one main scroll region.

**Tech Stack:** Rust, Bevy in the POC adapter, egui/eframe runtime workbench, Vapor-managed Rust 1.97.0.

**Spec:** `docs/superpowers/specs/2026-12-21-storage-independent-fields-and-kernels-design.md`

## Global Constraints

- Keep `usf-core` backend-neutral; no gravity, Bevy, UI, Kernel executor, scheduler, plugin registry, or reflection.
- Core Field addresses and values remain unconstrained; `FieldKey::Address: Ord` applies only to the existing map-backed `Field<K>`.
- PointMass Phenomena own mass, position, and velocity; no POC snapshot or runtime command treats a collection of point masses as a Field.
- POC-authored Rust functions/types remain authoritative for field evaluation and gravity evolution.
- Preserve the current two-body startup, 3D gravity, runtime edits, add/remove behavior, reset, history, orbital mode, and fallback.
- A workbench sample grid is a view request/representation, never required canonical Field storage.
- Work on `main`; commit reviewed tasks with descriptive messages and preserve unrelated local changes.
- Add tests only when they protect a durable, high-value invariant; document that invariant and why it matters alongside the test. Avoid tests that only mirror DTO variants or implementation details.

## Review Focus

Review the architectural boundary and the invariants that matter to users of the contracts. Keep only a small number of tests where a regression would silently break those invariants; put their rationale in durable invariant documentation. The planned checks below record implementation history, not a requirement to add a test for every DTO or enum variant.

1. A computed/procedural Field can be consumed without using Core's BTreeMap implementation.
2. A missing address and a failed sample remain distinct outcomes.
3. Phenomenon properties are observable and editable without being represented as stored Field entries.
4. Kernel declarations reflect the POC's real mass Field and Phenomenon dependencies.
5. Runtime edits and evolution preserve the user-visible POC behavior and identity constraints.

---

### Task 1: Add storage-independent Field and Kernel contracts

**Files:**
- Modify: `crates/usf-core/src/field.rs`
- Modify: `crates/usf-core/src/definition.rs`
- Modify: `crates/usf-core/src/lib.rs`
- Test: Core field and definition unit tests

**Interfaces:**
- Add `FieldRead` with associated `Address`, `Value`, and `Error` and `sample(&self, address: &Self::Address) -> Result<Option<Self::Value>, Self::Error>`.
- Implement `FieldRead` for map-backed `Field<K>` only where `K::Value: Clone`; use `Infallible` for its error. Preserve `Field<K>`'s existing read/write API and unconstrained stored value type.
- Add `KernelDefinition { id, name, rust_type, description, input_field_ids, input_phenomenon_type_ids, output_field_ids }` and `DefinitionInventory::kernels`. Declare only the content dependencies the Kernel actually reads; do not make Core enumerate Field sources.
- Add `input_phenomenon_type_ids` to `ClassifierDefinition` so the existing orbital classifier can declare that it reads PointMass Phenomenon state as well as any Fields it samples.

- [x] Write a failing contract test for a non-map computed Field and a typed function consuming it.
- [x] Write failing tests for `None` versus `Err`, and map-backed sampling without changing its storage requirements.
- [x] Add failing inventory tests for Kernel input/output Field and Phenomenon type references, classifier Phenomenon dependencies, and export the descriptors.
- [x] Implement the minimal contracts and tests; do not add execution or validation policy.
- [x] Run `cargo test --locked -p usf`, scoped rustfmt, and `git diff --check`.
- [x] Commit as `add storage-independent field and kernel contracts`.

### Task 2: Project and mutate Phenomenon state through Core contracts

**Files:**
- Modify: `crates/usf-core/src/runtime.rs`
- Modify: `crates/usf-core/src/lib.rs`
- Test: Core runtime DTO/command and fixture tests

**Interfaces:**
- Add `PhenomenonPropertyValue { id: String, value: InspectableValue }`; snapshots own `PhenomenonPropertySnapshot { id: String, value: InspectableValue }` records.
- Extend `PhenomenonSnapshot` with `type_id: Option<String>` and `properties: Vec<PhenomenonPropertySnapshot>`.
- Add `RuntimeCommand::SetPhenomenonProperty { phenomenon_id: PhenomenonId, property_id: String, value: InspectableValue }`, `CreatePhenomenon { type_id: String, properties: Vec<PhenomenonPropertyValue> }`, and `RemovePhenomenon { phenomenon_id: PhenomenonId }`.
- Add `RuntimeCommandOutcome::{Applied, PhenomenonCreated(PhenomenonId)}` and change `UniverseState::apply` to return `Result<RuntimeCommandOutcome, RuntimeError>` so content, not the workbench, allocates identity.
- Change `ComputedFieldSample::source_field_id` to `Option<String>` so a computed sample can originate directly from Phenomena (`None`) or from an input Field (`Some(id)`).
- Keep Core policy-free: command variants transport intent; POC state checks type/property validity, ID uniqueness, permanent instances, and allowed removal.

- [x] Write failing tests for owned typed Phenomenon properties in snapshots, each new command, creation outcomes returned by `UniverseState::apply`, and optional computed-sample source IDs.
- [x] Implement the snapshot/property DTOs, commands, outcome, host signature, and optional source Field ID without changing Field or Semantic State channels.
- [x] Update Core test fixtures and verify the Core package. The POC and workbench implementations consume the new outcome and command variants in Tasks 3 and 4 respectively; downstream crates may not compile between those staged commits.
- [x] Run `cargo test --locked -p usf`, scoped rustfmt, and `git diff --check`.
- [x] Commit as `add generic phenomenon state commands`.

### Task 3: Move gravity content to Phenomena, Fields, and a Rust Kernel

**Files:**
- Modify: `crates/content/usf-poc/src/phenomena.rs`
- Modify: `crates/content/usf-poc/src/lib.rs`
- Create: `crates/content/usf-poc/src/fields/mod.rs`
- Create: `crates/content/usf-poc/src/fields/mass.rs`
- Create: `crates/content/usf-poc/src/fields/gravity.rs`
- Create: `crates/content/usf-poc/src/kernels/mod.rs`
- Create: `crates/content/usf-poc/src/kernels/gravity.rs`
- Modify: `crates/content/usf-poc/src/gravity.rs`
- Modify: `crates/content/usf-poc/src/gravity_poc.rs`
- Modify: `crates/content/usf-poc/src/runtime.rs`
- Modify: `crates/content/usf-poc/src/definition/inventory.rs`
- Modify: `crates/content/usf-poc/src/definition/gravity.rs`
- Modify: `crates/content/usf-poc/src/composition.rs`
- Modify: `crates/content/usf-poc/src/composition_graph/mod.rs`
- Modify: `crates/content/usf-poc/build.rs`
- Modify: `crates/content/usf-poc/graphs/gravity.toml`
- Modify: `crates/content/usf-poc/graphs/rust-units.toml`
- Modify: POC tests that currently assert the `PointMasses` Field

**Interfaces:**
- Add a POC PointMass Phenomenon state carrying ID, mass, position, and velocity. Keep presentation hierarchy metadata associated with that Phenomenon.
- Remove `PointMasses: FieldKey<Value = Vec<PointMass>, ...>` as a stored POC Field.
- Add a scalar mass Field implementation derived from PointMass Phenomena and a vector gravitational-acceleration Field implementation. Both implement Core `FieldRead`.
- Add a concrete POC gravity Kernel whose typed Rust implementation consumes the mass Field and exposes gravity samples; the orbit stepper reads/writes Phenomenon state.
- Add the smallest POC-local typed Bevy state-resource/system adapter needed to evolve Phenomenon state. Keep the existing generic Core Field host hook; do not model Phenomenon collections as Fields.
- Use exact point-source mass sampling: the scalar sample at a world position is the sum of masses of coincident Phenomena, or zero when no Phenomenon is at that position. The gravity Kernel visits unique source positions and samples each once. Keep this POC-local meaning explicit; it is not a continuous density model and adds no universal grid or density rule to Core.
- Inventory declares the PointMass Phenomenon type, scalar mass Field (`mass`), vector acceleration Field (`gravity-acceleration`), gravity Kernel (`gravity-interaction`) inputs/outputs, and existing orbital classifier/Semantic State separately. The gravity Kernel declares both the mass Field and PointMass Phenomenon type as inputs: the Field supplies scalar masses while Phenomenon state supplies source locations and motion. The classifier declares the Phenomenon state it reads.

- [x] Add focused evidence for Phenomenon-owned physical state, scalar mass sampling, vector acceleration sampling, and declared Kernel wiring; document the invariants those checks protect in `crates/content/usf-poc/INVARIANTS.md`.
- [x] Update both authored graph catalogs (`graphs/gravity.toml` and `graphs/rust-units.toml`) to remove the obsolete stored `PointMasses` Field binding and keep generated calls aligned with the POC adapters. The graph catalog remains limited to its current Rust-call and Field-binding role; `DefinitionInventory` carries the Phenomenon, Field, Kernel, and classifier relationships. Do not expand Core's composition-graph schema in this pass.
- [x] Refactor the gravity update to evolve PointMass Phenomena while preserving existing numerical and orbital behavior.
- [x] Keep registration and execution order explicit after removing the old Field-binding dependency; preserve scale traversal and ensure initial Phenomena are installed before the first update.
- [x] Keep POC runtime commands for property edits, create, and removal validated against the authored PointMass type; protect permanent Mass A/B and preserve monotonic IDs. Creation returns the POC-allocated Phenomenon ID.
- [x] Project no stored `Vec<PointMass>` Field. Project Phenomenon properties, sampled mass values, computed gravity samples, Semantic State, and trajectories through their separate snapshot channels.
- [x] Preserve focused regressions for two-body stepping, third-body fallback, reset, edits, duplicate/remove, field sample errors, and inventory references without duplicating equivalent lifecycle assertions.
- [x] Run focused POC tests and `cargo test --locked -p usf-poc`; format only changed code and run `git diff --check`.
- [x] Commit as `model gravity through phenomenon and field contracts` (initial implementation) and `fix gravity phenomenon field contract integration` (review correction).

### Task 4: Adapt runtime workbench and remove nested Fields scrolling

**Files:**
- Modify: `crates/apps/usf-runtime-workbench/src/pages/phenomena.rs`
- Modify: `crates/apps/usf-runtime-workbench/src/pages/fields.rs`
- Modify: relevant provider/command adapters and headless UI tests

**Interfaces:**
- Phenomena page reads `PhenomenonSnapshot.properties` and sends Core Phenomenon property/create/remove commands.
- Fields page shows scalar mass and vector gravity through the existing provider/representation model; it does not treat PointMass sequences as Fields.
- Computed sample rows remain inside the Fields view's outer `fields_view_controls` ScrollArea; remove the nested `computed_field_samples` ScrollArea. Navigator and inspector pane scroll regions remain separate.

- [x] Add focused coverage for scalar mass and vector gravity separation and Phenomenon property editing; retain existing tests for interactions already covered.
- [x] Adapt source selection and live controls to the new Core snapshot/command contract.
- [x] Preserve computed sample errors and probe order; the nested sample ScrollArea was already absent in current code. Keep samples in the inspector's existing outer scroll region.
- [x] Verify duplicate/remove actions still operate on Phenomenon identity and that inspector/selection update after edits.
- [x] Run `cargo test --locked -p usf-runtime-workbench`, scoped formatting, and `git diff --check`.
- [x] Commit as `show phenomenon state and spatial field samples`.

### Task 5: Reconcile the Living Research Map and review the integrated result

**Files:**
- Modify: `docs/USF-Living-Research-Map.md`
- Modify: `docs/USF-Pseudo-Architecture.md`
- Modify: `.superpowers/sdd/2026-12-21-storage-independent-fields-and-kernels/progress.md`

- [ ] Replace the stale mass-field/ontology reminder with the implemented separation, and record that it informs R02.4, R03, R14, and R24 without claiming those questions are closed.
- [ ] Record the chosen Core contracts, representation neutrality, POC implementation choice, and any remaining exact mass-sampling assumptions in the SDD ledger.
- [x] Run `cargo test --locked -p usf -p usf-poc -p usf-runtime-workbench` with Vapor Rust 1.97.0; record exact results.
- [x] Obtain an independent review of all product changes, resolve important findings, check `git status` for unrelated changes, and confirm all scoped commits are on `main`.
- [x] Commit the research-map, architecture, Core invariant note, and test-bar update with a descriptive message.
