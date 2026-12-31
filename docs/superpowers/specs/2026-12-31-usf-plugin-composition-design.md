# USF Plugin Composition and Scale-Local Authoring

**Status:** approved architectural direction; implementation details below are the proposed first application of that direction.

> The plugin-composition decisions remain relevant. The cube-only proof scope
> and implementation-evidence section below describe the design-time proposal
> and were later superseded by the scale-local fractal proof. Current behavior
> and remaining acceptance checks are in [`docs/usf-todo.md`](../../usf-todo.md).

## Intent

Structure USF and its content so a very large codebase remains navigable and independently changeable. Use Rust crates/modules to control code ownership and visibility, Bevy-style plugins to install coherent capabilities, plugin groups to compose installations, and schedules/system sets to express runtime order. The cube POC is the first concrete proof of this structure.

The engine gives content typed positions, scales, and other meaningful inputs. Content can use those values or author positions directly without knowing about region/address traversal. The engine owns generic traversal and entity creation. Content remains scale-local and declares what its Phenomenon Models do at each scale.

## Goals

- Keep `usf-core` small and ECS-independent; keep ECS concepts in `usf-ecs` and application/plugin composition in `usf-app`.
- Use crate/module visibility and narrow shared types as the real code-dependency controls.
- Use a plugin for a coherent installable capability, not automatically for each source file or data type.
- Use plugin groups to compose related plugins and define installation order.
- Use schedules and system sets for runtime ordering; do not rely on plugin install order to order systems.
- Keep sibling capabilities independent: they may depend on lower-level shared contracts, but not on one another's private implementation.
- Keep authored content as focused, statically compiled Rust modules. Geometry, Phenomenon identity/model data, and engine machinery have separate responsibilities.
- Preserve the fixed S+35…S−35 scale ladder in Core for this proof. Position and scale are normal typed content-facing concepts; region addresses remain engine machinery.
- Make logical model selection observer-relative and content-authored, including coarse models for distant relevant things and finer local subregions nearby. Keep mesh/detail fidelity distinct from this selection.
- Use one POC Universe and a cube-only scenario to exercise the composition structure.
- Preserve ordinary Rust source locations and language-tooling support for `usf-content/` files.

## Non-goals

- Do not build an architecture specifically to hit a line-count target or pre-create infrastructure for hypothetical millions of lines.
- Do not make every file, component, resource, or system a plugin.
- Do not treat plugin grouping as compile-time isolation or automatic dependency validation.
- Do not add a generic plugin-discovery framework, dynamic loading/reflection system, or mandatory build-script DSL without a concrete content-authoring need.
- Do not put region/address types into Phenomenon content merely because the engine uses them internally.
- Do not add a new physical domain or restore old gravity/Solar System content to the cube-only retry.
- Do not grow the test suite. Verify with compilation and the agreed interactive cube proof; use temporary checks when needed without making them a new permanent test pile.

## Accepted structure

```text
Rust crates/modules and visibility
  └─ own code and constrain compile-time dependencies

Plugin
  └─ installs one coherent capability's ECS machinery into an App

PluginGroup
  └─ composes plugins and controls installation order/configuration

Schedule + SystemSets
  └─ control runtime system order and grouping
```

Plugin groups do not make siblings independent. Independence comes from the compile-time dependency graph and the types exposed between modules. Runtime behavior comes from schedules and system-set dependencies. A plugin may install several component types, resources, systems, messages, observers, or schedules when those parts jointly implement one capability.

The POC's Universe composition remains authored data/content composition; it is not the engine and not a workbench graph. A POC-level plugin group installs the engine capabilities required by that Universe and its runtime. The exact mapping between capability groups and Universe content registration should stay small and explicit.

`usf-content/` remains ordinary Rust code statically included by a source-side module tree, so definitions keep normal compiler and language-server locations. `src/` owns engine/POC integration and plugin assembly. A content file may implement a trait or use a macro when that gives it a constrained, clear authoring surface; build-time generation is reserved for a demonstrated need.

## Approaches considered

1. **Crates/modules alone, with direct ad hoc setup.** This can enforce code ownership, but leaves application composition and optional capability installation tangled in a central setup routine. It does not use the already available `Plugin`/`PluginGroup` surface to express feature composition. Not selected.
2. **Plugins as the entire architecture, with one plugin per file/type.** This overstates Bevy's composition mechanism and creates shallow installation wrappers. Plugin code can configure a shared App, so this does not enforce sibling independence. Not selected.
3. **Layered crates/modules plus capability plugins and explicit groups.** Compile-time boundaries own visibility and dependency direction; plugins install coherent capabilities; groups compose them; schedules express runtime order. Selected because each mechanism owns a distinct responsibility and Bevy 0.20.1 already supplies the plugin and scheduling machinery.

