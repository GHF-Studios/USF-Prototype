# USF Clean Retry — Architecture Decisions and Open Questions

**Status:** The addressed implicit-shape proof below is the current implementation direction. Vertex-mesh and fractal notes are superseded history; interview answers remain historical research, not a current implementation specification.
**Branch:** `usf-poc-clean-retry`  
**Base:** `usf-poc-ecs-integration` at `303357f`  
**Purpose:** Preserve decisions from the first alignment interview, including why each topic was raised and what remains undecided. The previous multiscale branch remains available as evidence, not as the design to inherit.

## Cross-scale coordinates and camera rebasing — investigation, 31 December 2026

The Universe browser's duplicate scale dropdown has been removed. It now
reports the current scale and whether nested scales are active. The top toolbar
remains the quick scale/nested-view control; the dedicated Scales page still
offers its own page-level selection alongside scale-domain inspection.

The camera is not yet globally addressable. `ViewState` keeps position and
focus as `f64` triples, and scale rebasing multiplies them by the unit ratio.
That is only valid for the current shared-origin demonstration. Core's
`ScalePathAddress` records child-cell digits, but deliberately does not contain
the placement of its root; the current camera is not paired with such an
address. A former POC fractal experiment used 90-decimal `BigInt` arithmetic for its own parameter evaluation; that evaluator has since been removed and never defined camera/world position.

A large fixed-point coordinate would solve only the flat numeric
range/precision problem. It would not define which chart origin the camera is
relative to, how that origin moves through the hierarchy, or how positions map
between unrelated/non-Euclidean charts. Keep this as an open design question;
do not add a global numeric type on digit-count intuition alone. The next
concrete requirement is a camera pose that remains bounded in one active chart
and carries enough address/origin context to re-express that pose when scale
changes. Whether that should reuse `ScalePathAddress` directly or introduce a
separate spatial address remains unresolved.

This coordinate investigation is separate from mesh composition. Once camera
chart rebasing and chart-to-chart projection are sound, mesh composition can
use them; a 71-digit scalar by itself does not make the current cube/fractal
meshes composable.

## Current geometry proof — addressed implicit shape, 1 January 2027

The Cube content selects one root-cell unit-box description and a local
sampling density. Each scale-local Phenomenon Model samples that same shape
through its complete `ScalePathAddress` and bounded local coordinates. The
POC computes unit-box distance in the requested chart from the address digits;
it never builds one flattened global coordinate. A 10-division local lattice
is used at every scale. That density is an extraction choice, not a meaning of
scale, and can change without changing address or Phenomenon identity.

The local isosurface is extracted independently for each requested address,
then clipped to the model's `[0, 1]³` chart. Meshes are cached by complete
address. The Cube scenario anchors on the lower-X face so its finer path keeps
intersecting a known surface through the ladder. This has compiled, but the
running workbench still needs interactive visual confirmation.

The Quaternion Mandelbrot scenario is authored through the same shape
contract. It evaluates a bounded stack of at most three scale windows in each
chart. Each window begins at one scale, follows at most two finer address
digits, and uses a deterministic scale-specific parameter offset. The stack
slides down the ladder: a window begins at each newly visited scale while the
oldest window drops after its bounded depth. Each sample therefore performs a
fixed small amount of local rebasing and iteration work instead of evaluating
one flattened coordinate across all 71 scales. This is intentionally a
scale-windowed fractal field, not one globally exact Mandelbrot membership
test; the windows compose as an overlapping union to provide detail below the
current scale's characteristic size. It is an initial content proof, not a
general fractal framework.

For composite surfaces, the workbench clips each parent triangle and edge
against the exact child volume expressed in the parent's chart. The clip
intersections are calculated on the primitive itself, so no existing parent
vertex must coincide with the aperture boundary. The child replaces only that
volume; parent surface outside it remains. The current proof uses a CPU
polygon split before the Bevy scene submission, not a GPU fragment shader.

The workbench still projects scale-local geometry into its view chart and
converts the submitted scene to Bevy floats. This pass does not yet prove that
all deep composite projections preserve the required precision; that remains
an interactive/render-path review item.

## Superseded deep-zoom fractal experiment — 31 December 2026

