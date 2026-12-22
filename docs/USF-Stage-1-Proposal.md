# USF Stage 1 — Provisional Architecture Proposal

**Status:** working proposal; Stage 0 is open. Runtime host and state exchange currently live in the app-owned `runtime_api` module of `usf-runtime-workbench`; this location does not claim an external reusable host API. `usf-core` contains the fundamental semantic contracts. Whole-system runtime semantics and scenario decisions remain open.

This document turns the Living Research Map's Stage 1 gate into a reviewable whole-system experiment. B01–B08 retain their research meaning. POC scenario evidence and reusable core guarantees are separate: implementing a scenario in `usf-poc` does not establish a contract in `usf-core`. The earlier integrated-baseline rationale is retained below; its responsibilities are research obligations for the experiment, not a required core API.

## 1. Target and scope

The whole-system Stage 1 research target remains a small universe that exists and evolves without an observer. Two independently authored domain models should exchange a field-mediated influence, preserve an authoritative semantic fact, and produce one specified canonical outcome when a rule is unsupported or claims conflict. Backend experiments should exercise the same meaning through explicit experimental interfaces. Those interfaces may remain POC-local; the scenarios do not require a reusable universe runtime in `usf-core`.

The proposed envelope for those research scenarios is:

- one finite ordinary spatial region;
- one shared history;
- one fixed representational scale;
- one fixed simulation cadence;
- a small, authored seed and initial generation under a specified reproducibility policy;
- a small number of cooperative, authored domain models;
- one reference backend and one Bevy-backed adapter for the same public scenarios.

These are whole-system scope proposals only. The address, cadence, generation rule, model composition policy, and execution limits remain undecided. No graph format, field grid, ECS schema, scheduler schema, or storage representation is implied. This scenario envelope does not replace the current gravity experiment: its configured Scale 0–35 traversal and data at Scale 0 were preserved by the boundary migration. Visiting empty scales does not satisfy multiscale research.

The current boundary keeps `usf-core` backend-free and small, with typed Field access, Phenomenon identity, and authored definition inventory. The workbench runtime protocol lives in `usf-runtime-workbench/src/runtime_api`; Rust graph composition and code generation live in `usf-rust-composition-graph`. The POC owns `SpatialScale`, the Bevy `App`, schedules, resource wrappers, graph adapter, and the two-mass definition. The migration preserves existing POC behavior; it does not by itself complete Stage 1.

## 2. Responsibilities that need contracts

These are whole-system responsibilities to investigate in POC scenarios, not a proposed core module tree or promises made by `Field<K>`. They may share concrete POC implementations while the experiment stays small. No reusable abstraction is earned merely by listing a responsibility.

1. **Authored definition and creation.** The definition provides seed/context and model choices. Creation establishes initial addresses, identities, quantitative facts, and semantic classification. Repeated creation with the same seed and definition has a specified reproducibility result.
2. **Identity and established state.** A stable domain identity names a reality or actor independently of a Bevy entity or other backend representation. The experiment distinguishes established quantitative and semantic facts from data that may be recomputed. It names the minimum facts preserved when a representation is replaced.
3. **Address and canonical time.** A public address identifies a location in the single Stage 1 space. A public time contract identifies ticks and intervals. Physical arrival time is distinct from the order in which implementation work happens.
4. **Model applicability, access, and responsibility.** A model declares when it applies, which state it may read/write, and which contribution it owns. The policy combines complementary contributions and prevents two alternatives for the same contribution from being counted together.
5. **Field exchange.** A producer's influence carries enough location, source, contribution, and time information for a receiver to observe it only after the chosen propagation interval. Stage 1 does not require a grid or a materialized value at every address.
6. **Semantic authority and precedence.** Stateful classification is distinct from a disposable display label. A classification may depend on its previous authoritative value and affect later quantitative evolution. Authored constraints and competing claims have one specified result.
7. **Unsupported cases and execution errors.** Domain fallback/rejection is distinct from engine failure. Both have visible outcomes. A computation limit has a specified commit/rollback behavior.
8. **Backend-neutral access.** Experimental interfaces let a second toy domain and two backend implementations run the same scenario without exposing Bevy entities, components, schedules, or transforms. Separately, the small core API must be usable without Bevy. The latter check cannot prove the former.

