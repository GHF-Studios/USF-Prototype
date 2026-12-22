# USF — Executable checkpoint and current boundaries

Current code keeps Field sampling, logical identity, and typed Kernel, Classifier, and Semantic-State contracts in `usf-core`. `usf-bevy-host` provides generic Bevy Universe storage and execution facilities. The POC library supplies the concrete Universe Definition, Phenomena, Fields, gravity Kernel, orbital Classifier and content-specific rules. Rust graph catalogs, validation, and code generation live in `usf-rust-composition-graph`.

The default POC starts two permanent 3D point-mass Phenomena at Scale 0 in an equal-mass circular binary; the host visits configured labels 35→0 and has no PointMass Phenomena at labels 1–35. The authored scale values are separate from that explicit coarse-to-fine traversal order. Each PointMass Phenomenon owns its identity, mass, position and velocity. The POC's exact point-source scalar mass Field sums coincident masses and returns zero elsewhere; the continuous gravitational-acceleration Field is computed by the typed Kernel from scalar samples and Phenomenon source locations. Neither requires a canonical stored sample grid. Runtime commands can edit Phenomenon properties, add or remove non-permanent actors, and reset to the authored scene without rewinding the identity allocator. Orbital Semantic State, Phenomenon properties and computed Field samples have separate snapshot channels.

The `usf-runtime-workbench` package is both the runtime executable and its implementation home. Its `ui`, `runtime_api`, and `poc_runtime` modules separate presentation, app-facing state exchange, and POC-to-host integration. It statically links `usf-poc` content. The `usf-definition-workbench` edits graph data through `usf-rust-composition-graph`, without depending on Core or POC. Both apps stay outside Core and POC domain content. The runtime protocol is workbench-specific integration code, not a Core ontology contract or a demonstrated external backend-neutral API.

The runtime workbench retains one configurable Universe viewport (XY, XZ, YZ, or perspective 3D), mass, computed-gravity-vector, computed-gravity-magnitude, velocity, history, prediction, and orbital-geometry layers, world-space grids, selection and live translation edits. Perspective field samples form a fixed world-space 5×5×5 lattice around the origin; camera/projection does not change those sample positions or vector values. Snapshot, probe, trajectory, and command DTOs are app-owned integration contracts in `usf-runtime-workbench/src/runtime_api`. Core owns only the data-only descriptor vocabulary for content inventories; the POC authors the concrete gravity catalogue. Gravity, orbital classification and path generation remain POC-owned.

Run the runtime workbench with `cargo run -p usf-runtime-workbench`, the compile-time workbench with `cargo run -p usf-definition-workbench`, or verify compilation with `cargo check --workspace --examples`. Bare `cargo run` launches the runtime workbench.

## Pre-migration layout

The following layout and execution notes record checkpoint `6719e14`, before the migration recorded below. They describe the existing experiment, not the intended reusable core contract.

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
usf-poc-workbench/  (historical package name; renamed below)
  main.rs
  app.rs
  runtime.rs
usf-definition-workbench/
  main.rs
