# USF POC Content Authoring Implementation Plan

> **For agentic workers:** Use the approved design in `docs/superpowers/specs/2026-12-24-usf-poc-content-authoring-design.md`. Keep work on `main`, preserve unrelated changes, and do not add tests.

**Goal:** Keep authored concept units in a sibling `usf-content/` directory while moving module glue and supporting implementation into ordinary `src/` modules; make each Universe the semantic composition root.

**Architecture:** Source-side collection modules expose typed authored units from the sibling `usf-content/` directory. `POC.universe.rs` is the POC's explicit composition root: it owns its definition and inventory, then uses generic `usf-bevy-host` operations to install that content. Gravity is content and has no Core or gravity-specific Bevy adapter. No build script or generated Rust is involved.

**Tech Stack:** Rust 2021, existing `usf-core`, existing `usf-bevy-host`, current workspace.

**Spec:** `docs/superpowers/specs/2026-12-24-usf-poc-content-authoring-design.md`

## Global Constraints

- `usf-content/` is a directory inside the `usf-poc` package, not a crate.
- Ordinary POC support modules live under `src/`; authored concept units live under `usf-content/`.
- A Universe registration is the single semantic registration boundary; its composition method explicitly names typed members and their initial state.
- Content files remain ordinary compiler-visible Rust modules, with explicit `#[path]` only for the pack entry and descriptive filenames.
- Do not retain the old flat module API through compatibility re-exports; update all in-repository callers to the nested collection paths.
- Do not add tests, graph tooling, automatic linker registration, or speculative Core abstractions.
- Preserve unrelated working-tree changes and use the current `main` branch.

## Review Focus

- A compiled but unreferenced concept must not silently appear in a Universe inventory or runtime.
- A Universe's fields, mechanisms, and initial state must remain internally coherent when moved into the content pack.
- Generic host operations must not become an authoring registry; Gravity-specific composition belongs to the POC Universe content.
- Existing runtime workbench callers must retain the observable POC behavior and inventory they need.
- Files with dotted conceptual suffixes must be discoverable and correctly included by Rust tooling.

### Task 1: Establish the content pack module root

**Files:**
- Create: `crates/content/usf-poc/usf-content/mod.rs`
- Modify: `crates/content/usf-poc/src/lib.rs`

- [ ] Create a content root that exposes the existing concept collections without changing their behavior.
- [ ] Add one `#[path]` module declaration from `src/lib.rs`; do not add per-concept registration in `src/`.
- [ ] Compile `usf-poc` offline and confirm existing callers still resolve.

### Task 2: Move authored units into concept collections

**Files:**
- Create: `crates/content/usf-poc/usf-content/{universes,phenomena,fields,kernels,classifiers,semantic_states}/...`
- Modify: `crates/content/usf-poc/src/...`

- [ ] Move authored definitions, representations, algorithms, classifier data, and semantic-state types into focused content files by concept kind.
- [ ] Keep each unit's descriptor adjacent to its implementation; preserve current IDs, validation, and behavior.
- [ ] Keep host installation and Bevy-specific code outside `usf-content/`.
- [ ] Run scoped rustfmt and offline workspace compilation; inspect all changed paths for accidental UI or Core coupling.

### Task 3: Make Universe composition own nested registration

**Files:**
- Modify: `crates/content/usf-poc/usf-content/universes/...`
- Modify: `crates/content/usf-poc/usf-content/mod.rs`
- Modify: `crates/content/usf-poc/usf-content/universes/POC.universe.rs`
- Modify: runtime workbench call sites only where public API changes require it

- [ ] Make the selected Universe value reference its participating Phenomenon types/instances, Fields, Kernels, Classifiers, Semantic State, and initial state.
- [ ] Expose/register the Universe as one top-level unit; do not separately add its members to a global flat registration list.
- [ ] Build `DefinitionInventory` from the Universe's referenced units, avoiding duplicated declarations.
- [ ] Route generic host setup through the selected POC Universe composition; do not add gravity-specific host modules.
- [ ] Run offline workspace compilation and inspect the resulting POC source layout and changed public surface.

### Task 4: Remove obsolete authoring and inventory plumbing

**Files:**
- Modify/delete: superseded POC `src/` concept and catalog modules
- Modify: `crates/content/usf-poc/INVARIANTS.md`
- Modify: relevant architecture documentation if it describes the old layout

- [ ] Delete old modules and registration code only after all references use the content pack.
- [ ] Update invariant documentation to state the distinction between compile inclusion and Universe composition.
- [ ] Confirm no Definition Workbench or graph dependency is reintroduced.
- [ ] Run `cargo check --locked --workspace --offline`, scoped rustfmt checks, and `git diff --check`.