## 3. Rust-like flow (illustrative, not an API)

This retains the earlier conceptual sequence for the integrated research experiment. It illustrates POC responsibilities, not operations supplied by the minimal core. It intentionally does not choose reusable trait names, ownership shapes, storage types, or a scheduler abstraction.

```rust
let definition = author_definition(seed, region, cadence, model_choices)?;
let mut state = create_initial_state(&definition)?;

for tick in definition.ticks() {
    let inputs = state.read_established_facts(tick)?;
    let contributions = run_applicable_models(&definition, &inputs, tick)?;
    let resolved = apply_responsibility_and_precedence(
        &definition,
        &state,
        contributions,
        tick,
    )?;
    state.commit_one_tick(resolved)?;
}
```

The flow is useful only if the contracts make each operation precise:

- `create_initial_state` must use the authored seed/context rather than merely record it.
- `read_established_facts` must return domain facts by public identity/address/time, not backend handles.
- model execution must declare applicability and contribution responsibility.
- physical propagation and canonical time determine when an influence is available; iteration order cannot make it arrive early.
- resolution yields one canonical result or a specified rejection/anomaly.
- a failed tick has an explicit atomicity policy, and computation-limit errors do not silently become physical outcomes.
- the backend owns representation and execution details; it does not own domain identity or semantic authority.

This is not a suggestion to add these function names or a generic pipeline to `usf-core`. Stage 0 may show that concrete POC code is sufficient. The promotion rule in section 5 applies before any reusable contract is extracted.

## 4. Scenario oracles

The following are proposed whole-system discriminating tests derived from B01–B08 in the Living Research Map. Exact units, values, tolerances, address form, policy choices, and limits remain owner decisions; the examples below state what each test must decide before it can be executable. Passing a scenario records evidence for that experiment, without automatically adding its semantics to the core contract.

| ID | Proposed test | Required observable result | Stage 0 dependency |
|---|---|---|---|
| B01 | Create from an authored seed with no observer, then advance one fixed tick. Repeat with the same and a different seed. | Same seed has the chosen reproducibility guarantee; a different seed changes at least one declared generated feature; initial identity, field facts, and classification exist; observer-free advancement changes selected state. | Seed meaning, generation scope, initial state, classification authority |
| B02 | Emit an influence at time `t` and a receiver at distance `d` under a declared finite propagation rate. Run once in each registration order. | No receiver effect before the chosen arrival interval; effect occurs at the specified tick/tolerance; changing execution order does not change physical arrival. | Address, time, propagation, and discretization policy |
| B03 | Use a stateful threshold rule with hysteresis; make its classification select the next tick's model behavior; replace its backend representation. | Classification depends on previous authoritative state, changes later evolution as specified, and survives representation replacement with the same identity. | Meaning of established vs recomputable state, semantic authority, identity |
| B04 | Compose two complementary contributions, then introduce an alternate model for one contribution. | Complementary contributions both apply once; the alternate is selected or rejected according to policy and is not double-counted; public identity remains stable. | Applicability, contribution identity, selection/conflict policy |
| B05 | Replace one actor's computational representation at the same scale and time. | The chosen established facts and identity remain; no influence is duplicated and no fact is accidentally deleted. | Identity and minimum continuity state |
| B06 | Submit an authored constraint, an incompatible model claim, and an unsupported input. | Exactly one canonical result follows the chosen precedence policy; the unsupported input yields a specified anomaly or rejection distinct from an engine error. | Precedence, fallback, representable anomaly/rejection |
| B07 | Run a finite cyclic/excessive-work case against a deliberately small declared limit, then inspect or advance again. | A typed computation-limit outcome appears; partial commit follows the selected atomicity policy; the engine remains usable. | Admissible model form, budget metric/value, transaction semantics |
| B08 | **Whole-system/backend experiment:** run B01–B07 through explicit experimental interfaces with a second toy model and two backend implementations. **Core portability check:** use only `FieldKey` and `Field<K>` in a consumer without Bevy. | **System:** no Bevy types cross the experimental boundary; established identity/state agrees across backends; the second model uses the same declared extension contracts. **Core:** typed keys keep address and value distinct; only addresses require `Ord`; values need no ordering or Bevy resource bounds; the core has no Bevy dependency or runtime/scheduler concepts. | System interfaces, backend seam and extension granularity remain research decisions; the core check concerns only the small API in section 5. |

