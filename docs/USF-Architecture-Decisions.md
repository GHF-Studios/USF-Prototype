# USF Clean Retry — Architecture Decisions and Open Questions

**Status:** Discussion record; not an implementation specification.  
**Branch:** `usf-poc-clean-retry`  
**Base:** `usf-poc-ecs-integration` at `303357f`  
**Purpose:** Preserve decisions from the first alignment interview, including why each topic was raised and what remains undecided. The previous multiscale branch remains available as evidence, not as the design to inherit.

## Direction established

The proof is one non-fractal, featureless cube in one Universe. It must be possible to navigate from S+35 through S−35 and back, seeing that each finer view is a bounded region of the same cube. The near-term goal is not a general terrain engine, a second Universe, or another simulation domain. It is to prove that authored Phenomena can have coherent mesh representations over the full fixed scale ladder without coordinates growing beyond useful local ranges.

This continues the existing USF principles: Core stays small and ECS-independent; USF-specific behavior belongs to the POC; Bevy hosting and workbench presentation stay downstream. The living research map and `usf-todo.md` remain guardrails, but this record updates decisions that were clarified in this interview.

## Recorded answers

Question wording below is a concise reconstruction of the earlier interview, grouped for readability. “Why asked” records the architectural consequence the question was meant to expose.

