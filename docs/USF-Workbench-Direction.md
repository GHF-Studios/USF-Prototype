# USF Workbenches — Direction Checkpoint

## Purpose

Keep `usf-core` deliberate and small. The POC owns authored Universe content and its Bevy implementation. The runtime app owns its UI, app-facing runtime protocol, and adapter that instantiates POC content. The Definition Workbench owns graph editing. These tools sit outside Core and POC domain content.

| Area | Owns | Boundary |
|---|---|---|
| `usf-core` | Storage-independent Field sampling, identity, and typed mechanism/state contracts | No POC behavior, Bevy, inspection DTOs, composition graph, or UI |
| `usf-rust-composition-graph` | Rust-unit graph schema, validation, and composition generation | Build-time composition tooling; no POC domain behavior or UI |
| `usf-poc` | Gravity content, concrete Phenomena and Fields, scale policy, and domain rules | Content crate; no workbench presentation |
| `usf-bevy-host` | Generic Bevy Universe storage and execution facilities | Integration package; no gravity-specific content or UI |
| `usf-runtime-workbench` | Runtime executable, UI, app-specific runtime protocol, and POC adapter | `ui`, `runtime_api`, and `poc_runtime` are internal responsibility modules |
| `usf-definition-workbench` | Compile-time graph editing UI | Consumes graph tooling and its own fixtures; does not depend on POC content |

## Two tools, two lifecycles

### Node authoring workbench

- This is a separate UI executable, `usf-definition-workbench`, launched with `cargo run -p usf-definition-workbench`. It edits and previews graphs through the UI-free `usf-rust-composition-graph` crate. The comptime workbench uses its own fixtures; the POC build consumes the same graph tooling and validation implementation with POC-authored Rust units.
- The editable graph composes authored Rust implementations. A node is a stable reference to a real Rust unit plus declared typed value ports and field-use annotations; implementations may be functions, associated functions, or type/module-backed units. Function-backed units are a convenient first adapter, not the definition of a Node. The annotations validate binding types and initialization order; the Rust adapter remains responsible for actual field access.
- Gravity is an example composed from Rust code units, not a special built-in Node kind. The current graph passes initial PointMass values into a Rust adapter that installs POC Phenomenon state, then passes an installation token to an adapter that registers evolution. `PointMasses` is a POC Phenomenon collection, not a Core Field or a value copied between graph nodes.
- The graph composes compatible Rust-backed Nodes into kernel logic. The editor preflights declared port and access types, then Rust compilation remains the authoritative type check of generated composition.
- The intended editing experience is a typed visual graph in the family of Blender Geometry Nodes and Unity Shader Graph: configured Nodes expose meaningful input/output ports, and connections compose existing Rust implementations into build-time Rust.
- The canvas exposes each configured Node's active typed value sockets and persistent-field accesses together. Field rows show the binding they share and the declared access mode; these are state relationships, not value wires. A Node's configuration is edited on the canvas, and changing it rebuilds effective sockets while retaining saved connections for repair.
- A generated-Rust inspector uses the same validated call ordering and body generator as the POC build. It shows a body fragment only while the graph validates and reports graph errors instead of preserving stale generated code.
- Configurations declare complete Rust signatures: each can select a different authored Rust adapter and expose a different ordered set of typed input, output, and persistent-field ports. The selected signature is used consistently for editor display, validation, dependency order, and code generation. Removed or type-changed endpoints leave their saved wires in place and surface validation errors for repair. Persisted IDs are role-specific; retaining an ID across configurations means it still names the same conceptual socket. A Rust `Option<T>` is a value type, not a way to make an unconnected graph input optional. A visible optional input with fallback semantics needs a separately declared policy.
- The composed result is ordinary Rust composition/build input. It is not a dynamic graph interpreter in the simulation and does not execute arbitrary pasted scripts. Value ports and persistent field access are distinct: a field binding identifies one stored field used across nodes, not a copied value edge.
- The gravity POC must consume the same authored graph that the compile-time workbench edits, so the displayed composition is the one that produces the POC's compiled registration path.
- This gravity composition is a POC implementation exercised through the workbench, not a settled general graph abstraction in `usf-core`.
- The authored graph and any generated provenance retain stable node identities so errors and runtime observations can be traced to their source.

### Runtime workbench

- Launch the runtime app with `cargo run -p usf-runtime-workbench`. It selects the gravity POC in `main.rs`; the runtime shell and session use the runtime app's `runtime_api` module plus the small Core Field and identity contracts.
- The app-owned runtime snapshot is an owned observation copy. It is not evidence of a separate Bevy-free consumer boundary. Runtime commands can mutate instantiated Universe State; they do not alter the Universe Definition or the graph used to build it.
- The shell navigates scales, Fields, Phenomena, Semantic State, and the current simulation. It can edit PointMass Phenomenon properties and duplicate/remove sequence items from stored Fields. The POC validates edits, protects Mass A and Mass B, updates live Phenomenon state, derives the display hierarchy from it, and restores the authored scene on reset.
- Computed gravity samples are read from the POC's computed 3D gravitational interaction field at the observation location. The runtime snapshot exposes PointMass Phenomena separately from these Field samples.
- Runtime graph editing, build provenance, general Semantic State projection, and a universal definition-editing command are not part of this interface. The graph and Definition mutation belong to the separate Definition Workbench.

## USF and data boundaries