B08 retains one research ID with two separately reported results. Passing core portability neither passes B01–B07 nor establishes portable runtime semantics; whole-system backend equivalence remains a separate experiment.

An ordinary Rust callback that never returns cannot be hard-stopped by a cooperative counter. Stage 1 must therefore either restrict work to cooperative operations, isolate execution with a stronger mechanism, or narrow the bounded-execution claim. A time budget alone is not a guarantee of termination.

## 5. Minimal core and POC ownership

The implemented core API is limited to the following typed storage shape:

```rust
pub trait FieldKey {
    type Address: Ord;
    type Value;
}

// Field<K> stores K::Value by K::Address and provides typed read/write access.
```

`Field<K>` uses `BTreeMap` storage: distinct key types distinguish fields, addresses select entries, reads return an optional stored value, and writes insert or replace a value at an address. Only addresses need `Ord` for that storage. `FieldKey` and its values acquire no `Send`, `Sync`, `'static`, ordering, or Bevy resource bounds from the core; a POC Bevy resource adapter imposes its own bounds locally. The core does not interpret an address as physical space, time, scale, identity, or a simulation domain.

| Owner | Current responsibility |
|---|---|
| `usf-core` | `FieldKey { type Address: Ord; type Value; }` and `Field<K>` only; backend-free typed storage. |
| `usf-poc` | `SpatialScale`, universe creation and stepping, seed metadata, private Bevy `App`/World and schedules, resource wrappers, scale policy, graph adapter, and the graph-composed two-mass definition. |
| POC domain code | Gravity, initial facts, POC identity and validation; later scenario-specific propagation, semantic authority, responsibility, and fallback experiments. |
| Workbenches and POC adapters | Authored graph/editor data, owned presentation snapshots, inspection and commands. |

The POC retains typed field initialization and update through the generated graph. Its reverse Scale 35→0 traversal is deliberate computational order, with point masses at Scale 0 only; neither that traversal nor the graph's `SpatialScale` address type creates a core domain contract. Seed metadata stays metadata until a generation experiment defines and implements more.

**Promotion rule:** promote an abstraction into `usf-core` only with concrete reuse evidence and a stable contract smaller/clearer than POC-local implementations. Record the consumers, shared invariant and reduced complexity before extraction. A passing demo, an anticipated second backend, or a name in B01–B08 is insufficient. A successful whole-system scenario may remain entirely POC-local.

## 6. Decisions for whole-system scenario experiments

These decisions bound Stage 1 research. They do not block running the existing POC through the narrow runtime integration API, and they constrain whether that seam should grow or acquire broader semantics.

| Decision | Proposal needed | Must remain open until decided |
|---|---|---|
| Scope and seed | What one-region, fixed-scale universe is generated, and what same-seed reproducibility means. | Seed as provenance only; changing generated feature; observer-free evolution. |
| Address and time | Minimal address for one space/history; tick duration/cadence and interval semantics. | Coordinate shape, temporal units, propagation discretization. |
| Identity and continuity | Which facts identify an actor/reality and survive backend replacement. | Storage experiment and atomicity of replacement. |
| Responsibility and access | How complementary contributions differ from alternate implementations, and which facts/models each model may read or change. | Applicability overlap, state access scope, and selection/rejection. |
| Field influence | Data required for source, contribution, location, and arrival. | Grid/materialization, interpolation, multi-scale transfer. |
| Semantic authority | Which facts are established and how stateful classification feeds later evolution. | General ontology or all-purpose semantic registry. |
| Fallback and errors | Domain outcome for unsupported inputs and conflicts; engine errors and failure atomicity. | Anomaly representation and rollback extent. |
| Execution envelope | Admissible model operations; maximum actors, models, and influence work; budget metric and limit; failure and partial-commit behavior. | Hard termination of arbitrary Rust and untrusted code. |
| Scale and observation | Numeric or bounded opaque scale context; whether observation can change in Stage 1 and what that means for Stages 1–2. | General physical zoom, multi-scale transfer, and observer-dependent simulation. |
| Backend and extension | What the reference and Bevy backends must share; minimum second domain. | Public trait/API shape and future storage plugins. |
| POC boundary | Ratify that the revised POC includes the baseline responsibilities while explicitly deferring full-scale blockers and exotic capabilities. | Claims that the first implementation proves the complete USF vision. |