| # | Question focus and why it matters | Your answer / resulting direction |
|---:|---|---|
| 1 | Whether to start from the ECS prototype, and whether it should be externalized so its size is not counted as POC code. | Start with ECS already integrated. Use it as a Git submodule. Keep ECS out of the POC `cloc` count. |
| 2 | What the first proof should demonstrate, to keep the scope bounded. | Show a mesh across scales and representations of Phenomena. No added physical domain is needed. |
| 3 | What the top-scale cube’s one-unit convention means. | At S+35, one local unit represents 10^35 metres; the cube is one local unit per side. |
| 4 | Whether partitioning should follow volume or boundary geometry. | Partition volumes. Partition surfaces only when the authored thing or partition is intrinsically two-dimensional. |
| 5 | Whether “scale” and “LOD” are one decision. | They are separate concerns: (a) spatial scale controls logical region partitioning; (b) local LOD controls screen-driven presentation fidelity. The scale mechanism is logical, not a presentation LOD. |
| 6 | Whether partition/mesh mechanisms are generic or content-owned. | Content defines physical meaning. Reusable mechanisms such as Mesh may need to integrate with USF partitioning contracts. Prefer small, digestible call sites backed by justified reusable abstractions. |
| 7 | How scale-to-scale partition size should work initially. | Ten cells per axis per scale step, yielding 1,000 child volume cells per parent. Chunk boundaries determine partitions, even when a Phenomenon’s extent crosses them. Defer cross-level mesh-coherence complications for the featureless cube. |
| 8 | Whether coordinates should be phenomenon-local or use USF position values. | Open. Local addressing is possible, but USF-Position semantics may be simpler: small local digits plus shared larger context. |
| 9 | Whether adjacent scales use the agreed base-10 unit progression. | Yes: factor 10 per scale. Refining multiplies coordinates by 10; coarsening divides them by 10, with the appropriate region origin/rebase still to define. |
| 10 | Whether the ambiguous term “chart” means scale. | If “chart” means scale, then yes, scale is an important invariant. Avoid using “chart” without defining it. |
| 11 | What local-coordinate bounds are plausible. | Roughly −100,000 to +100,000 per scale should fit f32/f64 well enough. This is a working bound, not yet a general USF guarantee. |
| 12 | Whether changing scale should alter global placement/orientation. | Zooming in/out changes effective scale, not global translation or rotation; finer detail may be lost when zooming out. High-range/high-precision rotation and derivatives are important but outside this cube decision. |
| 13 | Whether scales are a dense range or sparse authored slots. | Use all 71 slots from +35 to −35; unsupported slots are empty. If a finer slot is unsupported, all still-finer slots are inaccessible. |
| 14 | How finer-region identity should relate to the root. | One root cube identity, with distinct structured identities derived from root plus region address/path for meaningful finer regions. |
| 15 | How a meaningful region maps to ECS. | Each meaningful region is a distinct ECS entity, carrying scale-local components and a parent relationship. |
| 16 | Whether a Phenomenon may exist only as an unmaterialized idea. | Authored existence requires a materialized entity. Prepare/load the required hierarchy before play. A Phenomenon need not contain directly physical components, but abstract-only Phenomena must still be real entities. |
| 17 | Whether identity depth should be bounded by a fixed ladder. | Lock the ladder to 71 scales. A power-of-two address representation may become useful for cross-scale/LOD mesh coherence, but its exact encoding is open. |
| 18 | Whether the first proof requires an all-scales composite renderer. | No aggregate view in the first visual milestone. First establish the complete scale hierarchy and per-scale meshes, validate the hierarchy non-interactively, then add interactive separate-scale views for visual verification, then add composite rendering. |
| 19 | How parent and child representations coexist. | Keep the parent visible after a child is ready, always. When the observer moves to a coarser scale, omit finer children. A child should not be larger than its parent region. |
| 20 | What the viewport is allowed to decide about loading. | The viewport sends camera-frustum demand plus a scale-local anchor. A separate mechanism maps that demand to addressed regions. The frustum supplies information; domain/content rules decide what it means. Avoid “Cube content” as an organizational category. |
| 21 | How residency and ancestry interact. | Do not materialize/load finer children except for hysteresis/buffers. Every resident world/chunk Phenomenon still needs ancestry up to S+35; ancestors may be abstract or pass-through-like, but they must be actual materialized entities. The resulting loaded-region profile should be narrow at coarse scales and expand around the active scale and a few coarser scales, with only a small number of chunks needed away from borders. |
| 22 | What first chunk-selection algorithm is acceptable. | Rasterize demand by scale with a suitable margin. A fixed demand radius is rejected. Scale hierarchy is logical partitioning; presentation fidelity is controlled separately through local LOD. |
| 23 | Whether translucency is part of the future presentation capability. | Preserve it as an optional capability/requirement. |
| 24 | How users change semantic scale. | Explicit “shrink me” / “enlarge me” requests, independent of camera controls. |
| 25 | Whether camera zoom/FOV should trigger scale changes. | No. For now the user explicitly selects scale, independent of boom length, FOV, or camera zoom. |
| 26 | What proves the cube feature works. | Interactive workbench navigation S+35 → S−35 → S+35, inspecting transitions, continuity, and bounded coordinates. |
| 27 | What debugging support matters. | Show region names/addresses and scale. |
| 28 | What to do with old cube/fractal paths. | Remove them completely; full armageddon is acceptable on this feature branch. The current POC’s gravity and Solar System content are also out of scope for now; retain them in Git history, and make this retry cube-only. |
| 29 | How to judge implementation quality. | Correctness and net LOC reduction both matter. Avoid parallel/duplicate systems. |
| 30 | Whether to add tests. | No tests by default. Add one only for a specific invariant that cannot be inspected reliably otherwise. |
| 31 | Where to persist architectural findings. | Keep the living research map updated and create a separate architecture-decision/invariant record (this document). |
| 32 | What should count as rejection criteria. | Reject visible global position/rotation discontinuity, children rendered outside their parent region, or local coordinates exceeding the agreed bound. Do not use vague “identity changed when the camera moved” or underspecified “scale gap still allows descent” claims as acceptance criteria. |

## Interpretations that follow, but are not yet design decisions

