# USF — Executable checkpoint and current boundaries

Current code keeps Field sampling, logical identity, typed Kernel, Classifier, and Semantic-State contracts in `usf-core`, together with backend-neutral Universe definition and lifecycle traits. Core remains independent of Bevy. The POC embraces Bevy ECS as its public-facing runtime substrate: POC-authored components, resources, systems, run conditions, and schedules may use Bevy's real types and APIs directly. `usf-bevy-host` owns application/runtime hosting and the downstream observation/sampling/mutation interface; that interface keeps the workbench from needing ECS access, but does not hide Bevy from POC authors. No unsafe layout conversion or opaque replacement ECS layer is part of this direction. Additional USF-specific semantics over Bevy remain an open design area and should earn their place through concrete contracts.

The POC library supplies the concrete Universe Definition, Phenomena, Fields, Kernels, Classifiers, Semantic-State types, and content-specific rules. Each authored concept declares its description beside its Rust type or behavior. `PocUniverseDefinition` owns a `PocContent` value grouped into typed Field, Kernel, Classifier, and Semantic-State categories. Initial mass procedures are authored as Field data; PointMass Phenomena are materialized from accepted spherical-mass Semantic State during installation. This grouping is not an executable registry. The definition assembles its inspection inventory, while the POC installation path constructs the concrete participants; both are explicit Rust and can disagree because reflection does not verify that descriptions match installed behavior.

The current POC computation substrate is Bevy: `usf-bevy-host` re-exports `bevy_app` and `bevy_ecs` and exposes its underlying `App` to POC definition composition and runtime code, alongside typed convenience methods. Whether authors should use those Bevy APIs directly or through a maintained USF ECS/App layer is under investigation. Either option may use Bevy's Components, Resources, Systems, schedules, run conditions, messages, relationships, and sub-apps; those remain implementation mechanisms, not Core ontology. `PhenomenonId` remains distinct from Bevy `Entity`, Core remains ECS-independent, and the workbench does not receive the App/World directly.

Every Core `UniverseDefinition` declares a scale identity type and its scale domains. Core assigns those values no spatial, hierarchical, or scheduling meaning. The POC explicitly declares one `SpatialScale(0)`; that is its current content choice, not a 71-scale default.

The default POC declares two temporary, identified uniform-sphere procedures in its Scale 0 Mass Field. The Mass Classifier consumes those typed procedures directly and produces complete `SphericalMass` Semantic State; it does not attempt to infer spheres from arbitrary raw samples. The corresponding PointMass Phenomena are materialized from those accepted values, and the accepted Semantic State remains the source for their live spherical values. A stable logical identity connects each procedure, semantic classification, and Phenomenon; the Field does not contain Phenomena. Both Fields have durable root baselines. The scalar Mass Field adds overlapping sphere densities, and the Gravity Kernel composes those procedures into a continuous acceleration Field. Neither Field requires a canonical stored sample grid. Runtime commands resolve PointMass edits through accepted SphericalMass state and remove the linked procedure and semantic instance together with a removable Phenomenon. Reset restores the authored scene and reinitializes dynamic identity allocation above the initial procedure IDs. Runtime snapshots expose Field procedures, mass and orbital Semantic State, Phenomenon properties, and sample results through distinct observation data.

`src/math.rs` currently provides the POC-local `Vec3`; it is not a USF Core vector contract or a committed Bevy/glam wrapper. `Mass.field.rs` owns `MassFieldError`, while gravity-specific errors live beside `GravityKernel`. The POC-specific runtime observation exposes accepted Field procedures and root baselines; the workbench can inspect those values without owning or reconstructing them. Spherical-mass Semantic State is exposed as a read-only semantic snapshot, separate from the PointMass Phenomenon projection.

The `usf-runtime-workbench` package is the application composition root: it selects the POC Definition and starts `usf-runtime-workbench-ui`. The POC Universe is the content composition root. The UI crate owns eframe presentation. The host owns the runtime exchange protocol, and the POC implements that host contract; Core owns only definition/state lifecycle, not inspection or command DTOs. This is a repo-local integration boundary, not evidence of an external reusable or non-Bevy runtime API. The separate Definition Workbench and all Rust graph tooling have been removed.