This experiment replaced the radix-aligned Menger template with one
quaternionic quadratic Mandelbrot 3D slice. The slice is an affine 3D subspace
of `qₙ₊₁ = qₙ² + c`, centered at the exact preperiodic boundary parameter
`c = i`. Cube and Fractal are separate logical Phenomena with distinct authored
definitions; each definition selects a Phenomenon Model whose geometry is
authored in a separate content file. At runtime one logical Phenomenon entity
owns the identity, while address-local Phenomenon Model entities refer back to
it. Every scale-local mesh evaluates the same root-addressed function from all
`ScalePathAddress` digits and a bounded local sample. The POC keeps 90 decimal
places for address mapping and orbit arithmetic. Authored `f64` constants are
converted from their decimal text, not multiplied by a large `f64` scale.

The authored resolution is 20, giving 21³ sample points. Marching tetrahedra
interpolates an isosurface instead of emitting exposed voxel faces. The
content-authored escape-iteration budget is 2.7 iterations per decimal address
digit for this slice. This is a finite escape-time surface approximation, not
exact infinite-iteration membership or an adaptive production fractal
renderer. Vertex colors are generic sRGBA mesh data, and the workbench remains
unaware of the fractal evaluator. A disposable release probe produced nonempty
indexed meshes at S+35, S0, and S−35; it measured about 0.15 s, 1.88 s, and
2.95 s respectively for a full POC view request on this machine. This proves
the addressed samples remain distinguishable, not that deep-scale generation
is performant.

The earlier mapped composite observed one selected scale and its coarser
realization ancestors. It followed ancestor relations backward and applied
inverse chart transforms individually into the selected local chart. A
disposable source/runtime probe observed 36 models and 35 links at S0 and
54,608 triangles; the cold debug observation took about 336 ms. This was not a
render-frame measurement. That mesh composite is superseded by the current
grid-only nested scale demonstration recorded below.

That earlier composite was a translucent, depth-buffered ancestor overlay, not
the requested parent aperture/stencil composition. It is no longer the active
composite path; mesh aperture composition and broad region residency remain
open after the grid-only interaction is reviewed.

## Nested scale grid and scale-aware camera zoom — 31 December 2026

Composite mode is currently a grid demonstration across every declared scale.
Each level has a bounded local grid centered on the current observer and is
projected at its 10^offset size. Projected chunk size fades away levels that
are too small or too large to read. The demonstration intentionally shows
unmaterialized detail scales and does not claim that their Phenomenon Models
are loaded. The grid still owns a separate provider-side line-generation path;
the next implementation stage is to separate logical and presentation ECS
entities, then route the grid through shared presentation machinery instead of
duplicating projection work.

The perspective camera remains in one active scale. Crossing the local boom
boundaries rebases its coordinates through the Core scale conversion: 0.1
local units moves one step finer, and 10 local units moves one step coarser.
Local chart-origin projection for each grid level is a separate operation.
Neither changes simulation time. This is still a shared zero-origin view
convention; it is not the final address-aware rebasing or chunk residency
contract. The startup scenario selector also now occupies content-sized
toolbar space, preventing overlap with adjacent controls.

## Earlier cube-proof baseline — 31 December 2026 (superseded by the addressed implicit-shape proof)

At this earlier checkpoint, the branch had an implementation baseline: one
`PocUniverseDefinition`, one authored logical Phenomenon (`Aster`), and one
authored geometry choice (`Cube`). The POC owned
the ECS models and their selected scale path; Core owns the fixed scale/address
contracts; the workbench observes one model at the requested scale. The
fractal proof above and the active acceptance list in
[`usf-todo.md`](usf-todo.md) supersede this checkpoint.

Authored entry files stay concise. A same-name folder is available when an
entry accumulates supporting data or behavior; it may then contain focused
modules such as `types.rs`, `functions.rs`, `components.rs`, or `systems.rs`,
and the dotted entry composes those modules with ordinary Rust. This is a
growth rule, not a required folder template: do not create empty category
folders or one-plugin-per-file wrappers by default. Reusable mechanisms remain
in POC `src/`; the authored entry selects and parameterizes them.

The current materializer creates one scale-local model entity per scale along
one bounded ancestry path. This proves an inspectable scale-local geometry
projection; it does not prove variable branching, multi-scale residency,
cross-scale visual compositing, or an author-facing generic relation system.
Earlier discussion answers below remain useful requirements history, but when
they describe gravity, scenarios, composite rendering, or older APIs, the
active checklist and current source define this branch's implementation state.

## Earlier direction established — scope superseded by the current vertex-mesh proof

