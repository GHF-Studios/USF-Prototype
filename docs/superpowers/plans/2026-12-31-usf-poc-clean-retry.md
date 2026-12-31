# Clean USF POC retry — cube proof implementation plan

## Context

Implement the approved cube-only direction in `docs/superpowers/specs/2026-12-31-usf-plugin-composition-design.md`. The current POC still contains gravity/orbit scenarios, a second Cube Universe, and an App setup path unrelated to the intended one-Universe cube proof. Replace the active POC architecture, preserve the existing workbench launch path where it remains downstream, and remove old POC paths that no longer serve the proof.

## Global constraints

- One POC Universe and one non-fractal, featureless cube; do not create another POC or restore gravity/orbit content.
- Core remains ECS-independent and owns the fixed S+35…S−35 scale/address/position foundations used by this proof. POC source owns engine/materialization/runtime behavior; `usf-content/` owns authored choices and values; the workbench consumes Core/POC observation and commands.
- A cross-scale Phenomenon has one logical identity. A Phenomenon Model is scale-local and may use multiple ECS entities. Engine address traversal and entity creation stay out of content-facing APIs.
- A dotted content entry may compose its sibling same-name folder with normal Rust modules and curated re-exports. Only create modules with real responsibilities. Keep LSP source mapping; no build-script generation.
- Use Bevy `Plugin` and `PluginGroup` for composition, not as the only architecture. Use schedules/system sets for runtime ordering.
- No permanent test pile. Use compile checks and temporary focused validation where needed; document meaningful invariants.
- Prefer deletion and cohesive modules over preserving old compatibility. Do not grow abstractions without a current cube consumer.

## Tasks

### Task 1 — Core bounded scale and address math

Add compact ECS-independent Core types for the fixed 71-scale ladder, finite local 3D position, and structured scale-path address. Define and document the 10× finer/coarser conversion and child-cell rebase with explicit half-open cell bounds. Keep physical extent distinct from address-cell extent. Preserve the existing generic Core contracts unless they block this small foundation.

**Files:** `crates/usf-core/src/scale.rs` (new), `crates/usf-core/src/position.rs` (new), `crates/usf-core/src/address.rs` (new), `crates/usf-core/src/lib.rs`, Core invariant docs.

**Verification:** format and `cargo check -p usf-core`; a temporary standalone or ignored validation may exercise scale endpoints and rebase round trips but is not committed as a permanent test suite.

### Task 2 — One authored Universe and concise cube content

Replace the active POC content registry with one `POC.universe.rs` referencing one arbitrary-named Phenomenon definition and reusable `Cube.geometry.rs`. Keep authored content data-first, scale-local, and address-agnostic. Use a sibling companion folder for actual model component definitions only where needed. Remove gravity, orbit, solar-system, alternate cube-universe and legacy scenario source from the active POC. Keep source-side `#[path]` glue and normal LSP visibility.

**Files:** `crates/usf-poc/usf-content/**`, `crates/usf-poc/src/usf_content/**`, POC content invariants.

**Verification:** formatting and compile the POC content against the Task 1 Core types; inspect `rg` for active Gravity/Orbit/SolarSystem/CubeUniverse references and remove them.

### Task 3 — POC engine plugins, materialization, and runtime surface

Replace monolithic legacy state installation with one explicit POC plugin group configured by the single Universe definition. Add only the engine-owned traversal/materialization components required to produce the nested scale-path models and expose stable observation/commands to the workbench. Keep models as separate ECS entities linked to one logical Phenomenon. A prepared Universe is materialized before stepping. Maintain one writer for accepted state.

**Files:** `crates/usf-poc/src/**`, related Core-facing runtime types only if strictly required, focused documentation.

**Verification:** `cargo check -p usf-poc`; a temporary non-test harness should materialize the S+35 root and a selected nested path through S−35 and report each scale, unique address, bounded local coordinates, and stable logical identity. Delete temporary harness artifacts afterward.

### Task 4 — Downstream workbench and branch cleanup

Make the runtime workbench start the one POC Universe and provide explicit scale navigation through S+35…S−35 using POC observation/command contracts. Preserve or simplify generic UI components downstream; do not reintroduce POC geometry logic in UI code. Remove dead workbench adapters that exist only for deleted scenarios. Update architecture/research/todo documents with the proved contracts and remaining gaps.

**Files:** `crates/usf-runtime-workbench/**`, `crates/usf-runtime-workbench-ui/**` only where API consumption requires it, `docs/**`.

**Verification:** `cargo check --workspace`; launch the workbench when the native environment supports it and verify scale navigation visually. If display launch is unavailable, state that explicitly and retain the compile/harness evidence. Final `rg` must show one active Universe and no legacy gravity/scenario API.

## Interfaces

- Task 2 consumes the Core scale/position/address API from Task 1.
- Task 3 consumes the authored Universe and geometry/model types from Task 2 and the Core types from Task 1.
- Task 4 consumes the POC runtime observations/commands from Task 3.

## Review focus

- Is S+35 coarse and S−35 fine, and is the scale conversion direction correct?
- Does the addressed child model remain a scale-local part of the one cube rather than a cloned second cube?
- Does the content API avoid region/address concepts while the engine still owns path traversal and entity creation?
- Are content entries concise and their companion folders cohesive rather than empty-category scaffolding?
- Is plugin composition explicit without treating plugin order as runtime schedule order or an isolation guarantee?
- Has old gravity/orbit/multiple-universe code actually left the active POC and workbench paths?
- Is the implementation materially smaller/easier to navigate than the active legacy POC paths it replaces?