The runtime workbench UI retains one configurable Universe viewport (XY, XZ, YZ, or perspective 3D), mass, computed-gravity-vector, computed-gravity-magnitude, velocity, history, prediction, and orbital-geometry layers, world-space grids, selection and live translation edits. Perspective field samples form a fixed world-space 5×5×5 lattice around the origin; camera/projection does not change those sample positions or vector values. Its Mechanisms page lists authored Kernel and Classifier definitions and shows retained classifier evidence from the runtime projection; it does not claim that stateless functions own runtime state. Snapshot, probe, trajectory, and command DTOs are host interaction contracts consumed by the UI. Gravity, orbital classification and path generation remain POC-owned.

Run the runtime workbench with `cargo run -p usf-runtime-workbench` or verify compilation with `cargo check --workspace --offline`. Bare `cargo run` launches the runtime workbench.

All workspace packages live directly under `crates/`: `usf-core`, `usf-poc`, `usf-bevy-host`, `usf-runtime-workbench`, and `usf-runtime-workbench-ui`. Directory names identify packages directly instead of adding singleton category folders around them.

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
```

That checkpoint package was renamed to `usf-runtime-workbench` during the boundary cleanup below.

## Current ownership after migration

`usf-core` contains stable Field, Phenomenon, and Semantic-State identities; storage-independent `FieldRead`; representation-bearing `FieldInstance<R>`; typed Kernel and Classifier contracts; and the `UniverseDefinition` / `UniverseState` lifecycle. Runtime descriptions, snapshots and commands live in `usf-bevy-host`; the POC authors the concrete gravity inventory from concept-local declarations.

`usf-bevy-host` owns `SpatialScale`, its explicit ordered traversal, the Bevy `App`, schedules, typed hosted participants, and `RuntimeAccess`. Its `BevyEcsRuntime` is the ECS/App execution container, not the content's Universe Definition or Core lifecycle state. The POC owns `PocTransitionState`, PointMass state, scalar mass and vector gravity Fields, the gravity Kernel and orbital Classifier implementations, gravity and orbital models, and the two-mass Definition. Its `PocUniverseState` implements Core lifecycle and host interaction and owns a `BevyEcsRuntime`. The POC state is not itself a Bevy `Resource`; the POC Bevy integration wraps it for ECS storage. `SpatialScale` is a host-local scheduling label, not a Core domain guarantee. The eframe modules are in `usf-runtime-workbench-ui`; the executable package only composes them with the POC.

The POC runtime traverses Scale 0 only. `UniverseSeed` remains metadata and must not be described as generating seed-dependent differences. The POC's `mass` and `gravity-acceleration` are computed Fields, not stored `PointMasses` collections.

Promote an abstraction only with concrete reuse evidence and a stable contract smaller/clearer than POC-local implementations. B01–B08 in the [Living Research Map](USF-Living-Research-Map.md) remain whole-system scenarios. B08 separately checks portability of the actual Core API; passing that check would not establish reusable runtime semantics or close the system/backend experiment.

The runtime workbench statically links the selected POC. Its UI and app-facing observation/command adapter remain downstream modules; the POC's `bevy_integration` module installs its own authored content into the generic host. There is no separate definition-authoring app or graph model.

## Pre-migration execution checkpoint

At `6719e14`, the authored definition is a configuration function invoked by `usf_core::runtime::Universe::create`. Its temporary `DefinitionContext` registers directly into the private App; it is neither the universe nor a persistent definition object. `Universe::update` advances one host Update. `add_scale_system` is a deliberately narrow registration API, not a generic schedule interface.

- The pre-migration `usf-core` crate directly used `bevy_app` and `bevy_ecs`. A private headless App owned the World and dispatched a shared scale-local schedule from Update. Each field was a typed Bevy resource at that checkpoint; the current POC uses a POC-owned wrapper around a backend-free `Field<K>`.
- Fields have distinct static key types, even with identical value and domain types. A field can be initialized during definition composition with `add_field`; there is no separate runtime field handle. Storage addresses and values remain separate: `PointMasses` has `SpatialScale` addresses and stores a `Vec<PointMass>`.
- `Universe::spatial_scale_indices` exposes the configured scale range without allocating a list. The runtime adapter uses that declaration for navigation; this does not add general Field discovery or value reflection.
- The system adapter declares a spatial-scale range and one writable field. The key type is explicit at registration (`add_scale_system::<K>`). Arbitrary multi-field access, read-only capabilities, causal reach and per-address access granularity remain open. No Bevy types are required in authored definitions.
- One host Update dispatches the shared scale-local schedule once per scale, serially top-down for this experiment. `coarser_scale` denotes the immediately higher structural scale, not a phenomenological parent. Cross-scale concurrency, publication ordering and resource budgets remain open.
- Fields use maps provisionally; `PointMasses` stores each body's mass, 3D position and velocity together per spatial scale. The solver accepts an empty collection, one body, or multiple bodies; the default scene starts with two. Specialized partitioning, property-scale applicability and geometry remain unresolved.
- The gravity example uses softened Newtonian acceleration and fixed-step velocity-Verlet integration (`dt = 0.01`, `G = 1`, softening `0.1`). Each update samples all sources instantaneously from the current collection, so this is not finite-speed causal propagation. It demonstrates movement and scale-local execution, not collision handling or high-fidelity physics. The current pairwise solver is O(N²) and has no general resource cap.
- At this historical checkpoint, the runtime shell and gravity-specific presentation lived together in the `usf-poc-workbench` binary package. The current package split is described at the top of this document: `usf-runtime-workbench` composes the POC and `usf-runtime-workbench-ui`, while host exchange types live with `usf-bevy-host`.
- `FieldSnapshot` carries address and value separately. Its display enum supports common scalar/vector/record/sequence projections and opaque summaries; it adds no ordering bounds to `FieldKey::Value` and no reflection registry to USF. `GravitationalField` computes a continuous 3D interaction field from live PointMass Phenomena; the workbench samples it at the selected scale and coordinate and presents that value as a `ComputedFieldSample` in both the Fields page and persistent Inspector. The Inspector keeps the scale and exact x/y/z location beside the structured value. This is not a precomputed spatial grid.
- The POC's live PointMass Phenomenon collection is the source of truth for actors. Mass A and Mass B have stable POC IDs and cannot be removed; added bodies receive monotonically increasing IDs during one run and can be removed. Scene edits update PointMass Phenomenon state; create/remove also update the derived display hierarchy. Reset restores the authored scene and reinitializes allocation above the initial IDs. This is a local POC rule, not a general lifecycle contract. General actor identity, materialisation and state authority remain open per the [Living Research Map](USF-Living-Research-Map.md), especially R03.6–R03.7 and Q09/Q24.
- The viewport is a configurable XY/XZ/YZ/perspective projection around workbench-owned view state. Its selected scale and exact x/y/z location are view controls in the gravity example's coordinate frame, not simulated state or a general address contract. Orthographic grids follow world coordinates; perspective uses a fixed world-axis-aligned wire volume and samples a 5×5×5 field lattice around the origin. Camera orbit and dolly affect only projection; the sample locations and world vector values remain fixed. Probed vector and magnitude layers show samples computed by the POC's gravity field. Selection and translation gizmos issue runtime state commands; they do not mutate a Definition or add viewport concepts to the Core. This POC intentionally uses its view scale to select the same `SpatialScale` address for PointMass Phenomenon state; intrinsic, observational and representational scales remain distinct research concerns (R05.6). Phenomenon parent links are display hierarchy only, not a generative-parent contract (R10.1–R10.4).
- The POC now has a narrow orbital classifier and active-model handoff for one isolated elliptic pair. It uses Core's generic Semantic-State identity/subject/value contract; orbital meaning and state transitions remain POC-owned, while broader authority and ontology questions remain open.
- `UniverseSeed` is recorded and shown as run context, but does not change initial conditions or updates in this demo. B01's seed-driven generation is therefore still incomplete.
- The first orbital model recognizes only an elliptic pair. Three stable N-body updates are required before Kepler propagation becomes active. Adding a third body switches the active model to N-body at the edit boundary, records differential influence, and advances the full body collection on the next update. Orbital elements are POC semantic state, and their live edits change the current physical pair state; this does not add orbit concepts to Core.
- The runtime API's `TrajectorySnapshot` carries only content-provided history, prediction, or geometry points as generic vectors with simulation time and model/segment labels. The POC generates and captures those paths; the workbench projects them through its camera. The latest semantic orbit checkpoint is in the [Living Research Map](USF-Living-Research-Map.md).

The removed sketches and all previous requirements remain in Git history and the [Living Research Map](USF-Living-Research-Map.md).