## First application to the cube POC

The first implementation should use existing `usf-app::{Plugin, PluginGroup}` and `usf-ecs` primitives rather than recreate them. The current POC integration registers its advance system through a direct setup path; the new composition should make installation visible at the POC root. Keep the actual accepted simulation transition authoritative in one POC-owned path even if its required data and systems are installed by several capability plugins.

The cube content remains scale-local and address-agnostic. The engine may pass typed position/scale context to a model or use authored positions to perform generic traversal and materialization. A scale-local model is a **Phenomenon Model**; the cross-scale logical identity remains a **Phenomenon**. `Cube.geometry.rs` is a reusable content unit separate from any particular Phenomenon definition; its exact internal data/procedure shape remains open until the cube consumer establishes the smallest useful contract.

## Consequences and open details

- A plugin group is a setup/composition API, not an execution graph. Dependencies needed for compile-time isolation must be visible in the crate/module graph.
- Plugin groups can order installation, but runtime sequencing belongs to Bevy schedules/system sets.
- A shared observer context can inform distinct, content-authored logical-model and presentation-fidelity policies. Their exact input/output types are not decided here.
- Position and Scale need typed Core-facing contracts. Address traversal and region identity are engine machinery and must not leak into content APIs unless an actual authored behavior needs a value derived from them.
- The first slice should not introduce a global manifest or auto-registration system unless the cube composition proves explicit composition inadequate.
- Codebase growth is handled by maintaining coherent module depth and dependency direction, not by multiplying crates or plugins in anticipation of a line count.

## Implementation evidence at drafting time

- Workspace members include `usf-core`, `usf-ecs`, `usf-app`, `usf-poc`, and downstream workbench crates.
- `usf-app` already provides a `Plugin` trait and ordered `PluginGroupBuilder`.
- The POC currently installs its main advance path directly in `ecs_integration::schedule`; no POC plugin group expresses its capability composition yet.
- `crates/usf-poc/src/usf_content/` uses `#[path]` modules to include authored files from `crates/usf-poc/usf-content/`, which preserves ordinary Rust source locations.
- Existing POC content includes gravity and other old scenarios. Those are historical input only; the clean retry remains cube-only.


## Concrete first-pass contracts

### Authored file and companion-directory convention

A dotted content entry such as `Whatever.phenomenon.rs` may have a sibling `Whatever/` directory for focused implementation modules. The dotted file is the authored facade and explicitly composes that folder with ordinary Rust `#[path]`/`mod` declarations and curated re-exports. The subfolder may contain `types.rs`, `functions.rs`, `constants.rs`, `components.rs`, `resources.rs`, `systems.rs`, or `run_conditions.rs` when those responsibilities exist. Do not create empty files or a plugin per file just to satisfy a naming template. Keep the whole arrangement statically compiled and discoverable by rust-analyzer; do not generate or copy source through `build.rs`/`include!`.

### Scale-local model and engine traversal seam

For the cube proof, a **Phenomenon** is the cross-scale logical identity. A **Phenomenon Model** is one scale-local realization and therefore one or more ECS entities. The engine owns scale-path/address traversal, parent links, and entity creation. Authored content sees typed scale and position/extent values and may author a placement; it does not receive or name region addresses. The first implementation will use a bounded, selected address path rooted at the authored cube and derived from the observer's current scale-local anchor. It will not enumerate the full 1000-way subdivision tree. Each descent step chooses one child cell per axis, preserving bounded local coordinates; residency around that path is only added if the proof needs it.

The scale-local model interface is deliberately data-first: the cube content selects a reusable geometry capability and supplies extent/placement values; engine code maps that typed model to its internal address and ECS realization. A traversal callback or generic model factory is not introduced until a second content consumer proves it necessary. The first proof needs to show distinct model entities on the single nested path across all 71 scales, with scale and address observable for debugging.

### Universe and plugin assembly seam

There is one authored POC Universe definition. The root POC plugin group is configured with that definition and composes the small engine plugins that materialize the Universe and expose its runtime state. The definition remains data/content; plugin implementations in `src/` own the Bevy integration. Installation is explicit and occurs before the app begins stepping. The group is not an implicit plugin dependency solver: compile-time module boundaries own dependencies, plugins install cohesive runtime capabilities, and schedules/system sets order runtime behavior.

The cube proof's only active startup scenario is the POC Universe itself. Old gravity, orbit, solar-system, and separate cube-universe examples are removed from the active POC surface; Git history remains their archive.
