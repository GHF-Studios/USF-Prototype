# SDD ledger — plan: /home/leslieghf/RustroverProjects/USF-Prototype/docs/superpowers/plans/2026-12-21-storage-independent-fields-and-kernels.md

## Setup
- Explicit owner instruction: use `main`, commit completed tasks with descriptive messages.
- Base HEAD before implementation: `f4bf4e1074fcff7f3fbd5a8955e4aec192787405`.
- Existing user/task-local changes before implementation: design spec modified; implementation plan untracked. No product-code changes in this task.
- Repo instructions: no `AGENTS.md`/`CLAUDE.md` found.

## Pre-flight conflict scan

| Tasks | Shared file/interface | Producer / consumer and finding | Ruling |
|---|---|---|---|
| 1 + 2 | `crates/usf-core/src/lib.rs`, Core `DefinitionInventory` | Task 1 exports FieldRead/Kernel descriptor; Task 2 exports runtime property commands and updates shared fixtures. Ordered Task 1 before Task 2; no conflicting ownership. | Keep sequential; Task 2 consumes Task 1 result. |
| 1 + 3 | Core field/definition API | Task 1 provides FieldRead and KernelDefinition; Task 3 implements FieldRead and populates definitions. | Task 3 must use exact Task 1 API and IDs from plan; sequential dependency. |
| 2 + 3 | Core runtime DTO/commands | Task 2 defines property snapshots, create/remove/set commands and outcomes; Task 3 owns validation and allocation. | Task 3 implements the POC side against Task 2 API; sequential dependency. |
| 3 + 4 | POC observation snapshots and provider data | Task 3 changes the projection contract/data available; Task 4 adapts pages to it. | Finish Task 3 before Task 4; no duplicate source ownership. |
| 3 + 5 | POC inventory and research map | Task 3 produces declarations; Task 5 documents evidence and open questions. | Task 5 records only implemented, verified state; sequential. |

| Task | Internal consistency scan | Ruling |
|---|---|---|
| 1 | Tests target a non-map sampler, map sampling, Option/Error distinction, and inventory declarations; files include Core exports. | Consistent. |
| 2 | DTOs/commands are generic transport; POC validates/allocates and workbench fixtures consume outcomes. | Consistent; preserve compatibility through explicit updates, not Core policy. |
| 3 | POC owns physical state, Field implementations, gravity function, and authored inventory; graph catalogs lose only obsolete stored-Field binding and remain current Rust-call/Field-binding schema. `src/lib.rs` is included. | Consistent with spec and avoids expanding Core graph schema. |
| 4 | Pages adapt to Task 2/3 projections; nested sample scroll is removed from inside the Fields outer scroll. | Consistent. |
| 5 | Research map claims evidence, not closure; final combined tests and review after integration. | Consistent. |

## Rulings
- The composition graph schema stays unchanged in this pass. Its current catalog describes Rust calls and Field bindings; the explicit DefinitionInventory describes Phenomenon, Field, Kernel, and classifier dependencies. This keeps the approved Core boundary small. Cost if wrong: authored runtime composition remains less semantically explicit than the inventory and may need a later graph-language design.

## Task 1 status
- Implementer: `/root/implement_field_contracts`.
- Base before Task 1: `732cb3f2ad53bfd1bb1d41e23a49f02b82164f52`.
- Acceptance gate: TDD evidence and `cargo test --locked -p usf`; task reviewer after commit.

## Task 3 plan adjustment after POC preflight
- Finding: the existing POC Bevy host only registers callbacks against `Field<K>`; moving physical state out of the stored `Vec<PointMass>` Field requires a POC-local typed state resource/system hook in `crates/content/usf-poc/src/runtime.rs`.
- Ruling: add that file and the smallest POC-local adapter to Task 3; do not extend Core runtime or composition graph schemas. For explicit scalar semantics, the POC mass sample is exact point-source mass at a Phenomenon's position (sum coincident masses; no sample elsewhere), and gravity iterates unique source positions to avoid double counting. Cost if wrong: mass visualization is sparse at arbitrary lattice probes; it can later gain a separately authored sampled representation without changing Core.

Task 1: complete (commits 732cb3f..2bced1f, review clean)
- Independent task review: spec compliant; quality approved; no findings.
- Evidence: Vapor Rust 1.97.0 `cargo +1.97.0 test --locked -p usf` passed 11 tests; scoped rustfmt and `git diff --check` passed.
- Integration note: Task 1 added explicit Kernel and classifier Phenomenon input type IDs; Task 2/3 consume them.

## Task 2 status
- Implementer: `/root/implement_phenomenon_runtime_contracts`; base before Task 2: `0f05b9243815e2936842b70483ce45f6496801c5`.
- Task 2 complete: commits `0f05b92..e9080d0`, independent review clean and approved; 15 Core tests passed on Vapor Rust 1.97.0.
- Staged integration ruling: adding inventory fields and RuntimeCommand variants changes downstream crate interfaces; Task 2 verifies Core, Task 3 migrates the POC, Task 4 migrates the workbench, and the combined workspace verification is reserved for Task 5. This keeps changes reviewable by layer; intermediate commits are not guaranteed to build every downstream crate.

