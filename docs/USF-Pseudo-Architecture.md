# USF — Executable conceptual checkpoint

Revision 0.0.12.

The [POC](../design/usf-poc/src/definition.rs) registers a scale-wide system. An Update establishes one canonical kilogram of matter at +35 and propagates context to S0. These are summaries of the same matter. No cube or spatial state is realized yet.

```text
usf/
  domain.rs
  field.rs
  runtime.rs
  scale.rs
usf-poc/
  main.rs
  definition.rs
  definition/tests.rs
```

Run `cargo run` or `cargo test --workspace` from the repository root.

## Current execution contract

The authored definition is a configuration function invoked by `Universe::create`. Its temporary builder registers directly into the private App; no deferred registration list or separate runtime wrapper is needed at this stage. `Universe::run` advances one host Update.

- Only `bevy_app` and `bevy_ecs` are directly used. A private headless App owns the World and dispatches a shared scale-local schedule from Update. Independent field resources expose typed access to Bevy's scheduler.
- Fields have distinct static key types, even with identical value and domain types. Registration does not require a central authored state struct. The handle is currently a typed registration token, not a dynamic field identifier.
- The system adapter currently declares a spatial-scale range and one writable field. Arbitrary multi-field access, read-only capabilities, causal reach and per-address access granularity remain open. No Bevy types are required in authored definitions.
- One host Update dispatches the shared scale-local schedule once per scale, serially top-down for this experiment. Cross-scale concurrency, publication ordering and resource budgets remain open.
- Fields use maps provisionally; the current address bounds reflect that backend. Specialized partitioning, property-scale applicability and geometry remain unresolved.
- No explicit chunks, Phenomena, semantic state or representation machinery exists in the executable yet.

The removed sketches and all previous requirements remain in Git history and the [Living Research Map](USF-Living-Research-Map.md).
