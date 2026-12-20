# USF — Executable conceptual checkpoint

The [universe definition](../design/usf-poc/src/definition.rs) composes the normal [gravity model](../design/usf-poc/src/gravity.rs) through a small [definition integration](../design/usf-poc/src/definition/gravity.rs). Two 3D point masses begin at Scale 0; scales 1–35 are visited by the runtime but contain no mass state. The POC opens a native workbench for watching and editing this state.

```text
usf/
  domain.rs
  field.rs
  runtime.rs
  scale.rs
usf-poc/
  main.rs
  gravity.rs
  definition.rs
  definition/
    gravity.rs
  workbench/
    session.rs
    view.rs
    ui.rs
  definition/tests.rs
```

Run `cargo run` or `cargo test --workspace` from the repository root.

## Current execution contract

The authored definition is a configuration function invoked by `Universe::create`. Its temporary `DefinitionContext` registers directly into the private App; it is neither the universe nor a persistent definition object. `Universe::update` advances one host Update. `add_scale_system` is a deliberately narrow registration API, not a generic schedule interface.

- Only `bevy_app` and `bevy_ecs` are directly used. A private headless App owns the World and dispatches a shared scale-local schedule from Update. Each field is a typed Bevy resource.
- Fields have distinct static key types, even with identical value and domain types. A field can be seeded during definition composition with `add_field`; there is no separate runtime field handle.
- The system adapter declares a spatial-scale range and one writable field. The key type is explicit at registration (`add_scale_system::<K>`). Arbitrary multi-field access, read-only capabilities, causal reach and per-address access granularity remain open. No Bevy types are required in authored definitions.
- One host Update dispatches the shared scale-local schedule once per scale, serially top-down for this experiment. `coarser_scale` denotes the immediately higher structural scale, not a phenomenological parent. Cross-scale concurrency, publication ordering and resource budgets remain open.
- Fields use maps provisionally; `PointMasses` stores exactly two bodies' mass, 3D position and velocity together per spatial scale. Specialized partitioning, property-scale applicability and geometry remain unresolved.
- The gravity example uses softened Newtonian acceleration and fixed-step velocity-Verlet integration (`dt = 0.01`, `G = 1`, softening `0.1`). It demonstrates movement and scale-local execution, not collision handling or high-fidelity physics.
- The native workbench is an eframe/egui shell around the headless Bevy-backed Universe. `WorkbenchSession` is a POC-specific typed adapter for the current field; `Universe::field_mut` allows typed mutation without exposing the private Bevy World. The workbench does not add a universal field registry or inspector model.
- The radar is an x/y projection around a UI-owned viewpoint. Its selected scale and exact x/y/z location are view controls in the gravity example's coordinate frame, not simulated state or a general address contract.
- No explicit chunks, Phenomena, semantic state or representation machinery exists in the executable yet.

The removed sketches and all previous requirements remain in Git history and the [Living Research Map](USF-Living-Research-Map.md).