```

That checkpoint package was renamed to `usf-runtime-workbench` during the boundary cleanup below.

## Current ownership after migration

`usf-core` currently contains stable Field, Phenomenon, and Semantic-State identities; storage-independent `FieldRead`; representation-bearing `FieldInstance<R>`; `Kernel<Inputs>`, whose typed evaluation returns an output or error without owning scheduling or publication; `Classifier<Inputs>`, whose stateful typed recognition returns content-defined output without selecting a model or publishing Semantic State; and data-only descriptor types used to describe content inventories. The POC authors the concrete gravity inventory from its content declarations. Runtime snapshots and commands remain in the runtime app's `runtime_api` module; composition graph model, validation, and code generation are in `usf-rust-composition-graph`.

`usf-bevy-host` owns `SpatialScale`, its explicit ordered traversal, the Bevy `App`, schedules, generic Phenomenon entity storage, and Field resource storage. The POC owns `GravityTransitionState`, PointMass state, scalar mass and vector gravity Fields, the gravity Kernel and orbital Classifier implementations, gravity and orbital models, and the two-mass Definition; it retains direct Bevy use for a resource marker and its ECS example. `gravity_poc_commands` adapts runtime API commands into POC-specific candidate validation and state changes; `gravity_poc_observation` projects POC state into inspection DTOs. `GravityPoc` implements the runtime API's Definition contract; its private state adapter implements the runtime API's State contract. Generic Bevy resource bounds belong to the host adapter. `SpatialScale` is a host-local scheduling label, not a Core domain guarantee.

The migration preserves graph-composed two-body behavior and stepping. Its current explicit coarse-to-fine traversal is 35→0; PointMass state exists at Scale 0 only. `UniverseSeed` remains metadata and must not be described as generating seed-dependent differences. The POC's `mass` and `gravity-acceleration` are computed Fields, not stored `PointMasses` collections.

Promote an abstraction only with concrete reuse evidence and a stable contract smaller/clearer than POC-local implementations. B01–B08 in the [Living Research Map](USF-Living-Research-Map.md) remain whole-system scenarios. B08 separately checks portability of the actual Core API; passing that check would not establish reusable runtime semantics or close the system/backend experiment.

The runtime workbench package selects and links the POC; its UI and POC adapter remain app modules. The app depends on Core and POC as well as Bevy and eframe. The Definition Workbench edits graph data through `usf-rust-composition-graph`, not Core or POC. Both workbench packages are tools around POC content, not part of USF Core or POC domain content.

## Pre-migration execution checkpoint

At `6719e14`, the authored definition is a configuration function invoked by `usf_core::runtime::Universe::create`. Its temporary `DefinitionContext` registers directly into the private App; it is neither the universe nor a persistent definition object. `Universe::update` advances one host Update. `add_scale_system` is a deliberately narrow registration API, not a generic schedule interface.

- The pre-migration `usf-core` crate directly used `bevy_app` and `bevy_ecs`. A private headless App owned the World and dispatched a shared scale-local schedule from Update. Each field was a typed Bevy resource at that checkpoint; the current POC uses a POC-owned wrapper around a backend-free `Field<K>`.
- Fields have distinct static key types, even with identical value and domain types. A field can be initialized during definition composition with `add_field`; there is no separate runtime field handle. Storage addresses and values remain separate: `PointMasses` has `SpatialScale` addresses and stores a `Vec<PointMass>`.
- `Universe::spatial_scale_indices` exposes the configured scale range without allocating a list. The runtime adapter uses that declaration for navigation; this does not add general Field discovery or value reflection.
- The system adapter declares a spatial-scale range and one writable field. The key type is explicit at registration (`add_scale_system::<K>`). Arbitrary multi-field access, read-only capabilities, causal reach and per-address access granularity remain open. No Bevy types are required in authored definitions.
- One host Update dispatches the shared scale-local schedule once per scale, serially top-down for this experiment. `coarser_scale` denotes the immediately higher structural scale, not a phenomenological parent. Cross-scale concurrency, publication ordering and resource budgets remain open.
- Fields use maps provisionally; `PointMasses` stores each body's mass, 3D position and velocity together per spatial scale. The solver accepts an empty collection, one body, or multiple bodies; the default scene starts with two. Specialized partitioning, property-scale applicability and geometry remain unresolved.
- The gravity example uses softened Newtonian acceleration and fixed-step velocity-Verlet integration (`dt = 0.01`, `G = 1`, softening `0.1`). Each update samples all sources instantaneously from the current collection, so this is not finite-speed causal propagation. It demonstrates movement and scale-local execution, not collision handling or high-fidelity physics. The current pairwise solver is O(N²) and has no general resource cap.
- At this historical checkpoint, the runtime shell and gravity-specific presentation lived together in the `usf-poc-workbench` binary package. The package is now `usf-runtime-workbench`; the current UI uses the runtime app's `runtime_api` snapshots and commands, while the app entry point links the POC Definition.
- `usf-definition-workbench` is a separate binary with no dependency on the USF POC or runtime workbench. It edits a Rust-unit graph shared with the POC build. Persistent field bindings pass their declared `FieldKey` type to generic adapters, while Rust compilation checks the selected key against adapter bounds. Configured signatures can change the adapter path and typed sockets; the editor can edit connections and field uses, and the graph emits ordinary Rust locals and adapter arguments before runtime construction. A typed `egui-snarl` canvas projects named graph ports; editor positions are saved by stable node ID and do not alter semantic graph order.
- `FieldSnapshot` carries address and value separately. Its display enum supports common scalar/vector/record/sequence projections and opaque summaries; it adds no ordering bounds to `FieldKey::Value` and no reflection registry to USF. `GravitationalField` computes a continuous 3D interaction field from live PointMass Phenomena; the workbench samples it at the selected scale and coordinate and presents that value as a `ComputedFieldSample` in both the Fields page and persistent Inspector. The Inspector keeps the scale and exact x/y/z location beside the structured value. This is not a precomputed spatial grid.
- The POC's live PointMass Phenomenon collection is the source of truth for actors. Mass A and Mass B have stable POC IDs and cannot be removed; added bodies receive monotonically increasing IDs during the session and can be removed. Scene edits update PointMass Phenomenon state; create/remove also update the derived display hierarchy. Reset restores the authored scene and clears motion, but does not rewind the ID allocator. This is a local POC rule, not a general lifecycle contract. General actor identity, materialisation and state authority remain open per the [Living Research Map](USF-Living-Research-Map.md), especially R03.6–R03.7 and Q09/Q24.
- The viewport is a configurable XY/XZ/YZ/perspective projection around workbench-owned view state. Its selected scale and exact x/y/z location are view controls in the gravity example's coordinate frame, not simulated state or a general address contract. Orthographic grids follow world coordinates; perspective uses a fixed world-axis-aligned wire volume and samples a 5×5×5 field lattice around the origin. Camera orbit and dolly affect only projection; the sample locations and world vector values remain fixed. Probed vector and magnitude layers show samples computed by the POC's gravity field. Selection and translation gizmos issue runtime state commands; they do not mutate a Definition or add viewport concepts to the Core. This POC intentionally uses its view scale to select the same `SpatialScale` address for PointMass Phenomenon state; intrinsic, observational and representational scales remain distinct research concerns (R05.6). Phenomenon parent links are display hierarchy only, not a generative-parent contract (R10.1–R10.4).
- The POC now has a narrow orbital classifier and active-model handoff for one isolated elliptic pair. It uses Core's generic Semantic-State identity/subject/value contract; orbital meaning and state transitions remain POC-owned, while broader authority and ontology questions remain open.
- `UniverseSeed` is recorded and shown as run context, but does not change initial conditions or updates in this demo. B01's seed-driven generation is therefore still incomplete.
- The first orbital model recognizes only an elliptic pair. Three stable N-body updates are required before Kepler propagation becomes active. Adding a third body switches the active model to N-body at the edit boundary, records differential influence, and advances the full body collection on the next update. Orbital elements are POC semantic state, and their live edits change the current physical pair state; this does not add orbit concepts to Core.
- The runtime API's `TrajectorySnapshot` carries only content-provided history, prediction, or geometry points as generic vectors with simulation time and model/segment labels. The POC generates and captures those paths; the workbench projects them through its camera. The latest semantic orbit checkpoint is in the [Living Research Map](USF-Living-Research-Map.md).

The removed sketches and all previous requirements remain in Git history and the [Living Research Map](USF-Living-Research-Map.md).
