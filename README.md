# USF-Prototype

An isolated, executable research scaffold for the Universal Simulation Framework.

```sh
cargo run
cargo test --workspace
```

Start the runtime workbench with `cargo run -p usf-runtime-workbench`. It loads the two-mass POC and can inspect and mutate its live Universe State, including adding or removing point masses. Start the separate compile-time workbench with `cargo run -p usf-comptime-workbench`; it edits composition Definition data. The [POC library](design/usf-poc/src/lib.rs) supplies the content loaded by the runtime workbench.

The [active architecture checkpoint](docs/USF-Pseudo-Architecture.md) records the current boundaries; the [Living Research Map](docs/USF-Living-Research-Map.md) preserves the wider research. Previous sketches remain in Git history.
