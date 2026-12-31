# USF / POC Development Checklist

**Status:** Active scale-local fractal proof on `usf-poc-clean-retry` (31 December 2026).
The previous gravity, orbit, Solar System, and fractal-cube checklist is kept at
[`docs/archive/usf-todo-2026-12-30-gravity-era.md`](archive/usf-todo-2026-12-30-gravity-era.md).
Its completed items describe an older branch state and are not claims about this
branch. Detailed research history remains in the [Living Research Map](USF-Living-Research-Map.md).

**Architectural target:** keep `usf-core` small and ECS-independent; keep POC
engine and hosting behavior in `usf-poc/src/`; keep concise, statically compiled
authored choices in `usf-poc/usf-content/`; keep `usf-ecs`, `usf-app`, and the
workbench downstream. Content names/chooses reusable capabilities. It does not
own region traversal, ECS plumbing, or reusable geometry algorithms.

**Current proof:** one Universe and one arbitrary-named logical Phenomenon with
an authored decimal Menger sponge geometry at S+35. One local unit represents
`10^s` metres. The sponge recursively subdivides retained cells using the same
radix-10 rule as Core addressing. A bounded selected path has one scale-local
Phenomenon Model at each scale through S−35; each finer model is a retained
subvolume of the same shape. Each local mesh shows the next recursive surface
level. The first visual milestone inspects one selected scale at a time; it
does not claim composite rendering.

## 1. Core and content contracts

- [x] Core provides the fixed S+35…S−35 ladder, finite local positions, radix-10 child-cell selection/rebase, and structured scale-path addresses without ECS dependencies.
- [x] Core owns the address-cell half-open-boundary rule; POC additionally preserves membership in each clipped physical subvolume after inverse rebasing.
- [x] `POC.universe.rs` selects one authored Phenomenon; `Aster.phenomenon.rs` supplies its logical identity; geometry content selects a reusable shape procedure and supplies its values.
- [x] Content has no region, chunk, child-cell, or ECS address machinery.
- [x] Keep both a plain cube and the decimal Menger sponge as authored shape choices, projected through the same variable-size indexed surface contract.
- [x] Keep the fractal rule aligned to the Core radix-10 address digits; do not flatten the 70-step address into one root-relative `f64` coordinate.
- [x] Dotted authored modules may compose same-name sibling folders through normal Rust modules when real supporting responsibilities arise; empty category folders and plugin-per-file wrappers are not required.
- [x] POC plugin group assembles the actual installation capabilities; the group is not treated as an execution graph or a sibling-isolation mechanism.
- [ ] Keep source/content module ownership understandable as the next authored capability is added. Extract only a seam justified by a real second consumer.

## 2. One recursive shape across the scale path

- [x] The authored shape has a unit-cube envelope at S+35 and remains one logical Phenomenon across scales.
- [x] The authored decimal Menger sponge removes a child cell when at least two of its three digits are central (`4` or `5`); each retained child continues with the same rule.
- [x] A scale-local mesh shows one subdivision of the shape in its own chart, while the parent address prefix determines whether that scale-local branch contains geometry.
- [x] Each scale-local Phenomenon Model is a distinct ECS entity with its scale, bounded geometry, address, parent, and stable realization identity.
- [x] Materialize only the selected ancestry path, not all 1,000 child cells at every step.
- [x] Preserve bounded-volume clipping across scale-local address cells; generic surface snapshots accept variable mesh sizes.
- [x] Keep local anchors inside the selected solid and every ancestor’s physical half-open bounds, including floating-point boundary cases.
- [x] Keep realization IDs associated with structured addresses across path changes and revisits within one installed Universe.
- [x] Temporary non-test validation of the cube baseline traversed all 71 scale-local models, checking scale order, address depth, stable logical identity, parent realization chain, finite mesh vertices, and in-bounds anchors; specific-scale observations returned one model and `All` returned 71 independent local models without an aggregate extent.
- [x] Temporary non-test validation checks all 71 retained address paths, valid nonempty indexed surfaces, finite in-bounds vertices, and the expected scale/address depth.
- [x] Temporary runtime composition probe instantiated both authored Cube and Menger geometry through the same Aster Phenomenon definition; each produced 71 models from S+35 through S−35 with the expected indexed surface.
- [x] POC observations carry the selected model's structured scale-path address; visual readability remains an interactive acceptance check.
- [ ] Visually verify scale navigation from S+35 through S−35 and back in the running workbench.
- [ ] Visually confirm the selected scale-local region/address and fractal mesh read as a recursive subvolume in the workbench.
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
- Attached cubes, spheres, terrain, mass, gravity, or any other physical domain.
- General-purpose math/geometry framework expansion beyond a demonstrated consumer.
- Serialization, persistence, dynamic registration/reflection, and permanent tests without a named invariant need.

## Active acceptance gate

1. `cargo check --workspace` succeeds with the single POC Universe.
2. The workbench shows exactly one selected scale-local model of the authored decimal Menger sponge at a time, with its fractal surface and scale path derived from POC observation.
3. Explicit scale selection reaches every integer scale S+35…S−35 and returns, without changing the logical Phenomenon identity or producing out-of-bounds model anchors.
4. Content remains concise and address-agnostic; the engine owns traversal, ECS entities, recursive shape evaluation, and clipped geometry.
5. The branch is independently reviewed, committed, and pushed with no temporary validation files left behind.
