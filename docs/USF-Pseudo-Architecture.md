# USF — Conceptual checkpoint

Revision 0.0.9 — domains, scales and applicability.

Start with [the POC](../design/usf-poc/src/main.rs) and [its definition](../design/usf-poc/src/definition.rs). This remains pseudo-Rust; `/* ? */` denotes a deliberate gap.

## Active module tree

```text
usf/
  runtime
  universe/
    definition
    seed
  scale
  domain
  field/
    access
  kernel
  chunk
usf-poc/
  main
  definition
```

Parked sketches and their requirements remain in the repository and [Living Research Map](USF-Living-Research-Map.md).

## Continuous scenario

A scale-wide Update establishes a canonical aggregate of one kilogram of matter at MAX. Finer scales establish their context when their parent has done so. The summaries describe the same matter, not additional mass. The cube at S0 is not yet realized. The seed remains available for procedural generation.

## Working invariants

- A domain describes addressing, partitioning and state access. It can contain fields or other state representations. The tuple implementation illustrates simple product composition, not a requirement that every composition be Cartesian.
- A scale describes a property's magnitude. Quantization, reference units and the index-to-value mapping remain unresolved. Spatial scale additionally organizes structural simulation buckets; other property scales need not partition state.
- Kernel applicability describes combinations of scales and conditions, independently of state domains. Each invocation has one characteristic spatial scale. An operational range may be further restricted by dynamic conditions.
- Each spatial chunk belongs to one scale; an invocation need not follow chunk boundaries. Numerical charts, time rates and logical LOD remain distinct.
- Authored systems registered for a schedule establish and evolve state. Generation requires larger-scale context, not necessarily serial execution. Upward carries, lateral influences and publication ordering remain unresolved.
- Field addressing, access, availability and causal reach are distinct. An accessible unset field differs from unavailable state.
- Bevy stays private; no particular world or schedule partitioning is mandated. The former `Universe::tick()` is no longer an architectural entry point.
- Semantic state, Phenomena, representation reconciliation and local geometry remain open.

The concrete schedule, field and context APIs are provisional. Scale and domain generic types express semantic distinctions rather than a finalized Rust implementation.