The original proof was one non-fractal, featureless cube in one Universe. The later fractal proof at the top of this document extends that scope. The historical goal was to navigate S+35 through S−35 and back while each finer view remained a bounded region of the same cube. It was not a general terrain engine, a second Universe, or another simulation domain.

This continues the existing USF principles: Core stays small and ECS-independent; USF-specific behavior belongs to the POC; Bevy hosting and workbench presentation stay downstream. The living research map and `usf-todo.md` remain guardrails, but this record updates decisions that were clarified in this interview.

## Recorded answers

Question wording below is a concise reconstruction of the earlier interview, grouped for readability. “Why asked” records the architectural consequence the question was meant to expose. Answers that call this retry “cube-only” record the earlier scope and are superseded by the addressed implicit-shape proof and active checklist above.

| # | Question focus and why it matters | Your answer / resulting direction |
|---:|---|---|
| 1 | Whether to start from the ECS prototype, and whether it should be externalized so its size is not counted as POC code. | Start with ECS already integrated and keep it outside the POC `cloc` count. A submodule was initially suggested, then explicitly rejected in the fourth interview; keep the crates cleanly separated inside this repository. |
| 2 | What the first proof should demonstrate, to keep the scope bounded. | Show a mesh across scales and representations of Phenomena. No added physical domain is needed. |
| 3 | What the top-scale cube’s one-unit convention means. | At S+35, one local unit represents 10^35 metres; the cube is one local unit per side. |
| 4 | Whether partitioning should follow volume or boundary geometry. | Partition volumes. Partition surfaces only when the authored thing or partition is intrinsically two-dimensional. |
| 5 | Whether “scale” and “LOD” are one decision. | They are distinct concerns: spatial scale provides local coordinate/model domains; logical-side LOD chooses which scale-local Phenomenon Models are active; presentation-side LOD chooses how active models appear. The latest discussion establishes that logical and presentation policies are coupled by an infinite view range, though neither should own the other. |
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
| 20 | What the viewport is allowed to decide about loading. | Earlier answer: the viewport supplies frustum and anchor information, while content/domain rules interpret it. Later answers reject viewport demand as the basic world model and clarify that content should not know about regions. Preserve the frustum as observer information, not a region-loading API or content-facing region concept. |
| 21 | How residency and ancestry interact. | Do not materialize/load finer children except for hysteresis/buffers. Every resident world/chunk Phenomenon still needs ancestry up to S+35; ancestors may be abstract or pass-through-like, but they must be actual materialized entities. The resulting loaded-region profile should be narrow at coarse scales and expand around the active scale and a few coarser scales, with only a small number of chunks needed away from borders. |
| 22 | What first chunk-selection algorithm is acceptable. | Earlier answer proposed rasterizing view demand by scale. This is superseded as a primary model: no fixed demand radius, and no content-facing region/rasterization policy. The engine provides generic address traversal/entity creation; content authors scale-local behavior and the relevant LOD policies. |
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