1. **The parent hierarchy cannot mean eager mesh generation.** The answers require materialized ancestor entities up to S+35, while also saying finer children should not be loaded except near demand. A likely split is always-present identity/relationship/state entities versus demand-resident geometry/mesh payloads. Confirm this before choosing ECS components or load states.
2. **The 10× rule means ten child cells per axis, or 1,000 child volume cells per parent in 3D.** Generating all 70 levels would be impossible; stable region addresses and demand-driven realization are essential. This arithmetic is not an instruction to pre-create the full tree.
3. **“Parent remains visible” needs a rendering meaning.** It could mean the parent remains available and visible outside child coverage while a child replaces only its aperture, or it could mean both meshes remain visible through the same area. Only the first is likely to avoid z-fighting/overdraw, but the intended visual rule still needs a concrete example.
4. **There are two separate systems, not two names for one LOD.** Scale is logical volume partitioning and addressing. Local LOD changes a Phenomenon’s presentation fidelity for screen relevance. They may share frustum information, but should not share policy or be conflated into one control.
5. **The full 71-scale identity space is virtual.** Only a small demand-selected subset can carry resident geometry. Stable addresses must not depend on which frustum request happens first.
6. **A cube with one unit at S+35 is not representable as one bounded local box at S−35.** A finer-scale observer must rebase into a bounded child region; the mapping must preserve the larger shared context without storing enormous local coordinates. The general USF-Position contract remains open.
7. **Region choice and local coordinate conversion are coupled.** Multiplication/division by ten changes unit magnitude, but a child-local coordinate also needs the selected cell’s origin removed. For a normalized parent coordinate, the child index and local remainder must be computed together. The exact address/position representation needs to be designed before implementation.
8. **Logical and presentation halves are distinct responsibilities.** The logical side owns scale-local region and simulation meaning; a presentation side maps those regions into projected visual space, using scale, distance, orientation, and view direction. Multi-scale composition is screen-space-aware and keeps the parent image outside child coverage.

## Second interview — follow-up answers

| # | Question focus and why it matters | Your answer / resulting direction |
|---:|---|---|
| 1 | Whether old content should remain part of the proof and affect its composition. | Ignore gravity and Solar System for this retry. Keep them in Git history; build a cube-only POC. |
| 2 | Whether “10×” means equal fixed subdivisions and what volume partitioning entails. | Yes: ten cells per axis, 1,000 child volumes per parent, unless a good reason emerges to change it. |
| 3 | Whether fine regions are distinct children of one cube Phenomenon. | Yes. Root and child regions are Phenomena, with distinct identities and explicit hierarchy. |
| 4 | Whether every ancestor needs geometry. | Not in general. For this POC, exercise Mesh at every scale, not only the finest. |
| 5 | What parent/child composition should look like and what responsibility it exposes. | Parent remains visible outside child coverage; child replaces only the projected region it refines. Each logical entity/Phenomenon has a distinct presentation half. Presentation halves combine into a multi-scale rendering space that reasons about screen position and viewing direction, not merely world position. |
| 6 | How unit conversion and target-region selection relate. | Multiply/divide position by ten to move between adjacent scale units; coarser space covers 1,000× the volume at 1,000× less spatial precision. The region-origin offset/rebase is still to be specified. |
| 7 | What “representations” meant in the earlier question. | Primarily the logical half versus presentation half. The term was ambiguous; don’t assume the user meant alternate mesh styles. |
| 8 | Whether to build the complete hierarchy and visual composition in one step. | Stage it: first establish full scale hierarchy and per-scale meshes; inspect with temporary non-interactive validation infrastructure; then build separate-scale interactive views for user review; then add cross-scale visual composition; then add screen-driven local mesh fidelity. |
| 9 | Whether a fixed demand radius should drive loading. | No. Remove demand radius. Logical scale partitioning and local presentation LOD are separate. Demand should use frustum/scale addressing and a suitable margin, not a radius. |
| 10 | Whether content should implement generic component mechanics or supply authored parameters. | Content supplies semantic values such as half-extent. The engine defines reusable typed capabilities/components and their meaning; Phenomenon content selects/parameterizes those capabilities and should not contain library-like machinery. |
| 11 | Whether to postpone spatial math decisions until after geometry. | No. Get the math for this and related foundations right before building on top. This means resolve the scale/address/coordinate operations needed for the proof, not prematurely build an exhaustive math library. |
| 12 | Whether the ECS source should be a Git submodule. | Yes. The submodule’s exact mount and workspace wiring remain implementation details to inspect. |
| 13 | What must be visible at every scale before composition exists. | Meshes can first be viewed one scale at a time. Composite multi-scale rendering follows as a separate stage. |
| 14 | How residency should spread over the 71-scale ladder, and whether a radius is needed. | A “stalactite/stalagmite” profile: few coarse ancestor chunks, more chunks near the active scale and a few scales above it, and only the narrow set needed to contain lower-scale content. Away from boundaries, a very small number—even one—may suffice. Use suitable margin, not a fixed radius. |
| 15 | Which failure conditions are useful and concrete. | Global placement/rotation discontinuity, a child outside parent coverage, and out-of-bound local coordinates are meaningful. Camera-dependent identity and vague scale-gap descent criteria are rejected as poorly specified/unhelpful. |

