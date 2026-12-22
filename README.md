# USF-Prototype

An isolated, executable research scaffold for the Universal Simulation Framework.

```sh
cargo run
```

Start the runtime workbench with `cargo run -p usf-runtime-workbench`. It loads the two-mass POC and can inspect and mutate its live Universe State, including adding or removing point masses. Start the separate compile-time workbench with `cargo run -p usf-definition-workbench`; it edits composition Definition data. The [POC library](crates/content/usf-poc/src/lib.rs) supplies the content loaded by the runtime workbench.

The [active architecture checkpoint](docs/USF-Pseudo-Architecture.md) records the current boundaries; the [Living Research Map](docs/USF-Living-Research-Map.md) preserves the wider research. Previous sketches remain in Git history. The repository currently has no automated test suite; use `cargo check --workspace --examples` to verify that the workspace and runnable examples compile.