1. **The region hierarchy is engine machinery; content is scale-local.** Content should not author or know about chunk addresses/regions as a prerequisite. The engine provides generic address traversal and entity creation. Content describes what its Phenomenon Models do at a particular scale. The exact policy that produces a bounded logical-side active hierarchy remains open.
2. **The 10× rule means ten child cells per axis, or 1,000 child volume cells per parent in 3D.** The engine owns generic address traversal and entity creation; this arithmetic is not an instruction to pre-create the full tree or to make content author region addresses.
3. **Parent/child compositing is settled.** The parent remains visible outside child coverage; the child replaces only the projected region it refines. Presentation needs screen-space and view-direction awareness to map bounded local geometry into this apparent composition.
4. **Logical-side LOD and presentation-side LOD are distinct but not independent.** Logical selection decides which scale-local Phenomenon Models/regions exist in the active multiscale representation. Presentation selection decides how those models are presented according to observer position, distance, visual relevance, and view. Infinite viewing range couples them: far-visible things need coarser logical models while near-visible things need finer ones. The same observer context can inform each policy, but one policy must not own the other.
5. **The full 71-scale address space is virtual.** Content remains scale-local and does not enumerate regions. Engine address traversal and entity creation provide the machinery; content defines scale-local behavior and policies that determine which Phenomenon Models are active. The exact bounded active-set contract remains open.
6. **A cube with one unit at S+35 is not representable as one bounded local box at S−35.** A finer-scale observer must rebase into a bounded child region; the mapping must preserve the larger shared context without storing enormous local coordinates. The general USF-Position contract remains open.
7. **Region choice and local coordinate conversion are coupled.** Multiplication/division by ten changes unit magnitude, but a child-local coordinate also needs the selected cell’s origin removed. For a normalized parent coordinate, the child index and local remainder must be computed together. The exact address/position representation needs to be designed before implementation.
8. **Logical and presentation halves are separate entities.** One logical Phenomenon can have multiple presentation and interaction-proxy entities. This supports future portals/wrapping without requiring those features in the cube proof. A scale-local Phenomenon is called a **Phenomenon Model**; that is distinct from the cross-scale Phenomenon identity.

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
| 9 | Whether a fixed demand radius should drive loading. | No. Remove fixed demand radius and do not treat viewport demand as the basic world model. Content should not know about regions; the engine supplies generic address traversal/entity creation. Logical-side LOD and presentation-side LOD are distinct but coupled by the infinite viewing range. Their authoring contract remains unresolved. |
| 10 | Whether content should implement generic component mechanics or supply authored parameters. | Content supplies semantic values such as half-extent. The engine defines reusable typed capabilities/components and their meaning; Phenomenon content selects/parameterizes those capabilities and should not contain library-like machinery. |
| 11 | Whether to postpone spatial math decisions until after geometry. | No. Get the math for this and related foundations right before building on top. This means resolve the scale/address/coordinate operations needed for the proof, not prematurely build an exhaustive math library. |
| 12 | Whether the ECS source should be a Git submodule. | At that point, yes; the fourth interview later reversed this. Current decision: no submodule, with the ECS integration cleanly separated as crates in this repository. |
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
| 8 | Whether ECS is a submodule and whether Core should become another repository. | Do not use a submodule. Keep the ECS integration cleanly separated in this repository. A separate USF-Core repository is only a possibility and remains undecided; park it until the Core boundary and source workflow give a concrete reason. |

### Working scale-rebase derivation

For a parent region one local unit wide on each axis, let `p` be a point in its half-open local interval `[0, 1)³`. One finer scale has ten local units per parent unit, so `q = 10p`. The child-cell index is `i = floor(q)` (integer 0–9 per axis), and the bounded child-local point is `r = q − i`. Reversing the step is `p = (i + r) / 10`. Thus division/multiplication by ten handles unit reinterpretation, while the integer child address supplies the origin that must be subtracted when entering the child frame. The parent’s upper boundary belongs to its neighboring parent region under the half-open convention; outer cube boundary handling needs an explicit rule.

Repeated over three axes, a one-unit parent cube has `10 × 10 × 10 = 1,000` next-scale child cells. This defines the address relation; it does not mean all cells at all 71 scales should be instantiated. The logical-side-LOD content and its active hierarchy must choose a bounded subset, with a broader set near the active scale than at the coarsest ancestors.

### Follow-up interpretations to keep visible

- The first **hierarchy proof** and the later **compositor proof** are separate acceptance stages. The first is not a cheap aggregate-view substitute; it must exercise a mesh at every scale, then the compositor is the next stage.
- At scale `s`, one local unit is `10^s` metres. The same parent unit spans ten child-scale units per axis. Re-expressing a position as `10 × parent_position` is incomplete when entering a particular child cell: subtract that cell’s integer origin to obtain its bounded child-local position.
- Earlier frustum-rasterization ideas are historical, not the current content contract. The camera/frustum can provide observer context; content should not author or know region addresses, and no fixed radius is wanted. The engine’s generic traversal/entity machinery and content-authored LOD behavior still need a clear interface.
- Mesh is a reusable typed engine capability, while the cube’s size/extent and choice of capabilities are authored data in content. The content should not need to implement engine library code to describe a Phenomenon.
- The logical/presentation split uses distinct ECS entities. One logical Phenomenon may have multiple presentation entities and interaction proxies. The exact typed relationship and cardinality across Phenomenon Models still need a small diagram.

## Fourth interview — scale-local authoring and repository boundary

