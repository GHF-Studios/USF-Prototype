# USF — Executable conceptual checkpoint

The [universe definition](../design/usf-poc/src/definition.rs) composes the normal [gravity model](../design/usf-poc/src/gravity.rs) through a small [definition integration](../design/usf-poc/src/definition/gravity.rs). Two 3D point masses begin at Scale 0; scales 1–35 are visited by the runtime but contain no `PointMasses` value. The POC opens a native runtime workbench for watching and editing this state.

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

## Current execution contract

The authored definition is a configuration function invoked by `Universe::create`. Its temporary `DefinitionContext` registers directly into the private App; it is neither the universe nor a persistent definition object. `Universe::update` advances one host Update. `add_scale_system` is a deliberately narrow registration API, not a generic schedule interface.

- Only `bevy_app` and `bevy_ecs` are directly used. A private headless App owns the World and dispatches a shared scale-local schedule from Update. Each field is a typed Bevy resource.
- Fields have distinct static key types, even with identical value and domain types. A field can be seeded during definition composition with `add_field`; there is no separate runtime field handle. Storage addresses and values remain separate: `PointMasses` has `SpatialScale` addresses and stores a two-record array.
- The system adapter declares a spatial-scale range and one writable field. The key type is explicit at registration (`add_scale_system::<K>`). Arbitrary multi-field access, read-only capabilities, causal reach and per-address access granularity remain open. No Bevy types are required in authored definitions.
- One host Update dispatches the shared scale-local schedule once per scale, serially top-down for this experiment. `coarser_scale` denotes the immediately higher structural scale, not a phenomenological parent. Cross-scale concurrency, publication ordering and resource budgets remain open.
- Fields use maps provisionally; `PointMasses` stores exactly two bodies' mass, 3D position and velocity together per spatial scale. Specialized partitioning, property-scale applicability and geometry remain unresolved.
- The gravity example uses softened Newtonian acceleration and fixed-step velocity-Verlet integration (`dt = 0.01`, `G = 1`, softening `0.1`). It demonstrates movement and scale-local execution, not collision handling or high-fidelity physics.
- The runtime shell and gravity-specific presentation live together in the `usf-poc-workbench` binary package, with the shell and snapshot types kept in an internal module. The snapshot owns display projections and Step/Reset commands, but it does not own simulation state. The POC adapter translates its typed `WorkbenchSession` into that snapshot.
- `usf-comptime-workbench` is a separate binary with no dependency on the USF POC or runtime-workbench package. It currently provides only a clearly labeled empty shell for Rust Nodes, composition, and Rust output; it does not yet register Nodes, build graphs, or emit Rust composition.
- `FieldSnapshot` carries address and value separately. Its display enum supports common scalar/vector/record/sequence projections and opaque summaries; it adds no ordering bounds to `FieldKey::Value` and no reflection registry to USF. `GravitationalField` computes a continuous 3D interaction field from the current `PointMasses`; the workbench samples it at the selected coordinate and presents that vector as a `ComputedFieldSample`. It is not a precomputed spatial grid.
- The POC-authored hierarchy gives stable IDs to the two point masses under a Universe grouping root. Their mutable mass, position and velocity remain in the field. This is a declared demo association, not a general rule that Phenomena are inferred from field records or a claim that the Universe itself is a Phenomenon. General actor identity, materialisation and state authority remain open per the [Living Research Map](USF-Living-Research-Map.md), especially R03.6–R03.7 and Q09/Q24.
- The radar is an x/y projection around a UI-owned viewpoint. Its selected scale and exact x/y/z location are view controls in the gravity example's coordinate frame, not simulated state or a general address contract. This POC intentionally uses its view scale to select the same `SpatialScale` address for `PointMasses`; intrinsic, observational and representational scales remain distinct research concerns (R05.6). Phenomenon parent links are display hierarchy only, not a generative-parent contract (R10.1–R10.4).
- Semantic State and representation machinery do not yet have runtime models in the executable. The page labels this absence rather than implying they exist.

The removed sketches and all previous requirements remain in Git history and the [Living Research Map](USF-Living-Research-Map.md).
