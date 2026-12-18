# USF — Executable conceptual checkpoint

Revision 0.0.10.

The [POC](../design/usf-poc/src/definition.rs) registers one scale-wide system. A finite Update establishes a canonical aggregate matter quantity at scale +35 and propagates context to S0. These are summaries of the same matter. No cube or spatial state is realized yet.

```text
usf/
  domain.rs
  field.rs
  runtime.rs
  scale.rs
usf-poc/
  main.rs
  definition.rs
```

Run `cargo run` or `cargo test --workspace` from the repository root.

## Temporary implementations, not architectural commitments

- The runner executes one serial, top-down Update. Actual scheduling, execution budgets, Bevy integration and publication ordering remain unresolved.
- A typed field uses a map. The domain describes addresses, not a mandatory storage layout. Specialized partitioning is not implemented.
- The authored state is generic rather than a universal field registry; the invocation can read and write it directly. Field permissions, loaded coverage and causal reach are not enforced yet.
- Kernel applicability currently uses only a structural spatial-scale range. Property scales, dynamic constraints and local spacetime contexts remain open.
- No explicit chunks, Phenomena, semantic state or representation machinery exists in the executable yet.

The removed sketches and all previous requirements remain in Git history and the [Living Research Map](USF-Living-Research-Map.md).