The test fixtures should state the chosen values, tolerances, reproducibility scope, and resources beside each decision. Without that envelope, “bounded” and “reproducible” are aspirations rather than acceptance criteria.

## 7. Explicit non-goals

Stage 1 does not claim general multiscale representation or transfer, partial simulation/catch-up, Zones, physical transformations, portals, disconnected topology, alternate histories, historical intervention, runtime law mutation, generic user scripting, or arbitrary Rust termination guarantees. Later stages inherit the baseline tests and may revise an oracle only with explicit research justification.

## 8. Pre-migration evidence and current research gaps

At the pre-migration checkpoint `6719e14`, `crates/usf-core` contained a thin Bevy App wrapper (`usf_core::runtime::Universe`), core `SpatialScale` and domain abstractions. `UniverseSeed` was stored but did not generate state; `Field<K>` was a Bevy resource, and the POC used scale addresses; updates ran each scale in computational order. Section 5 now records the implemented boundary. Neither the old implementation nor the migration supplies canonical spatial addresses/time, finite-speed influence, stable public identity, semantic authority, model responsibility, canonical conflict/fallback outcomes, or a resource envelope; moving the wrapper out of core does not supply those semantics either.

The gravity POC computes all source contributions in the same update, so it is a useful collection and computed-field demonstration but cannot pass B02. Its `PhenomenonId`, gravity validation, hierarchy, and field values remain POC-owned. The runtime and compile-time workbenches stay outside the core and do not close B01–B08.

| Scenario | Current evidence | Stage 1 status |
|---|---|---|
| B01 | `UniverseSeed` is stored; the POC creates authored Mass A/Mass B constants and advances without an observer. | Partial demo only; seed-driven generation and initial semantic classification are absent. |
| B02 | Gravity samples every current source during the same update; scale iteration is computational ordering. | Not met; no finite propagation interval or physical-arrival contract. |
| B03 | No authoritative, stateful semantic classification is implemented in the POC. | Not met; no such guarantee is proposed for the minimal core. |
| B04 | The POC composes pairwise gravity contributions, but model responsibility and alternate-model selection are absent. | Not met as a model-composition contract. |
| B05 | POC phenomenon IDs are maintained across local scene edits and reset. | Not met; this is not backend representation replacement or public identity continuity. |
| B06 | Gravity validation returns POC-local errors for invalid settings/records. | Partial local validation only; canonical precedence, unsupported-case policy, and conflict outcomes are absent. |
| B07 | Some numeric failures return errors; the N-body solver has no general workload cap or tick atomicity contract. | Not met. |
| B08 | **System:** no second backend or second model demonstrates the integrated scenarios. **Core:** the current `usf-core` exposes backend-free `FieldKey`/`Field<K>` and narrow runtime host contracts; only addresses require ordering, values need no ordering or Bevy bounds, and the Core has no Bevy dependency. | Workspace checks and tests pass for the current Core/POC seam. This is not alternate-backend equivalence evidence; whole-system evidence remains open. |

The POC and workspace tests are evidence for the narrow current implementation. Completing B01–B08 remains a broader research target. The runtime command changes instantiated field state and does not change the definition or its compile-time graph. This draft is grounded in the roadmap gates and scenario table in `docs/USF-Living-Research-Map.md`; it does not mark any research ID complete.