Task 2: complete (commits 0f05b92..e9080d0, review clean)
- Independent task review: spec compliant; quality approved; no findings.
- Evidence: Vapor Rust 1.97.0 `cargo +1.97.0 test --locked -p usf` passed 15 tests; scoped rustfmt and `git diff --check` passed.

## Task 3 status
- Initial implementation: `d8bebfb` (`WIP Commit`), based on `5f01ea9`.
- Initial independent review: one Important compile finding (two removed orbital imports remained in use); test overlap was Minor.
- Fix commit: `92ca48e` (`fix gravity phenomenon field contract integration`). Re-review: prior finding addressed; no new breakage.
- Evidence from Vapor Rust 1.97.0: `cargo +1.97.0 test --locked -p usf-poc` passed 74 unit and 7 integration tests; zero warnings. Scoped rustfmt and `git diff --check` passed.
- Test discipline ruling: retain tests protecting field semantics, non-map Kernel sampling, missing/error distinction, command atomicity/identity, per-probe projection, and evolution/orbit behavior. Remove duplicate lifecycle and inventory assertions. Durable rationale is in `crates/content/usf-poc/INVARIANTS.md`.
- Plan deviation: `composition.rs` and `build.rs` needed no changes; existing generic graph value-call generation supports the PointMass installation dependency. The graph schema stayed unchanged.
- Scope note: the user raised a new question about whether Core `runtime.rs` and `composition_graph` belong in Core. Keep this as an open architecture question for the next discussion; Task 3 did not relocate either boundary.
- At Task 3 completion, two local runtime-workbench fixture changes adapting optional `source_field_id` remained unstaged. Task 4 preserved and incorporated them into its reviewed commit.

## Task 4 status
- Commit: `a50ac7d` (`show phenomenon state and spatial field samples`), based on `fa1bbd8`.
- Independent review: approved; no findings. The review confirmed property edits/create/remove use the Core command contract, session focus changes track returned identities, and scalar mass/vector gravity remain distinct provider sources.
- Evidence from Vapor Rust 1.97.0: `cargo +1.97.0 test --locked -p usf-runtime-workbench` passed 66 tests; scoped rustfmt and `git diff --check` passed.
- Added three focused tests for distinct Field samples, rendered probe ordering/errors, and Phenomenon edit/duplicate/remove selection flow; adapted 63 existing tests. No desktop/manual visual run was performed.
- Plan/current-code ruling: computed rows are rendered in `fields_inspector`'s outer ScrollArea; `fields_view_controls` contains the spatial visualization. No nested sample ScrollArea remained in the task baseline. Keep rows in the inspector and do not relocate them merely to match the stale plan wording. Cost if wrong: inspector and viewport responsibilities could become less clear.
- Process note: three uncovered tests were added after the initial migration run exposed stale assertions, rather than all being written red-first as the original plan phrased. This followed the user's newer request to keep only tests protecting named invariants; no extra duplicate tests were added.
- Open owner question remains: whether Core runtime contracts and composition graph belong in Core. This task consumed existing Core contracts and did not decide or relocate those boundaries.

## Final integration evidence and user boundary feedback
- Before the final Core test cleanup, combined Vapor Rust 1.97.0 verification passed: Core 15, POC 74 unit + 7 integration, runtime workbench 66.
- `git diff --check` passes for the pending documentation edits. Only the Living Research Map and Pseudo-Architecture documents were modified after the last product commit; no unrelated local changes were present.
- User's current test bar: tests should protect a truly valuable invariant, and the invariant should be explained in durable documentation. The implementation already removed redundant lifecycle/inventory checks and added `crates/content/usf-poc/INVARIANTS.md`; plan guidance now records this bar. Do not add a test merely to mirror a DTO variant.
- User explicitly reopened whether `crates/usf-core/src/runtime.rs` and `composition_graph` belong in Core. This plan consumed the existing contracts but made no relocation or ownership ruling. Keep both as unresolved boundary questions for the next discussion.
- User also emphasized that the next mountain of work depends on insights from another conversation. Finish this current implementation/research reconciliation, then invite those insights before choosing new architecture work.

## Independent final review and Core test cleanup
- Read-only final review confirmed the current research-map and pseudo-architecture descriptions are factually accurate and preserve open ownership questions.
- Review evidence: `composition_graph` contains Rust-call catalogs, UI-facing signatures, and Rust statement generation (`crates/usf-core/src/composition_graph`), while POC currently re-exports it. It is not a USF semantic contract. `runtime.rs` is mixed: lifecycle interfaces are used by POC/workbench, alongside UI-shaped property/sampling DTOs and trajectory projection. This is evidence for a split/boundary redesign, not a decision to preserve either module in Core.
- Following the user's test bar, removed three Core tests that only round-tripped command DTO shape, optional source ID shape, or trajectory DTO construction. Added `crates/usf-core/INVARIANTS.md` explaining the higher-value Core invariants and test rationale. Existing POC invariant documentation remains in place.
- Final combined verification after this cleanup is still required; record its exact result before committing.
- Final combined Vapor Rust 1.97.0 verification after Core test cleanup: Core 12, POC 74 unit + 7 integration, runtime workbench 66; all passed. `git diff --check` passed. The Core package-wide fmt check reports pre-existing formatting differences in `composition_graph/graph.rs` and `composition_graph/mod.rs`; only the changed `runtime.rs` was formatted to avoid unrelated edits.
