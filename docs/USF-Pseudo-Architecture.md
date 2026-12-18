# USF — Reconstructed conceptual checkpoint

Revision 0.0.7 — rewind to immediately before the generic Representation proposal.

This restores the earlier conceptual module sketch from the conversation, including only the preliminary, non-generic representation placeholder. It is not a claim that the earlier types were correct or that all their relationships have been resolved. `/* ? */` denotes a deliberate gap. Later design iterations and executable experiments remain in Git history.

## Module hierarchy

```text
design/
  usf/src/
    lib.rs
    runtime.rs
    universe/
      mod.rs
      definition.rs
      seed.rs
    field/
      mod.rs
      domain.rs
      access.rs
    kernel.rs
    chunk.rs
    scale.rs
    hierarchy.rs
    topology.rs
    space.rs
    time.rs
    representation.rs
  usf-poc/src/
    main.rs
    definition.rs
```

Read [the POC entry point](../design/usf-poc/src/main.rs) first, then the [framework](../design/usf/src/lib.rs). These are code-like representations of concepts, not implementation code.

## Continuous scenario

A universe is created from a definition and a single seed. Simulation begins at its largest scale, establishing scale-wide context. Empty intermediate scales are scaffolding until S0, where a single cube is realized. No detail below S0 is explicitly simulated. Bevy may provide private execution machinery; the geometry and ontology are USF concepts.

## Retained conceptual insights

- Distinguish the definition from evolving universe state and host runtime.
- Fields can be explicit values, evaluable descriptions, or hybrids; addressing and access permissions are independent. Unset is not unloaded. Cross-scale reads and projected influences are both legitimate according to domain requirements.
- A kernel has an operational domain; a particular invocation has a context. Conventional local solvers need not understand arbitrary canonical geometry. Their applicability is limited by the quality of that local approximation.
- Chunks belong to exactly one spatial scale, partition state availability, and do not constrain an invocation to a particular chunk boundary. Loaded coverage may include padding. Kernels may not read unloaded state.
- Characteristic scale, logical LOD, chunk partitioning and computational geometry are distinct.
- Multiple representations may coexist without redundant contributions. The USF should express coverage and precedence while domain-specific code determines reconciliation. The detailed subject, coverage and precedence types are **not** specified.

The generic `Representation<T, Region>`, IDs, explicit supersession lists, reconciliation trait, the later first-invocation policy and its toy cross-scale rule are deliberately outside this checkpoint. The [Living Research Map](USF-Living-Research-Map.md) remains intact; rewinding the active design does not discard theoretical research.
