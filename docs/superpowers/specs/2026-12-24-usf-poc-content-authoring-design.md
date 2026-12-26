# USF POC Content Authoring Design

## Intent

Make the POC's authored universe easy to understand by browsing Rust files. The POC package has ordinary integration/build source in `src/` and an authored Rust content pack in the sibling `usf-content/` directory. The content pack is not a crate, external asset format, graph editor, or workbench.

## Goals

- Organize authored Rust by concept kind: Universes, Phenomena, Fields, Kernels, Classifiers, and Semantic State.
- Keep each concept's data, behavior, and inspectable metadata together in a focused file implementing its relevant contract.
- Make a Universe the composition root. The POC registers a Universe once; its Rust definition explicitly names the content units, settings, and initial state that belong to it.
- Keep ordinary content authoring within `usf-content/`. Adding a unit to a Universe edits the Universe's composition, not host/integration source or a global flat registration list.
- Derive the Universe's inspectable inventory from what it references, rather than maintaining a second independent list.

## Non-goals

- A separate `usf-content` package or crate.
- Automatic linker registration, code generation, a node graph, or a new content language.
- New simulation domains, scale support, or broader USF Core abstractions.
- Treating compilation module declarations as semantic Universe registration.

## Approaches

1. Keep concept modules under `src/` and only add a Universe catalog. This does not deliver the requested visual boundary between integration source and authored content.
2. Put Rust content in a sibling `usf-content/` directory, included through one fixed crate entry, with small collection module declarations. The Universe owns its nested composition. **Selected:** it gives the requested browseable authoring surface without another package or runtime registry.
3. Make `usf-content` a separate crate. This adds a package boundary without a need for independent consumers and is outside the request.

## Design

The crate's existing `src/lib.rs` remains the stable entry point. One ordinary Rust module declaration uses `#[path = "../usf-content/mod.rs"]` to reach the pack; no `build.rs`, `include!`, generated source, or proc macro is needed. Under `usf-content/`, normal collection modules expose focused files such as `PointMass.phenomenon.rs`, `Mass.field.rs`, and `Gravity.kernel.rs`, using `#[path]` only where a descriptive filename differs from its idiomatic Rust module identifier.

Module inclusion answers “what Rust code is compiled?” A Universe definition answers “what authored pieces make up this Universe?” These are separate. A collection may make types available to Rust without registering them into a particular Universe. The Universe's one explicit, instance-level composition method names the typed declarations that participate and derives its inspectable inventory from them. The composition remains ordinary Rust; it needs no marker instances or second descriptor catalog. Runtime values and settings remain owned by the POC Universe definition. That content unit composes itself through generic `usf-bevy-host` operations; no gravity-specific adapter sits in the host integration layer. Since the files remain ordinary Rust modules in Cargo's crate graph, compiler diagnostics name the authored file and rust-analyzer can resolve the same module tree for navigation and completion.

Content files use the existing typed Rust contracts and nearby descriptor functions unless a concrete repeated pattern justifies a macro. No universal trait is added merely to make all concept kinds look alike. In-repository callers name the new nested paths directly; no flat compatibility re-exports are retained.

## Constraints and open implementation choices

Preserve behavior for existing in-repository callers, updating their imports to the new paths. Do not retain obsolete public paths for hypothetical outside consumers. Keep USF Core small and unchanged unless the current contracts demonstrably prevent this composition. Keep generic Bevy integration in `usf-bevy-host`; content-specific composition belongs to the POC Universe unit. Do not add tests; validate with focused formatting, compilation, and existing invariant documentation.