## Third interview — model and ownership clarifications

| # | Question focus and why it matters | Your answer / resulting direction |
|---:|---|---|
| 1 | Whether the child-coordinate equation correctly preserves the same physical point while rebasing into a selected child cell. | Conceptually yes, though the math should be independently checked and presented concretely. The equation below is now the working derivation, not a claim that the user personally verified the algebra. |
| 2 | Whether logical and presentation halves should share one ECS entity, and whether a phenomenon can have multiple representations. | They are separate entities. A logical Phenomenon may have several presentation entities and interaction proxies; those can support portals/world wrapping later. One Phenomenon at one scale may involve a handful of ECS entities. These are future capabilities, not immediate portal work. |
| 3 | Whether a one-cell-per-scale chain is a sufficient hierarchy proof. | No. The proof must exercise the cross-scale partition/world structure and its stalactite/stalagmite residency profile, not merely a string of isolated chunks. |
| 4 | Whether a fixed demand radius remains useful as the primary loading abstraction. | No. Reject “demand” as a standalone primitive. First select/load the content-authored logical-side-LOD hierarchy. Then determine content-authored presentation-side-LOD from position, distance, visual relevance, and view. Both the selection scheme and the representation levels are content. |
| 5 | Whether a content file named after a shape should contain its geometry implementation. | No, emphatically. Names like `Cube.phenomenon.rs` wrongly suggest shape implementation belongs to the Phenomenon. A Phenomenon content definition should be aggressively data-driven and may have an arbitrary instance name. Reusable geometric/mesh machinery belongs in the engine; content supplies values/parameters to typed capabilities. The exact data-only way to select the cube’s shape remains open. |
| 6 | Whether the 71-scale ladder should stay a POC-only range. | Core should own scale/address machinery. For now Core should expose the fixed `S+35 … S−35` ladder, while the POC uses it. The range may become configurable later, but do not build configuration into this proof prematurely. |
| 7 | Whether mathematical foundations should be resolved before implementing geometry on top. | Yes. Build the small reusable math foundation required for scale, address, coordinate conversion, and related operations before depending content on it; do not turn this into an exhaustive mathematics library. |
| 8 | Whether ECS is a submodule and whether Core should become another repository. | Use the ECS repository as a submodule. A separate USF-Core repository is only a possibility and remains undecided; park it until the Core boundary and source workflow give a concrete reason. |

### Working scale-rebase derivation

For a parent region one local unit wide on each axis, let `p` be a point in its half-open local interval `[0, 1)³`. One finer scale has ten local units per parent unit, so `q = 10p`. The child-cell index is `i = floor(q)` (integer 0–9 per axis), and the bounded child-local point is `r = q − i`. Reversing the step is `p = (i + r) / 10`. Thus division/multiplication by ten handles unit reinterpretation, while the integer child address supplies the origin that must be subtracted when entering the child frame. The parent’s upper boundary belongs to its neighboring parent region under the half-open convention; outer cube boundary handling needs an explicit rule.

Repeated over three axes, a one-unit parent cube has `10 × 10 × 10 = 1,000` next-scale child cells. This defines the address relation; it does not mean all cells at all 71 scales should be instantiated. The logical-side-LOD content and its active hierarchy must choose a bounded subset, with a broader set near the active scale than at the coarsest ancestors.

### Follow-up interpretations to keep visible

- The first **hierarchy proof** and the later **compositor proof** are separate acceptance stages. The first is not a cheap aggregate-view substitute; it must exercise a mesh at every scale, then the compositor is the next stage.
- At scale `s`, one local unit is `10^s` metres. The same parent unit spans ten child-scale units per axis. Re-expressing a position as `10 × parent_position` is incomplete when entering a particular child cell: subtract that cell’s integer origin to obtain its bounded child-local position.
- The target demand shape is not a sphere around the observer. It is a scale-indexed set rasterized from the camera frustum plus a suitable margin, with the union of required ancestors. Exact margin and residency policy still need definition.
- Mesh is a reusable typed engine capability, while the cube’s size/extent and choice of capabilities are authored data in content. The content should not need to implement engine library code to describe a Phenomenon.
- The logical/presentation split could map to distinct ECS entities, linked components on one entity, or another relation. The user has approved the conceptual split, not yet the exact ECS representation.