| # | Question focus and why it matters | Your answer / resulting direction |
|---:|---|---|
| 1 | Whether content should author recursive regions and chunk addresses directly. | No. Content should not know about regions. Engine machinery supplies generic address traversal/entity creation; content remains mostly scale-local and defines what happens at each scale. Content may hardcode local or global positions where useful. The exact interface between scale-local authored rules and engine traversal remains open. |
| 2 | Whether logical-side LOD and presentation-side LOD can be independent given an infinite view range. | No, not fully. Far-visible things need higher/coarser scale models while nearby things need lower/finer materializations, so observer context links logical active-model selection and visual relevance. Keep responsibilities distinct, but do not assume the policies are independent. |
| 3 | Whether scale-local Phenomena are the same concept as cross-scale Phenomena. | No. Use **Phenomenon Model** for a scale-local model. **Phenomenon** remains the cross-scale logical identity. |
| 4 | Whether components/capabilities are the whole authoring language. | The user floated “everything is a component” as a possible mental model, not an approved exact architecture. One possibility is serialized authored component data plus comptime-generated/registered infrastructure, but the boundary between data, component, capability, and behavior is still open. `Cube.geometry.rs` should exist as its own focused content unit, separate from an arbitrary-named Phenomenon definition. Concrete geometry implementation does not belong in `*.phenomenon.rs`; reusable geometry machinery belongs in the engine, while the exact role of geometry content remains to be pinned down. |
| 5 | Whether to use the ECS prototype repo as a Git submodule. | Reversed: no submodule. Keep the integration cleanly separated in this repository. A separate Core repository was mentioned as uncertain and is parked, not approved. |

### Working interpretation of the scale/LOD coupling

“Scale” is the local coordinate and model domain. “Logical-side LOD” chooses which Phenomenon Models/materializations are active across those domains. “Presentation-side LOD” chooses how active Models appear on screen. The contracts have distinct responsibilities, but an infinite observer range means they share relevant context. A large distant Phenomenon can still need a large-scale Model because it remains relevant; nearby, the observer sees a scale-appropriate subregion of it, with finer Models where needed. This suggests nested, observer-relative coverage rather than one globally selected scale per Phenomenon. A shared observer context feeding separate logical and presentation policies remains a proposal, not a decision.

## Fifth interview — model parameters, observer relevance, and ECS authoring

| # | Question focus and why it matters | Your answer / resulting direction |
|---:|---|---|
| 1 | Whether a scale-local Phenomenon Model is a reusable recipe instantiated by engine address machinery, and what inputs content sees. | Yes to the general idea, with a correction: “at whichever address is selected” sounded like content knew about or received region addresses, which is not intended. The engine owns address traversal/entity creation; an address is its placement/indexing machinery, not a required content parameter. A Model may use authored scale, local/global position, and other meaningful inputs. The exact inputs and how the engine maps those values into addresses remain open. |
| 2 | How infinite viewing range affects logical-side LOD. | Large distant things can remain modeled at a large scale when relevant. Up close, the observer should see a scale-appropriate subregion, with finer-scale materialization where needed. The interpretation is nested observer-relative coverage; logical representation and presentation fidelity remain distinct, but not independent of observer context. |
| 3 | What reusable `*.geometry.rs` content should contain. | Still undecided. It must be reusable and separate from Phenomenon definitions, but no particular data/procedure split is selected. |
| 4 | Whether raw ECS concepts belong to reusable engine machinery beneath authored content, and whether Bevy plugins/groups can organize it at very large scale. | Yes. Entities, Resources, and other raw ECS concepts count as reusable engine behavior. “Everything is a component” is not a literal claim that every ECS concept is a Component; the intent is that authored capabilities can be built from reusable ECS machinery. The user proposes Plugins/PluginGroups to compose and order features while keeping sibling capabilities independent. Treat that as a promising hypothesis, not a rule that every module becomes a Plugin. |

### Bevy composition finding — current evidence, not a design decision

Bevy `Plugin` is an application-configuration unit: it can register resources, systems, and other setup through a mutable `App`. `PluginGroup` composes plugins and allows them to be enabled, disabled, or reordered. This gives useful composition and setup ordering, but does not by itself enforce isolation between sibling plugins. Runtime system ordering is a different mechanism: Bevy schedules systems using data-access conflicts and explicit system/set ordering. Compile-time module/crate visibility and narrow shared types are still needed if siblings must be prevented from depending on each other's internals. Therefore plugins look promising as one composition layer, but are not alone a complete architecture for a very large engine/content codebase.

The linked `improve-codebase-architecture` skill is a codebase-review workflow focused on deepening modules, locality, deletion tests, and scoped exploration. Those principles can inform later architecture audits. Its HTML-report/subagent procedure and prescribed vocabulary are not automatically adopted as the USF architecture or authoring contract.

