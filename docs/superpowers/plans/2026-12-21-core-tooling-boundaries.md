# Core and Tooling Boundary Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Remove compile-time graph machinery and runtime host/inspection exchange from the USF Core crate while preserving the POC and workbench behavior.

**Architecture:** Move the graph model into a UI-free `usf-rust-composition-graph` crate. Move the current runtime protocol into `usf-runtime-workbench-api`, with Core identity/inventory as its only domain dependency. Split the runtime workbench into a generic UI library and the existing named binary as a POC-linking composition root.

**Tech Stack:** Rust, Vapor Rust 1.97.0, Cargo workspace.

**Spec:** `docs/superpowers/specs/2026-12-21-core-tooling-boundaries.md`

## Global Constraints

- Keep `usf-core` free of graph editor/codegen and UI projection exchange.
- Preserve graph validation and generated Rust behavior.
- Keep the runtime workbench binary named `usf-runtime-workbench`.
- Keep POC policy and Bevy integration in `usf-poc`.
- Do not add tests unless they protect a documented behavioral invariant; use existing suites as migration evidence.
- Work on `main`, preserve unrelated files, use Vapor Rust 1.97.0, and do not run broad formatting.

## Review Focus

1. Graph crate can build without any dependency on `usf-core` or UI crates.
2. Core no longer exports runtime host/inspection protocol or composition graph.
3. Runtime UI library can be built and tested without a production dependency on POC.
4. The binary still composes the POC and launches the same runtime workbench.
5. Workspace graph/configuration has no dependency cycles or duplicated graph implementation.

---

### Task 1: Extract Rust composition graph tooling

**Files:** move `crates/usf-core/src/composition_graph/*` to `crates/composition/usf-rust-composition-graph/src/`; update root workspace, the POC build dependency/import, and comptime workbench imports.

- [x] Add `usf-rust-composition-graph` as a workspace crate with serde only.
- [x] Move graph/catalog/codegen source without semantic changes; keep POC projection types in POC.
- [x] Update the POC build dependency/import and comptime workbench; remove graph module from Core and POC’s public API.
- [x] Run `cargo +1.97.0 test --locked -p usf-rust-composition-graph -p usf-poc -p usf-comptime-workbench`; all passed.
- [x] Commit the extraction with a descriptive message (included in the integrated boundary commit).

### Task 2: Move runtime host and exchange protocol out of Core

**Files:** create `crates/integrations/usf-runtime-workbench-api`, move the runtime contract from `crates/usf-core/src/runtime.rs`, update Core exports and POC/workbench dependencies/imports.

- [x] Create `usf-runtime-workbench-api` depending on `usf-core`; preserve the public contract and behavior initially.
- [x] Remove `runtime` module and its runtime-only reexports from Core.
- [x] Migrate POC and consumers to the explicit runtime API crate.
- [x] Document that this crate is an integration boundary, not a Core or POC module.
- [x] Run Core, runtime API, POC, and workbench test suites; all passed.
- [x] Commit the runtime protocol extraction (included in the integrated boundary commit).

### Task 3: Separate runtime UI from its POC composition root

**Files:** move UI modules to `crates/apps/usf-runtime-workbench-ui`; keep `crates/apps/usf-runtime-workbench` as the binary package and launch adapter.

- [x] Make `usf-runtime-workbench-ui` a library depending on Core/runtime API; put its POC dependency under dev-dependencies only.
- [x] Change UI session construction to accept an opaque runtime state supplied by the caller.
- [x] Reduce the `usf-runtime-workbench` binary to POC state creation and UI launch; preserve the package/binary name.
- [x] Run both UI-library and binary tests/builds with Vapor Rust 1.97.0; all passed.
- [x] Commit the composition-root split (included in the integrated boundary commit).

### Task 4: Reconcile maps and review the integrated dependency graph

- [x] Update the Living Research Map, Pseudo-Architecture, and Stage 1 ownership statements.
- [x] Confirm `usf-core` has only semantic Core modules and no graph/runtime API dependencies.
- [x] Run all affected package suites, scoped formatting, `git diff --check`, and a fresh independent review.
- [x] Commit the final documentation and review evidence (included in the integrated boundary commit).
