# USF Workbenches — Direction Checkpoint

## Purpose

Keep the `usf` core contract minimal; place simulation and composition behavior in the POC and its UI-free support crate. The runtime and compile-time workbenches are separate developer/operator UI tools; they are not part of USF. One authors POC composition before runtime, and the other observes and manipulates a running Universe through explicit interfaces.

| Area | Owns | Boundary |
|---|---|---|
| `usf` | The minimal backend-free typed Field contract | No POC behavior, Bevy, graph editing, or UI |
| `usf-poc` | Gravity/Phenomenon behavior, Universe runtime and definition, plus graph model, validation, catalogue and Rust build support | All POC implementation code lives here; no `egui`/`eframe` or workbench presentation |
| `usf-poc-workbench` and `usf-comptime-workbench` | Runtime inspection/control UI and compile-time graph editing UI | They consume POC surfaces and do not define USF core contracts or simulation algorithms |

## Two tools, two lifecycles

### Node authoring workbench

- This is a separate UI executable, `usf-comptime-workbench`, launched with `cargo run -p usf-comptime-workbench`. It edits and previews graphs through the UI-free `usf_poc::composition_graph` API. The graph model, catalogue, validation and Rust glue generation live in the POC package, and the POC build uses the same implementation.
- The editable graph composes authored Rust implementations. A node is a stable reference to a real Rust unit plus declared typed value ports and field-use annotations; implementations may be functions, associated functions, or type/module-backed units. Function-backed units are a convenient first adapter, not the definition of a Node. The annotations validate binding types and initialization order; the Rust adapter remains responsible for actual field access.
- Gravity is an example composed from Rust code units, not a special built-in Node kind. Its `PointMasses` relationship must represent initialization of one typed field followed by read/write access to that same field; it is not a value copied between nodes.
- The graph composes compatible Rust-backed Nodes into kernel logic. The editor preflights declared port and access types, then Rust compilation remains the authoritative type check of generated composition.
- The intended editing experience is a typed visual graph in the family of Blender Geometry Nodes and Unity Shader Graph: configured Nodes expose meaningful input/output ports, and connections compose existing Rust implementations into build-time Rust.
- The canvas exposes each configured Node's active typed value sockets and persistent-field accesses together. Field rows show the binding they share and the declared access mode; these are state relationships, not value wires. A Node's configuration is edited on the canvas, and changing it rebuilds effective sockets while retaining saved connections for repair.
- A generated-Rust inspector uses the same validated call ordering and body generator as the POC build. It shows a body fragment only while the graph validates and reports graph errors instead of preserving stale generated code.
- Configurations declare complete Rust signatures: each can select a different authored Rust adapter and expose a different ordered set of typed input, output, and persistent-field ports. The selected signature is used consistently for editor display, validation, dependency order, and code generation. Removed or type-changed endpoints leave their saved wires in place and surface validation errors for repair. Persisted IDs are role-specific; retaining an ID across configurations means it still names the same conceptual socket. A Rust `Option<T>` is a value type, not a way to make an unconnected graph input optional. A visible optional input with fallback semantics needs a separately declared policy.
- The composed result is ordinary Rust composition/build input. It is not a dynamic graph interpreter in the simulation and does not execute arbitrary pasted scripts. Value ports and persistent field access are distinct: a field binding identifies one stored field used across nodes, not a copied value edge.
- The gravity POC must consume the same authored graph that the compile-time workbench edits, so the displayed composition is the one that produces the POC's compiled registration path.
- This gravity composition is a POC implementation exercised through the workbench, not a settled general graph abstraction in `usf`.
- The authored graph and any generated provenance retain stable node identities so errors and runtime observations can be traced to their source.

### Runtime workbench

- The running gravity POC is launched with `cargo run -p usf-poc-workbench`; its runtime shell and POC adapter are modules in the same binary package.
- A separate application observes a running Universe through an owned, Bevy-free workbench snapshot. The snapshot is a presentation copy and never becomes simulation authority. The application does not import the node editor, graph authoring schema, or compiler.
- It navigates runtime State, inspects Fields, shows Phenomena in a hierarchy, and watches simulation behavior. The Definition page displays active and draft gravity settings side by side; applying the draft changes the POC rule and resets the demo instance. This remains a POC extension, not a generic Definition snapshot or command contract. The Phenomena page can add a point mass at the workbench viewpoint or remove an added point mass.
- The first shared data projection keeps each Field address distinct from its stored value. A value projection can describe scalars, vectors, records, sequences, or opaque values without imposing `Ord` or `PartialOrd` on domain values.
- Runtime scale navigation reads the scale range declared by the experiment's Universe. The current boundary keeps that runtime and its `SpatialScale` policy in `usf-poc`; scale enumeration is not a core field operation. Field and value projections remain explicit in the POC adapter; there is no general field catalogue yet.
- The shared runtime shell shows the current computed-field sample in the persistent inspector, including its selected scale, exact 3D location, and structured value. The POC adapter still owns the gravity radar and typed point-mass editor. This is a deliberate current seam, not a claim that every runtime view is already data-driven.
- It displays read-only build provenance for the compiled gravity composition. The runtime program receives static metadata generated beside the Rust calls from the same validated graph description; it does not load the authoring graph or provide live graph editing. Port declarations remain catalogue-authored metadata, not compiler reflection.
- Any state editing is an explicit runtime intervention, distinct from changing a definition and rebuilding.

## USF and data boundaries

