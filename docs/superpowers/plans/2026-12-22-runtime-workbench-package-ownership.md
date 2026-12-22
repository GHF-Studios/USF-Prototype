# Runtime Workbench Package Ownership Implementation Plan

**Goal:** Make the runtime workbench package own its UI, interaction protocol, and POC adapter while keeping USF Core and POC simulation content separately owned.

**Architecture:** Consolidate `usf-runtime-workbench-ui`, `usf-runtime-workbench-api`, and `usf-gravity-runtime-adapter` into modules of `usf-runtime-workbench`. Keep the reusable-in-repository Bevy host and Rust composition graph as separate packages because they have distinct integration and graph-composition responsibilities. Rename the Definition Workbench executable from the misleading `comptime` name.

**Tech Stack:** Rust workspace, Cargo, Bevy ECS, egui/eframe.

**Spec:** Approved runtime workbench boundary proposal in the current conversation; `docs/USF-Workbench-Direction.md`.

## Global Constraints

- Keep USF Core focused on fundamental USF contracts; do not move workbench interaction DTOs there.
- Keep concrete simulation content and algorithms in `usf-poc`.
- Do not assume consumers outside this repository.
- Do not add automated tests; verify with a locked workspace/examples compile.
- Preserve the Living Research Map's prior evidence as historical and record the new package boundary.

## Review Focus

- The runtime app remains the sole composition root for the statically selected POC.
- UI modules use only the app-owned workbench protocol and Core contracts, not POC implementation details.
- POC adapter modules can implement the app protocol without introducing a crate dependency cycle.
- Existing runnable examples continue to compile or are explicitly removed when their external-consumer claim no longer applies.

## Tasks

### Task 1: Consolidate runtime app code

Move UI, protocol, and POC runtime adapter sources into focused `src/ui`, `src/runtime_api`, and `src/poc_runtime` modules in `crates/apps/usf-runtime-workbench`. Move applicable examples and graph build inputs into that package. Update module paths and dependencies, then remove the three superseded manifests.

### Task 2: Rename Definition Workbench

Rename the executable package and folder to `usf-definition-workbench`, update workspace membership, references, and Cargo.lock.

### Task 3: Refresh current architecture evidence

Update current architecture docs and README package references. Append a Living Research Map entry describing the consolidation and which portability claims remain open.

### Verification

Run `cargo check --locked --workspace --examples` and `git diff --check`. Do not run tests.
