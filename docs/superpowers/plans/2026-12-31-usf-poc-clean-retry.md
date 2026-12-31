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

### Task 2 — Replace the POC interior: authored cube and engine composition

Replace the active POC content and runtime together. The old runtime imports Gravity, Orbit, scenario, and alternate-Universe types directly from content across its transition, observation, command, and ECS integration modules; separating content deletion from the runtime replacement would either leave those mechanisms active or require a temporary compatibility maze.

Create one concise `POC.universe.rs`, one arbitrary-named logical Phenomenon entry, and one reusable `Cube.geometry.rs`. Keep content data-first and address-agnostic. Use sibling folders only when an authored entry has real supporting responsibilities; compose them with ordinary `#[path]`/`mod` declarations and curated re-exports. Implement reusable mesh/extent ECS machinery and the scale-path traversal/materialization in POC `src/`, not inside the content entries. One logical identity must have distinct scale-local model entities down a selected bounded path; content must not name regions, child cells, or address machinery.

Install the POC through an explicit `PluginGroup` configured by the single Universe definition. Keep one POC Universe, one non-fractal featureless cube, and one authoritative runtime state. Remove the old gravity/orbit/Solar-System/alternate-Universe content and the directly coupled runtime implementation instead of preserving it as renamed compatibility code. Do not solve presentation composition in this task beyond exposing stable model observations; that is downstream.

**Files:** replacement of `crates/usf-poc/src/**` and `crates/usf-poc/usf-content/**`; focused invariants and progress docs.

**Verification:** format and `cargo check -p usf-poc`; a temporary non-test harness should install the plugin group and materialize the S+35 root plus selected path through S−35, reporting 71 unique scale/address realizations with bounded coordinates and one logical Phenomenon identity. Remove temporary harness artifacts afterward. Search active POC source/content for Gravity/Orbit/SolarSystem/alternate-Universe leftovers.

### Task 3 — Downstream workbench and branch cleanup

Make the runtime workbench start the one POC Universe and provide explicit scale navigation through S+35…S−35 using POC observation/command contracts. Preserve or simplify generic UI components downstream; do not reintroduce POC geometry logic in UI code. Remove dead workbench adapters that exist only for deleted scenarios. Update architecture/research/todo documents with the proved contracts and remaining gaps.

**Files:** `crates/usf-runtime-workbench/**`, `crates/usf-runtime-workbench-ui/**` only where API consumption requires it, `docs/**`.

**Verification:** `cargo check --workspace`; launch the workbench when the native environment supports it and verify scale navigation visually. If display launch is unavailable, state that explicitly and retain the compile/harness evidence. Final `rg` must show one active Universe and no legacy gravity/scenario API.

### Task 4 — Downstream workbench and branch cleanup

Make the runtime workbench start the one POC Universe and provide explicit scale navigation through S+35…S−35 using POC observation/command contracts. Preserve or simplify generic UI components downstream; do not reintroduce POC geometry logic in UI code. Remove dead workbench adapters that exist only for deleted scenarios. Update architecture/research/todo documents with the proved contracts and remaining gaps.

**Files:** `crates/usf-runtime-workbench/**`, `crates/usf-runtime-workbench-ui/**` only where API consumption requires it, `docs/**`.

**Verification:** `cargo check --workspace`; launch the workbench when the native environment supports it and verify scale navigation visually. If display launch is unavailable, state that explicitly and retain the compile/harness evidence. Final `rg` must show one active Universe and no legacy gravity/scenario API.

## Interfaces

- Task 2 consumes the Core scale/position/address API from Task 1.
- Task 3 consumes the POC runtime observations/commands from Task 2.

## Review focus

- Is S+35 coarse and S−35 fine, and is the scale conversion direction correct?
- Does the addressed child model remain a scale-local part of the one cube rather than a cloned second cube?
- Does the content API avoid region/address concepts while the engine still owns path traversal and entity creation?
- Are content entries concise and their companion folders cohesive rather than empty-category scaffolding?
- Is plugin composition explicit without treating plugin order as runtime schedule order or an isolation guarantee?
- Has old gravity/orbit/multiple-universe code actually left the active POC and workbench paths?
- Is the implementation materially smaller/easier to navigate than the active legacy POC paths it replaces?
