# USF-Prototype

An isolated, executable research scaffold for the Universal Simulation Framework.

```sh
cargo run
cargo test --workspace
```

Start the runtime POC with `cargo run -p usf-poc-workbench`. It begins with two permanent point masses and lets you add/remove extra masses from the Phenomena page. Start the separate compile-time workbench with `cargo run -p usf-comptime-workbench`, and inspect [the POC definition](design/usf-poc/src/definition.rs).

The [active architecture checkpoint](docs/USF-Pseudo-Architecture.md) records the current boundaries; the [Living Research Map](docs/USF-Living-Research-Map.md) preserves the wider research. Previous sketches remain in Git history.
