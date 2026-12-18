# USF — Conceptual checkpoint

Revision 0.0.8 — scale-specific execution.

Read [the POC entry point](../design/usf-poc/src/main.rs) and [its authored definition](../design/usf-poc/src/definition.rs) first. The code is pseudo-Rust; `/* ? */` marks an unresolved contract or expression.

## Active module tree

```text
usf/
  runtime
  universe/
    definition
    seed
  scale
  field/
    domain
    access
  kernel
  chunk
usf-poc/
  main
  definition
```

The hierarchy, topology, space, time and representation sketches are parked, not abandoned. Their requirements remain in the [Living Research Map](USF-Living-Research-Map.md).

## Current scenario

Create the universe from a definition and a seed. A scale-wide Update establishes an aggregate matter quantity at MAX. Each finer scale can establish its own context once its parent has done so. The eventual cube at S0 is not yet realized. No finer state is required.

The mass is a canonical authored quantity, not a random sample. The seed remains available for procedural generation.

## Working invariants

- Each spatial chunk belongs to one structural scale. Scale is not a layer mask, a numerical chart, an ECS World or a physical reference frame.
- One invocation has one characteristic spatial scale; kernel applicability may span many scales. Other property scales and local temporal scale inform the invocation. Spatial-temporal coupling is a default, not an architectural identity.
- Scale-wide Update is authored work, potentially using the same execution mechanisms as regional kernels. The USF controls scope, access and resource coordination, not physical behaviour.
- Top-down generative dependency does not imply serial top-down execution. Upward significant changes and lateral influences remain possible; their transport and publication policy are unresolved.
- Field addressing, access, availability and physical causal reach are distinct. An unset scale-wide field can be read as None only when the field is accessible; unavailable state is different.
- Bevy remains private. The number of worlds and schedules is deliberately unresolved. A local solver may have its own computational geometry.
- Multiple representations must not duplicate physical contributions. Domain-specific reconciliation, semantic state and Phenomena are not yet expressed in the active code.

The concrete field registration, update registration and context access syntax are provisional; this checkpoint is about the dependency and execution contract, not implementation details.
