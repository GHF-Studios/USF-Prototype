# USF — Executable checkpoint and proposed core boundary

The [universe definition](../design/usf-poc/src/definition.rs) composes the normal [gravity model](../design/usf-poc/src/gravity.rs) through a small [definition integration](../design/usf-poc/src/definition/gravity.rs). Two permanent 3D point-mass Phenomena begin at Scale 0; scales 1–35 are visited by the runtime but contain no `PointMasses` value. The runtime workbench can add and remove additional point-mass Phenomena at Scale 0.

## Pre-migration layout

The following layout and execution notes record checkpoint `6719e14`, before the proposed migration. They describe the existing experiment, not the intended reusable core contract.

```text
usf/
  domain.rs
  field.rs
  runtime.rs
  scale.rs
usf-poc/
  lib.rs
  gravity.rs
  phenomena.rs
  definition.rs
  definition/
    gravity.rs
  workbench/
    session.rs
usf-poc-workbench/
  main.rs
  app.rs
  runtime.rs
usf-comptime-workbench/
  main.rs
```

Run the runtime POC with `cargo run -p usf-poc-workbench`, the separate compile-time workbench shell with `cargo run -p usf-comptime-workbench`, or the workspace tests with `cargo test --workspace`. Bare `cargo run` continues to launch the runtime POC.

## Proposed ownership after migration

This boundary is proposed pending code migration. `usf` contains `FieldKey { type Address: Ord; type Value; }` and `Field<K>` only. Its typed map associates values with addresses; `BTreeMap` requires address ordering, while values need no ordering or Bevy resource bounds. The core imposes no `Send`, `Sync` or `'static` bounds and defines no universe runtime, scheduler, spatial scale or generic domain abstraction.

The POC owns `SpatialScale`, the Bevy `App`, schedules, resource wrappers, graph adapter, and the two-mass definition. Any resource bounds are local to the POC adapter. Creation, stepping, seed metadata, `ScaleContext` and scale enumeration move with that runtime; there is no proposed `usf::Universe` contract. The generated graph must retain typed field initialization and update. Its `PerScale` label is POC graph vocabulary, not a core domain guarantee.

The migration must preserve graph-composed two-mass behavior, stepping and the configured Scale 0–35 range. Reverse traversal, 35→0, remains deliberate POC execution policy, with `PointMasses` data at Scale 0 only. `UniverseSeed` remains metadata and must not be described as generating seed-dependent differences.

Promote an abstraction only with concrete reuse evidence and a stable contract smaller/clearer than POC-local implementations. B01–B08 in the [Living Research Map](USF-Living-Research-Map.md) remain whole-system scenarios. B08 separately checks portability of the small core API; passing that check would not establish reusable runtime semantics or close the system/backend experiment.

## Pre-migration execution checkpoint

At `6719e14`, the authored definition is a configuration function invoked by `usf::runtime::Universe::create`. Its temporary `DefinitionContext` registers directly into the private App; it is neither the universe nor a persistent definition object. `Universe::update` advances one host Update. `add_scale_system` is a deliberately narrow registration API, not a generic schedule interface.

- The pre-migration `usf` crate directly uses `bevy_app` and `bevy_ecs`. A private headless App owns the World and dispatches a shared scale-local schedule from Update. Each field is a typed Bevy resource in this checkpoint; the proposal moves that resource integration to a POC-owned wrapper around a backend-free `Field<K>`.
- Fields have distinct static key types, even with identical value and domain types. A field can be initialized during definition composition with `add_field`; there is no separate runtime field handle. Storage addresses and values remain separate: `PointMasses` has `SpatialScale` addresses and stores a `Vec<PointMass>`.
- `Universe::spatial_scale_indices` exposes the configured scale range without allocating a list. The runtime adapter uses that declaration for navigation; this does not add general Field discovery or value reflection.
- The system adapter declares a spatial-scale range and one writable field. The key type is explicit at registration (`add_scale_system::<K>`). Arbitrary multi-field access, read-only capabilities, causal reach and per-address access granularity remain open. No Bevy types are required in authored definitions.
- One host Update dispatches the shared scale-local schedule once per scale, serially top-down for this experiment. `coarser_scale` denotes the immediately higher structural scale, not a phenomenological parent. Cross-scale concurrency, publication ordering and resource budgets remain open.
- Fields use maps provisionally; `PointMasses` stores each body's mass, 3D position and velocity together per spatial scale. The solver accepts an empty collection, one body, or multiple bodies; the default scene starts with two. Specialized partitioning, property-scale applicability and geometry remain unresolved.
- The gravity example uses softened Newtonian acceleration and fixed-step velocity-Verlet integration (`dt = 0.01`, `G = 1`, softening `0.1`). Each update samples all sources instantaneously from the current collection, so this is not finite-speed causal propagation. It demonstrates movement and scale-local execution, not collision handling or high-fidelity physics. The current pairwise solver is O(N²) and has no general resource cap.
- The runtime shell and gravity-specific presentation live together in the `usf-poc-workbench` binary package, with the shell and snapshot types kept in an internal module. The snapshot owns display projections and Step/Reset commands, but it does not own simulation state. The POC adapter translates its typed `WorkbenchSession` into that snapshot.
- `usf-comptime-workbench` is a separate binary with no dependency on the USF POC or runtime workbench. It edits a Rust-unit graph shared with the POC build. Persistent field bindings pass their declared `FieldKey` type to generic adapters, while Rust compilation checks the selected key against adapter bounds. Configured signatures can change the adapter path and typed sockets; the editor can edit connections and field uses, and the graph emits ordinary Rust locals and adapter arguments before runtime construction. A typed `egui-snarl` canvas projects named graph ports; editor positions are saved by stable node ID and do not alter semantic graph order.
- `FieldSnapshot` carries address and value separately. Its display enum supports common scalar/vector/record/sequence projections and opaque summaries; it adds no ordering bounds to `FieldKey::Value` and no reflection registry to USF. `GravitationalField` computes a continuous 3D interaction field from the current `PointMasses`; the workbench samples it at the selected scale and coordinate and presents that value as a `ComputedFieldSample` in both the Fields page and persistent Inspector. The Inspector keeps the scale and exact x/y/z location beside the structured value. This is not a precomputed spatial grid.
- The POC session owns a display hierarchy alongside a `PointMasses` field. Mass A and Mass B have stable POC IDs and cannot be removed; added bodies receive monotonically increasing IDs during the session and can be removed. Scene edits update live field values and reset inputs; create/remove also keep the display hierarchy synchronized. Reset restores the current scene inputs and clears motion, but does not rewind the ID allocator. This is a local POC rule, not a general lifecycle contract. General actor identity, materialisation and state authority remain open per the [Living Research Map](USF-Living-Research-Map.md), especially R03.6–R03.7 and Q09/Q24.
- The radar is an x/y projection around a UI-owned viewpoint. Its selected scale and exact x/y/z location are view controls in the gravity example's coordinate frame, not simulated state or a general address contract. This POC intentionally uses its view scale to select the same `SpatialScale` address for `PointMasses`; intrinsic, observational and representational scales remain distinct research concerns (R05.6). Phenomenon parent links are display hierarchy only, not a generative-parent contract (R10.1–R10.4).
- Semantic State and representation machinery do not yet have runtime models in the executable. The page labels this absence rather than implying they exist.
- `UniverseSeed` is recorded and shown as run context, but does not change initial conditions or updates in this demo. B01's seed-driven generation is therefore still incomplete.

The removed sketches and all previous requirements remain in Git history and the [Living Research Map](USF-Living-Research-Map.md).