## Still open before a design can be approved

- Exact submodule layout: the current branch has ordinary workspace members `usf-ecs`, `usf-ecs-macros`, and `usf-app`. The external repository’s package paths and workspace contract must be inspected before choosing the mount point and editing the root Cargo workspace.
- What exactly is resident at every ancestor: entity identity and relationship only, authored abstract state, mesh data, or some combination. The POC must exercise mesh at every scale even though arbitrary Phenomena need not always have meshes.
- The exact relationship among a logical Phenomenon entity, its per-scale/region entities, presentation entities, and interaction proxies. The conceptual split is approved; a compact identity/relationship diagram is still needed.
- The content-data shape for a geometry-bearing Phenomenon: how an arbitrary-named Phenomenon selects typed extent/mesh capabilities without embedding geometry algorithms or an explicit Cube-specific code path.
- Exact ECS mapping for the approved logical/presentation split: separate entities, components on a shared entity, or a more specific linkage.
- How one “enlarge/shrink me” request picks the target region under the current anchor, especially on boundaries and when the requested finer address is unavailable.
- What “parent visible after child ready” means in pixels and in data ownership.
- How frustum rasterization chooses addressed regions and computes the “suitable margin” without reintroducing a fixed demand radius; also how the workbench presents controls without becoming policy owner.
- How logical-side-LOD content selects the cross-scale active hierarchy, including the stalactite/stalagmite profile and its relation to world generation. A single nested path is explicitly insufficient; a fixed view-demand radius is explicitly rejected.
- Exact scale-position math: coordinate origin conventions, cell index calculation, child-local rebase, coarsening behavior, and round-trip precision. Determine which reusable math types belong in Core versus a library/tool layer before content depends on them.
- Whether a visual proof of one-scale-at-a-time mesh inspection should also show bounded camera coordinates or only expose the sampled address and local position; the non-interactive validation details remain to be designed.
- How root/region IDs are encoded in Core and how those IDs represent paths through empty scale slots.
- What the minimum observable rejection cases are (for example: a scale step changes global placement; a child appears outside its parent; local coordinates exceed bounds; missing scale silently permits descent; region identity changes with camera motion).

## Evidence and scope notes

The branch starts from the actual ECS integration commit `303357f`, where `usf-ecs`, `usf-ecs-macros`, and related crates are ordinary workspace members, and `usf-poc` uses that integration. This is a clean starting point for the approved direction, but not proof that the ECS source arrangement is final. A Git submodule is now selected; exact source layout still needs inspection.

The selected submodule source currently has `main` at `c6a30124ef63ab32483965f1c66afe9a9c202ba2`, matching the source commit recorded in the existing research map. It is a standalone Cargo workspace containing `crates/usf-ecs`, `crates/usf-app`, `crates/usf-ecs-macros`, and `examples/content`. Its workspace dependency on `usf-core` currently points to the prototype repository at revision `ba5ed60b54710ade9740299de05dc56b56390887`; the POC branch must resolve against exactly one Core crate identity. Cargo documents that `[patch]` is read from the root workspace manifest, so any local Core override belongs in the prototype root manifest rather than the dependency workspace. The submodule mount and the root/submodule Core wiring still need a small integration experiment before the shape is finalized.

For fresh clones, the submodule checkout must be initialized (or the clone must recurse into submodules); the superproject records the chosen submodule commit. This is the agreed tradeoff for keeping ECS source separate from this repo’s own line-count report.

The current [USF Living Research Map](USF-Living-Research-Map.md) and [USF checklist](usf-todo.md) contain historical and current conclusions about Core/POC boundaries, scale semantics, authored content, and ECS integration. They should be reconciled with this record once a design is approved; this interview record takes precedence where it explicitly clarifies the cube proof.
