# USF Workbenches — Direction Checkpoint

## Purpose

Develop two related tools around USF while keeping both outside the simulation core. One authors kernel composition before runtime; the other observes and manipulates a running Universe through explicit interfaces.

## Two tools, two lifecycles

### Node authoring workbench

- This is a separate executable, `usf-comptime-workbench`, launched with `cargo run -p usf-comptime-workbench`. It owns Node registration, graph composition, and Rust output; none of those are runtime-workbench pages.
- Rust implementations define reusable Nodes. A Node exposes typed, named inputs and outputs, parameters, and the Rust behavior that runs when composed.
- The editable graph consists of instances of those Rust Node implementations. Port declarations and composition behavior belong to the implementations themselves; the graph connects their typed ports rather than acting as a metadata-only picture of separate hand-written wiring.
- In the gravity prototype, the `PointMasses` connection represents initialization of one typed field followed by the update node's read/write access to that same field. It is not a value copied between nodes.
- The graph composes compatible Rust-backed Nodes into kernel logic. Compatibility is checked from declared port and access types, then Rust compilation remains the final type check.
- The composed result is ordinary Rust composition/build input. It is not a dynamic graph interpreter in the simulation and does not execute arbitrary pasted scripts.
- The gravity POC must consume the same authored graph that the compile-time workbench edits, so the displayed composition is the one that produces the POC's compiled registration path.
- This gravity composition is a workbench prototype, not a settled general graph abstraction in `usf`.
- The authored graph and any generated provenance retain stable node identities so errors and runtime observations can be traced to their source.

### Runtime workbench

- The running gravity POC is launched with `cargo run -p usf-poc-workbench`; its runtime shell and POC adapter are modules in the same binary package.
- A separate application observes a running Universe through an owned, Bevy-free workbench snapshot. The snapshot is a presentation copy and never becomes simulation authority. The application does not import the node editor, graph authoring schema, or compiler.
- It navigates runtime State, inspects Fields, shows Phenomena in a hierarchy, and watches simulation behavior. Definition-specific editing is currently a POC extension: gravity settings rebuild the demo instance, and are not yet a generic Definition snapshot or command contract. The Phenomena page can add a point mass at the workbench viewpoint or remove an added point mass.
- The first shared data projection keeps each Field address distinct from its stored value. A value projection can describe scalars, vectors, records, sequences, or opaque values without imposing `Ord` or `PartialOrd` on domain values.
- Runtime scale navigation reads the scale range declared by the Universe. Field and value projections remain explicit in the POC adapter; there is no general field catalogue yet.
- Adapter-specific egui extensions still own the gravity radar and typed point-mass editor. This is a deliberate current seam, not a claim that every runtime view is already data-driven.
- It may display read-only build provenance for a compiled kernel when the running program provides it. This is observation of a specific build, not live graph editing.
- Any state editing is an explicit runtime intervention, distinct from changing a definition and rebuilding.

## USF and data boundaries

- `usf` owns simulation-facing concepts and execution, not desktop UI, editor layout, or generic presentation metadata.
- Domain implementations own Rust Node behavior and meaning for their fields. UI adapters expose structured inspection, sorting, or spatial views independently.
- Field storage does not require `PartialOrd` or `Ord`. Addresses may require `Ord` for a storage implementation; value ordering is an optional presentation capability. Scalar/vector visualization separately needs a way to interpret or sample addresses and values.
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
4. Prototype one small editable graph of actual Rust Node implementations for the gravity kernel, with a typed `PointMasses` connection between initialization and update. Have the POC consume that same composition before generalizing the node system or editor.
5. Add read-only runtime provenance only after a real composed build can supply it.

The current runtime checkpoint exercises collection-based gravity, a default two-body scene, and typed add/remove operations tied to stable POC identity. The added and removed scene inputs survive Reset; Reset restarts motion. A separate `usf-comptime-workbench` executable marks the compile-time tool boundary, but its Node registry, graph composition, and Rust output are still empty. The next compile-time checkpoint should make one Rust-authored gravity graph editable and have the POC use that graph; it should not add graph editing to the runtime app.

## Alternatives considered

- A single workbench that both edits kernel graphs and inspects a live simulation was rejected because graph composition belongs before runtime, while the runtime tool observes an already-built Universe.
- An inspection-only diagram of hand-written Rust wiring was rejected as the long-term node direction because the graph should compose Rust-backed Nodes.
- Arbitrary Rust snippets interpreted as live graph nodes were rejected because they would not guarantee normal Rust composition and compilation semantics.