- At checkpoint `6719e14`, `usf-core` contained only `FieldKey { type Address: Ord; type Value; }` and `Field<K>`. The current Core also owns backend-neutral Phenomenon identity and data-only descriptor types for content inventories. The POC authors its concrete gravity inventory beside its content definitions. Runtime host/snapshot/state-mutation contracts live in the runtime app's `runtime_api` module, and graph schemas/validation live in `usf-rust-composition-graph`. The Bevy host owns `SpatialScale`, the Bevy `App`, schedules, and generic resource wrappers; the POC owns the gravity model and two-mass definition; the app owns their integration. These narrow contracts do not establish reusable simulation semantics beyond their explicit API. Promote further abstractions only with concrete reuse evidence and a stable contract smaller/clearer than POC-local implementations.
- POC domain implementations own Rust node behavior and meaning for their fields. UI adapters expose structured inspection, sorting, or spatial views independently.
- Field values do not require `PartialOrd` or `Ord`. In the implemented core, addresses require `Ord` for `BTreeMap` storage; value ordering is an optional presentation capability. Bevy resource bounds belong locally to the POC adapter. Scalar/vector visualization separately needs a way to interpret or sample addresses and values.
- Fields, Semantic State, and Phenomena remain distinct. Phenomenon hierarchy nodes describe identifiable world actors; kernel graph nodes describe authored computation. Mass A and Mass B are explicitly authored, permanent Phenomena in this experiment, and their changing quantitative state remains in PointMass Phenomenon state. The runtime adapter can add and remove other identified bodies; active hierarchy entries are derived from that state. The `Universe` item is a POC grouping root for this display, not a claim that USF has settled Universe-as-Phenomenon ontology. This prototype association does not settle the general Phenomenon materialisation question (Living Research Map R03.6–R03.7, Q09, Q24).
- Universe Definition is authored rules/composition. Universe State is the live evolving instance created from a particular Definition and recorded run context. In this demo, `UniverseSeed` is stored as provenance but does not influence initialization or evolution. UI viewpoint and selection are workbench-local.
- A field address is not inferred from a value's spatial-looking contents. The POC stores PointMass Phenomena at a selected `SpatialScale`; the gravitational interaction Field is computed and sampled by a 3D world position. The POC exposes its sampled vector as a computed-field sample rather than materializing a spatial grid in storage.
- The POC view scale selects the same index used to read live PointMass Phenomenon state. This keeps the demo simple and does not settle the distinction among intrinsic, observational and representational scales (Living Research Map R05.6).
- The hierarchy snapshot is a display tree. Its single-parent links do not define generative parentage or close the question of multiple parents (Living Research Map R10.1–R10.4).
- Concepts without a runtime representation, including general Semantic State, remain clearly marked as absent.

## First implementation sequence

1. **Done:** Separate `usf-runtime-workbench` from the POC and route it through the runtime app's `runtime_api` module; keep static POC selection in the entrypoint.
2. **Done:** Give the two point masses Core `PhenomenonId` identities and POC-owned display hierarchy metadata, with evolving physical state owned by the PointMass Phenomena.
3. **Done:** Project PointMass Phenomena separately from sampled computed gravity Field values.
4. **Done as a build-time experiment:** Put the reusable graph schema/validation in `usf-rust-composition-graph`, keep Rust units and graph content POC-authored, and let the POC build consume the same validated composition API as the Definition Workbench.
5. **Superseded:** Runtime no longer displays compiled graph provenance; graph editing and definition changes belong to `usf-definition-workbench`.

The runtime workbench package uses its `runtime_api` module for snapshots and commands plus Core identity and Field contracts; it is an internal app protocol, not a separate library or portability claim. Its Universe page has a single selectable XY, XZ, YZ, or perspective view, layer toggles for masses, computed gravity vectors, magnitude, velocity, captured history, future prediction, and ideal orbital geometry, plus selection and axis-gizmo translation. It also exposes a separate Semantic State page with live finite elliptic-element controls only while the POC reports an active Kepler pair. The viewport reports simulation time, pair-relative position and velocity, barycenter, active model, and transition reason. The POC enters exact two-body Kepler propagation after sustained elliptic evidence; adding a third body ends pair mode at the edit boundary, records differential influence, and selects softened N-body before the next update. Grid geometry is defined in world coordinates. Perspective mode samples a full 5×5×5 volume around the origin, producing a 3D vector field from the active POC gravity law; camera movement changes only how those fixed positions and vectors project onto the screen. Runtime scene edits affect current state and are recorded as trajectory discontinuities; reset restores the authored scene. The separate Definition Workbench edits a saved graph artifact through the `usf-rust-composition-graph` typed Rust-unit catalogue and validation APIs; POC-authored adapters remain ordinary Rust and the POC build uses the same composition implementation. Build provenance is not projected into the runtime workbench. The canvas uses `egui-snarl` 0.12 with `eframe` 0.36 isolated to the Definition Workbench; the runtime workbench remains on 0.38.1. This is a first useful node canvas, not Geometry Nodes parity.

This checkpoint informs Living Research Map R02.4, R14, and R24.3 only. It does not close those questions, and it does not settle a general kernel graph abstraction in `usf-core`.

## Alternatives considered

- A single workbench that both edits kernel graphs and inspects a live simulation was rejected because graph composition belongs before runtime, while the runtime tool observes an already-built Universe.
- An inspection-only diagram of hand-written Rust wiring was rejected as the long-term node direction because the graph should compose Rust-backed Nodes.
- Arbitrary Rust snippets interpreted as live graph nodes were rejected because they would not guarantee normal Rust composition and compilation semantics.
