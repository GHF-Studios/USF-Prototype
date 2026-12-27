# USF-Prototype

An executable research scaffold for the Universal Simulation Framework.

```sh
cargo run
```

The workspace contains the ECS-independent Core (`crates/usf-core`), the POC content and runtime (`crates/usf-poc`), the Bevy-backed USF ECS and App (`crates/usf-ecs`, `crates/usf-app`, and `crates/usf-ecs-macros`), a Bevy host integration, and the runtime workbench. Start the runtime workbench with `cargo run -p usf-runtime-workbench`. Its current scene is still the two-body POC; the POC now installs its typed Phenomena, Fields, Semantic State, transition state, and update system into `usf_app::App`.

The [Living Research Map](docs/USF-Living-Research-Map.md) records current evidence and unresolved architecture questions. Compile the workspace with `cargo check --workspace --offline` when dependencies are available locally.