## Canonical scale-local partition boundary — implementation direction, 1 January 2027

`ChildCell` is the canonical cross-scale volume partition: one child cell is
one of the radix cells in its parent chart. It now owns those bounds and the
parent-to-child rebase, so address traversal, materialized model bounds, and
geometry transitions share one interval convention. The geometry partitioner
uses the cell to refine a surface around the child aperture. That refinement
is a mesh-specific consumer of the canonical partition; its dense sample band
is not itself a general within-scale chunk/subchunk loader. Keep these two
levels distinct. The aligned and shifted cube scenarios use the same shape
and resolution to compare whether placement against the canonical grid changes
the observed seam.

For the current workbench proof, realization residency is bounded to the
observer's ancestor chain through its active scale plus one finer buffer model.
The full 71-scale ladder remains addressable, but finer descendants are not
created until they enter that observation window. When the observed path
changes, the POC preserves the shared prefix and rebuilds from its last common
ancestor. This is an implementation policy for the current composite viewport,
not yet the general logical-LOD policy for USF content.

## Still open before a design can be approved

- Keep `usf-ecs`, `usf-ecs-macros`, and `usf-app` cleanly separated as crates in this repository. Do not mount the external ECS repo as a submodule. Whether Core ever becomes a separate repository remains parked.
- What exactly is resident at every ancestor: entity identity and relationship only, authored abstract state, mesh data, or some combination. The POC must exercise mesh at every scale even though arbitrary Phenomena need not always have meshes.
- The exact relationship among a logical Phenomenon entity, per-scale Phenomenon Models, presentation entities, and interaction proxies. The halves are separate entities; a compact identity/relationship diagram is still needed.
- What belongs in reusable `*.geometry.rs` content, and how an arbitrary-named `*.phenomenon.rs` refers to it while remaining strictly on-topic and data-driven.
- How one “enlarge/shrink me” request picks the target region under the current anchor, especially on boundaries and when the requested finer address is unavailable.
- What “parent visible after child ready” means in pixels and in data ownership.
- How content-authored logical-side LOD selects nested, observer-relative Phenomenon Model coverage across an effectively infinite viewing range, without content knowing region addresses. A single nested path is insufficient; a fixed view-demand radius is rejected. Large distant Models may remain relevant while finer nearby Models cover only local subregions. The exact policy inputs and relation to presentation LOD are not designed yet.
- What a Phenomenon Model may be parameterized by: scale, authored local/global position, other semantic values, or some combination. The engine-owned region address should not silently become the content authoring concept.
- Whether Bevy Plugins/PluginGroups are the right composition units for capabilities and larger subsystems, and which constraints actually ensure sibling independence beyond setup ordering.
- Exact scale-position math: coordinate origin conventions, cell index calculation, child-local rebase, coarsening behavior, and round-trip precision. Determine which reusable math types belong in Core versus a library/tool layer before content depends on them.
- Whether a visual proof of one-scale-at-a-time mesh inspection should also show bounded camera coordinates or only expose the sampled address and local position; the non-interactive validation details remain to be designed.
- How root/region IDs are encoded in Core and how those IDs represent paths through empty scale slots.
- What the minimum observable rejection cases are (for example: a scale step changes global placement; a child appears outside its parent; local coordinates exceed bounds; missing scale silently permits descent; region identity changes with camera motion).

## Evidence and scope notes

The branch starts from the actual ECS integration commit `303357f`, where `usf-ecs`, `usf-ecs-macros`, and related crates are ordinary workspace members, and `usf-poc` uses that integration. The later submodule exploration was superseded: the current decision is to keep ECS separated as crates in this repository, with no submodule. The temporary inspection clone in `/tmp` is not part of the repository or the source tree.

Historical submodule investigation (superseded): a temporary inspection found the external ECS repository organized as a standalone Cargo workspace. Its source/layout details do not define the current retry; the decision is to keep the integrated ECS crates in this repository without a submodule. The temporary inspection clone in `/tmp` is not part of the repository or source tree.

The current [USF Living Research Map](USF-Living-Research-Map.md) and [USF checklist](usf-todo.md) contain historical and current conclusions about Core/POC boundaries, scale semantics, authored content, and ECS integration. The opening fractal-proof section and active checklist define current implementation state; this interview record is historical input.
