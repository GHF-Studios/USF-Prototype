# USF / POC Development Checklist

**Status:** Active cube-only proof on `usf-poc-clean-retry` (31 December 2026).
The previous gravity, orbit, Solar System, and fractal-cube checklist is kept at
[`docs/archive/usf-todo-2026-12-30-gravity-era.md`](archive/usf-todo-2026-12-30-gravity-era.md).
Its completed items describe an older branch state and are not claims about this
branch. Detailed research history remains in the [Living Research Map](USF-Living-Research-Map.md).

**Architectural target:** keep `usf-core` small and ECS-independent; keep POC
engine and hosting behavior in `usf-poc/src/`; keep concise, statically compiled
authored choices in `usf-poc/usf-content/`; keep `usf-ecs`, `usf-app`, and the
workbench downstream. Content names/chooses reusable capabilities. It does not
own region traversal, ECS plumbing, or reusable geometry algorithms.

**Current proof:** one Universe, one arbitrary-named logical Phenomenon, one
non-fractal featureless cube authored at S+35. One local unit represents `10^s`
metres. A bounded selected path has one scale-local Phenomenon Model at each
scale through S−35. Each finer model is a clipped subvolume of the same cube.
The first visual milestone inspects one selected scale at a time; it does not
claim composite rendering.

## 1. Core and content contracts

- [x] Core provides the fixed S+35…S−35 ladder, finite local positions, radix-10 child-cell selection/rebase, and structured scale-path addresses without ECS dependencies.
- [x] Core owns the address-cell half-open-boundary rule; POC additionally preserves membership in each clipped physical subvolume after inverse rebasing.
- [x] `POC.universe.rs` selects one authored Phenomenon; `Aster.phenomenon.rs` supplies its logical identity; `Cube.geometry.rs` supplies its geometry choice and values.
- [x] Content has no region, chunk, child-cell, or ECS address machinery.
- [x] The current mesh implementation is explicitly cube-specific (`CubeMesh`); no broad geometry framework is claimed by this proof.
- [x] Dotted authored modules may compose same-name sibling folders through normal Rust modules when real supporting responsibilities arise; empty category folders and plugin-per-file wrappers are not required.
- [x] POC plugin group assembles the actual installation capabilities; the group is not treated as an execution graph or a sibling-isolation mechanism.
- [ ] Keep source/content module ownership understandable as the next authored capability is added. Extract only a seam justified by a real second consumer.

## 2. One-cube scale path

- [x] One authored cube has side length one local unit at S+35 and remains one logical Phenomenon across scales.
- [x] Each scale-local Phenomenon Model is a distinct ECS entity with its scale, bounded geometry, address, parent, and stable realization identity.
- [x] Materialize only the selected ancestry path, not all 1,000 child cells at every step.
- [x] Preserve physical-volume clipping and distinguish original exterior faces from address-cell cuts.
- [x] Keep local anchors inside the selected solid and every ancestor’s physical half-open bounds, including floating-point boundary cases.
- [x] Keep realization IDs associated with structured addresses across path changes and revisits within one installed Universe.
- [x] Temporary non-test validation traversed all 71 scale-local models, checking scale order, address depth, stable logical identity, parent realization chain, finite mesh vertices, and in-bounds anchors; specific-scale observations returned one model and `All` returned 71 independent local models without an aggregate extent.
- [ ] Visually verify scale navigation from S+35 through S−35 and back in the running workbench.
- [ ] Show the selected scale-local region/address and bounded geometry clearly enough to distinguish a finer subvolume from an unrelated second cube.
- **Verification note (31 Dec 2026):** `cargo run -p usf-runtime-workbench` reached the application process, but this agent session has no native app/window control surface (`getState` reports no apps; launch/window methods are unavailable). Process startup is not visual acceptance; the two items above remain open for an interactive workbench session.

## 3. Workbench and runtime boundary

- [x] POC implements the backend-neutral Core observation contract without exporting ECS handles or making content depend on workbench code.
- [x] The runtime workbench starts only the authored POC Universe; scenario switching and default-S0 assumptions are removed.
- [x] The runtime observation projects one requested scale-local model at a time and does not invent time/frame metadata to satisfy old UI panels.
- [x] Remove user-facing all-scales/composite controls until a valid cross-scale projection exists.
- [ ] Confirm the workbench’s scale selector changes the displayed model across all 71 scales; keep the presentation controls downstream of POC/Core observations.
- [x] Hide Phenomenon removal controls when the observed item has no content type or supported mutation authority.
- [ ] Launch the workbench and inspect geometry and navigation interactively when the native environment is available.

## 4. Deliberately deferred

- Composite multi-scale rendering, screen-space apertures, frustum-driven residency, and presentation LOD.
- Full branching world generation, multi-scale logical LOD, and variable numbers of resident regions.
- Fractal or attached cubes, spheres, terrain, mass, gravity, or any other physical domain.
- General-purpose math/geometry framework expansion beyond a demonstrated consumer.
- Serialization, persistence, dynamic registration/reflection, and permanent tests without a named invariant need.

## Active acceptance gate

1. `cargo check --workspace` succeeds with the single POC Universe.
2. The workbench shows exactly one selected scale-local cube model at a time, with labels derived from the POC observation.
3. Explicit scale selection reaches every integer scale S+35…S−35 and returns, without changing the logical Phenomenon identity or producing out-of-bounds model anchors.
4. Content remains concise and address-agnostic; the engine owns traversal, ECS entities, and clipped geometry.
5. The branch is independently reviewed, committed, and pushed with no temporary validation files left behind.