- Implemented boundary, following checkpoint `6719e14`: `usf` contains `FieldKey { type Address: Ord; type Value; }` and `Field<K>` only. The POC owns `SpatialScale`, the Bevy `App`, schedules, resource wrappers, graph adapter, and the two-mass definition. The boundary change does not establish reusable simulation semantics. Promote an abstraction only with concrete reuse evidence and a stable contract smaller/clearer than POC-local implementations.
- POC domain implementations own Rust node behavior and meaning for their fields. UI adapters expose structured inspection, sorting, or spatial views independently.
- Field values do not require `PartialOrd` or `Ord`. In the implemented core, addresses require `Ord` for `BTreeMap` storage; value ordering is an optional presentation capability. Bevy resource bounds belong locally to the POC adapter. Scalar/vector visualization separately needs a way to interpret or sample addresses and values.
- Fields, Semantic State, and Phenomena remain distinct. Phenomenon hierarchy nodes describe identifiable world actors; kernel graph nodes describe authored computation. Mass A and Mass B are explicitly authored, permanent Phenomena in this experiment, while their changing quantitative state remains in the `PointMasses` field. The runtime adapter can add and remove other identified bodies; active hierarchy entries and mass records are kept in step. The `Universe` item is a POC grouping root for this display, not a claim that USF has settled Universe-as-Phenomenon ontology. This prototype association does not settle the general Phenomenon materialisation question (Living Research Map R03.6–R03.7, Q09, Q24).
- Universe Definition is authored rules/composition. Universe State is the live evolving instance created from a particular Definition and recorded run context. In this demo, `UniverseSeed` is stored as provenance but does not influence initialization or evolution. UI viewpoint and selection are workbench-local.
- A field address is not inferred from a value's spatial-looking contents. `PointMasses` is addressed by `SpatialScale`; the gravitational interaction field is a computed 3D field sampled at a workbench coordinate from those current masses. The POC exposes its sampled vector as a computed-field sample rather than materializing a spatial grid in storage.
- The POC view scale selects the same index used to look up `PointMasses`. This keeps the demo simple and does not settle the distinction among intrinsic, observational and representational scales (Living Research Map R05.6).
- The hierarchy snapshot is a display tree. Its single-parent links do not define generative parentage or close the question of multiple parents (Living Research Map R10.1–R10.4).
- Concepts without a runtime representation remain clearly marked as absent.

## First implementation sequence

1. Extract the runtime UI from `usf-poc` into a separate workbench package with an owned snapshot and explicit Step/Reset commands. Keep the POC runnable through a small adapter.
2. Give the two point masses stable Phenomenon identities and explicit hierarchy metadata, while avoiding duplicate authoritative copies of their changing quantitative state.
3. Show a typed value projection for the stored `PointMasses` field and a clearly labelled sampled gravitational acceleration vector. Keep addresses, stored values, and derived samples separate.
4. Prototype one small editable graph of actual Rust code units for the gravity kernel, preserving the typed `PointMasses` initialization and later read/write access. Keep the node contract open to multiple Rust implementation forms, but begin with the existing function-backed units. Have the POC consume that same composition before generalizing node granularity or the editor.
5. Implemented for this POC: display read-only runtime provenance supplied by its validated composed build.

The current runtime checkpoint exercises collection-based gravity, a default two-body scene, and typed add/remove operations tied to stable POC identity. The added and removed scene inputs survive Reset; Reset restarts motion. The separate `usf-comptime-workbench` edits a saved graph artifact that the POC build reads and turns into ordinary Rust adapter calls. It can add/remove graph nodes, connect typed sockets on a free-position canvas, bind persistent fields, and choose a configured Rust signature per node. Node placement is stored as editor metadata keyed by stable node ID; it does not reorder the semantic graph or affect generated Rust. The gravity source node has `scene` and `provided` configurations; they select different Rust adapters and socket sets. Both tools load the same Rust-unit catalogue from `graphs/rust-units.toml`. A developer authors adapters in ordinary Rust and declares their paths and ports in that catalogue; the UI does not edit Rust source or catalogue entries. Persistent field bindings name their Rust `FieldKey` type, and generated adapter calls receive that type as a generic argument. The POC adapters use the selected key for initialization and ticking; Rust checks the actual `FieldKey` value/domain types at compilation. Compatible value connections emit Rust locals and adapter arguments, using declared socket order; field initialization and value dependencies determine call order, and cycles or missing/duplicate inputs are rejected before code generation. The POC demonstrates a `Vec<PointMass>` flowing into the initializer. The runtime workbench's Definition / Kernels page now shows ordered node calls, selected configurations, value connections, and field bindings from static build provenance emitted alongside the generated Rust. Runtime hierarchy selection remains stable without a field value at the selected scale, and long central inspection pages scroll with their titles visible. The canvas uses `egui-snarl` 0.12 with `eframe` 0.36 isolated to the compile-time executable; the runtime workbench remains on 0.38.1. The structured order, field-contract, connection, and validation views remain alongside the canvas. This is a first useful node canvas, not Geometry Nodes parity.

This checkpoint informs Living Research Map R02.4, R14, and R24.3 only. It does not close those questions, and it does not settle a general kernel graph abstraction in `usf`.

## Alternatives considered

- A single workbench that both edits kernel graphs and inspects a live simulation was rejected because graph composition belongs before runtime, while the runtime tool observes an already-built Universe.
- An inspection-only diagram of hand-written Rust wiring was rejected as the long-term node direction because the graph should compose Rust-backed Nodes.
- Arbitrary Rust snippets interpreted as live graph nodes were rejected because they would not guarantee normal Rust composition and compilation semantics.
