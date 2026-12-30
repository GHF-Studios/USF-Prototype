# One-Cube Scale Refinement Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Prove one canonical static cube can be inspected from S+35 through bounded local surface chunks at every adjacent scale down to S-35 and back, with nested stencil presentation and no view-order-dependent canonical state.

**Architecture:** `CubeContent` owns one cube structure across scale-local Phenomena. A content-defined meaningful finer region has a distinct Phenomenon identity and parent relation; a mesh-only partition does not. Deterministic addresses are derived from authored region structure, never from frustum traversal order. The POC's Bevy geometry service maintains bounded view-scoped residency for those authored regions. It cannot establish or delete canonical Phenomena, Semantic States, or Field procedures while servicing a camera. The existing chart transform and depth/stencil renderer are retained where they satisfy continuity and nested replacement.

**Tech Stack:** Rust workspace; `usf-core`, `usf-app`, and `usf-ecs`; eframe/egui plus glow for the existing runtime workbench.

**Spec:** `docs/superpowers/specs/2026-12-30-one-cube-scale-refinement.md`

## Global Constraints

- One POC Universe and one authored cube hierarchy; do not keep the six-attached-cube model or repeated whole-cube clones as a parallel implementation.
- Scale labels are every integer from S+35 through S-35; one local unit at S*s* means 10^s metres.
- Meaningful finer-scale regions are new scale-local Phenomena with new IDs and explicit parent relations. Mesh-only tessellation may remain within one Phenomenon.
- Content defines which addressed regions exist and what they mean. View demand controls preparation/residency only.
- All geometry and camera transforms use bounded local chart coordinates.
- View demand can select chunk residency but cannot change canonical world membership, field state, or semantic state.
- View service must not run or advance the Universe simulation tick.
- Reuse existing chart and compositor machinery where it fits; do not add a generic terrain engine or second geometry runtime.
- Replace obsolete code and track touched LOC before/after; correctness remains the acceptance gate if a net reduction is not feasible.
- Do not add a test suite. Document invariants and verify with workspace compilation plus interactive scenario inspection.

## Review Focus

- Round trip from an S+35 face chart to each finer chart and back preserves the same physical face point; inspect through an authored invariant and the chart-transform call path.
- Neighboring face patches share vertices and emit no duplicate interior boundary faces; inspect the partition addressing and generated mesh boundary rule.
- Repeating/changing view demand cannot alter canonical cube/Field/Semantic-State membership; inspect `service_view` writes and compare accepted state before/after demand service.
- Partial chunk availability retains the parent/coarse face patch until child replacement chunks are ready; inspect residency-to-snapshot projection and renderer fallback.
- Seventy nested scale transitions remain within stencil depth and preserve correct depth occlusion; inspect mask range and verify in the running workbench.
- The simulation tick/update cadence is unchanged by view servicing; inspect the `RuntimeAccess::service_view` call path and `UniverseState::step` schedule.

---

## File responsibilities before the tasks

- `crates/usf-poc/usf-content/scenarios/Cubes.scenario.rs`: sole authored cube content, full scale domain and partition policy.
- `crates/usf-poc/usf-content/geometry/CubePartition.geometry.rs`: bounded mapped-region shape used by cube surface patches.
- `crates/usf-poc/usf-content/geometry/CubeChart.geometry.rs`: authored root chart definition; generated patch charts are view residency.
- `crates/usf-poc/usf-content/kernels/CubeSurfacePartition.kernel.rs`: stable face/tile address and parent-region rule.
- `crates/usf-poc/src/usf_content/scenarios.rs`: POC scenario inventory and default scale.
- `crates/usf-poc/src/runtime/cube/surface_chunks.rs`: view-only resident patch charts/mappings. The old `generation/` module tree has been removed.
- `crates/usf-poc/src/runtime/cube/{topology,observation,install}.rs`: canonical root and chart topology, plus residency projection into snapshots.
- `crates/usf-runtime-workbench-ui/src/ui/{scale_navigation,viewport}.rs`: semantic scale entry/exit and the local camera pose.
- `crates/usf-runtime-workbench-ui/src/ui/visualization/representations/depth_surface.rs`: existing nested GPU stencil/depth compositor; retain its responsibility and avoid unrelated UI redesign.
- `crates/usf-poc/INVARIANTS.md`, `docs/usf-todo.md`, and `docs/USF-Living-Research-Map.md`: record what is guaranteed, what remains out of scope, and evidence status.

### Task 1: Make the one-cube scenario the actual full-range root

**Files:**
- Modify: `crates/usf-poc/usf-content/scenarios/Cubes.scenario.rs`
- Modify: `crates/usf-poc/src/usf_content/scenarios.rs`
- Modify: `crates/usf-poc/src/runtime/poc_universe_state.rs` only if definition default-scale composition requires it
- Modify: `crates/usf-poc/INVARIANTS.md`

**Interfaces:**
- Consumes: existing `PocScaleDomain`, `CubeChartDefinition`, `BoxProcedure`, and `PocScenario` APIs.
- Produces: a `CosmicCube` scenario that has one logical cube, one S+35 root realization, and all 71 scale domains from +35 through -35; scenario default and initial scale are S+35.

- [x] Remove the extra S0 root realization from Cosmic Solid and make the cosmic cube the only acceptance scenario. Remove obsolete fractal/ordinary cube variants and their scenario-list entries where they exist only to preserve the rejected six-cube path.
- [x] Author the full `+35..=-35` scale range and deterministic adjacent chart ancestry for the one canonical cube.
- [x] Set the POC definition's default scale and workbench starting scale to `35` for this scenario.
- [x] Record the invariant that scale ancestry is coordinate scope, while the cube remains one canonical object; a scale chart does not imply a duplicated cube. View-resident patches are presentation data, not duplicated canonical Phenomena.
- [x] Run `cargo check -p usf-poc` and record the result in the progress ledger.

### Task 2: Replace cube attachments with stable surface partition addresses

**Files:**
- Add: `crates/usf-poc/usf-content/kernels/CubeSurfacePartition.kernel.rs`
- Add: `crates/usf-poc/usf-content/geometry/CubePartition.geometry.rs`
- Reduce `CubeRelations.geometry.rs` into `CubeChart.geometry.rs`; remove obsolete Phenomenon-relation records from this proof
- Modify: `crates/usf-poc/usf-content/scenarios/Cubes.scenario.rs`

**Interfaces:**
- Consumes: canonical cube face, current chart-local patch address, adjacent scale, and a localized `ViewDemand` for culling.
- Produces: deterministic candidate surface patches keyed by face and base-ten tile path; each patch defines its local chart embedding and exact parent aperture region. Candidate identity is independent of request/service order.

- [x] Define the minimal cube-face and tile address needed for stable 10×10 surface subdivision. The address is a face plus a vector of tile indices; no generic spatial-key framework was added.
- [ ] Replace six outside-face attached cubes with face-aligned mesh patches that partition the existing cube surface. Use one shared coordinate calculation for adjacent patch edges so boundary vertices match exactly.
- [x] Keep candidate enumeration content-owned and deterministic; apply frustum culling as a query over candidates rather than letting it change the authored partition definition.
- [x] Remove the old six-face attachment Kernel and the now-unreferenced recipe/relation helpers.
- [x] Check adjacent scale ratio against authored `ScaleSpacetime` rather than leaving 0.1 as an unchecked assumption.
- [x] Run `cargo check -p usf-poc`; rerun after final source cleanup and record the result.

### Task 3: Make chunk service view-scoped, bounded, and repeatable

**Current files:**
- `crates/usf-poc/src/runtime/cube.rs` owns cube-runtime orchestration.
- `crates/usf-poc/src/runtime/cube/{surface_chunks,install,topology,materialization,observation}.rs` own view residency and cube ECS projections.
- `crates/usf-poc/src/runtime/poc_universe_state.rs` owns the hosted POC state and imports the cube runtime.
- The old `runtime/geometry/generation/` tree and the ambiguous `runtime/geometry` module path are removed.

**Interfaces:**
- Consumes: `ViewDemand`, the authored cube partition rule, and the current `SpatialChartId` anchor.
- Produces: a bounded deterministic resident set of stable `CubeSurfaceChunk` realization data and chart mappings for snapshots/rendering. The canonical cube Phenomenon, Semantic State, Field representation, and simulation schedule remain untouched by view servicing.

- [x] Replace `CubeGenerationState`'s canonical generated-parent inventory with one view-residency resource; remove the global total-generation cap and scan cursor.
- [x] Keep chunk preparation outside `UniverseState::step`; the current service does not register another schedule or alter tick work.
- [ ] Verify parent/fine geometry replacement atomically through the existing nested compositor; compilation alone is not visual evidence.
- [x] Ensure servicing or changing view demand cannot call Phenomenon materialization, classifier acceptance, Field procedure mutation, Semantic State mutation, or canonical relationship mutation.
- [x] Project local meshes, resident chart mappings, and scale labels into `UniverseSnapshot`; patch-address identity is stable, while allocated chart IDs are resident-instance IDs.
- [x] Remove dead generation code and obsolete relation/recipe modules rather than preserving them as alternate implementations.
- [x] Workspace `cargo check` passes after the module-path cleanup; no tests were added or run.

### Task 4: Rebase camera intent at each entered aperture

**Files:**
- Modify: `crates/usf-runtime-workbench-ui/src/ui/scale_navigation.rs`
- Modify: `crates/usf-runtime-workbench-ui/src/ui/viewport.rs`
- Modify only if required by the scale-navigation contract: `crates/usf-runtime-workbench-ui/src/ui/canvas_navigation.rs` and `crates/usf-runtime-workbench-ui/src/ui/viewport_toolbar.rs`

**Interfaces:**
- Consumes: a current chart-local camera pose and an authored adjacent chunk mapping.
- Produces: an aperture-relative observer pose in the adjacent local chart. Fineward entry uses the forward ray/aperture hit (or the forward exit boundary when already inside), maps orientation, and frames the bounded aperture; reverse traversal maps the current focus into the parent chart and frames the corresponding parent aperture. This is semantic zoom, not preservation of physical camera distance.

- [x] Remove whole-rig affine scaling from each successful scale transition. Keep explicit user framing commands as separate behavior.
- [x] Preserve the mapped look direction while rebasing focus and framing to the entered aperture in each local chart.
- [ ] Traverse and return across all 70 transitions interactively; confirm the local observer, view demand, and visible aperture remain bounded and stable.
- [ ] Keep view floor and anchor consistent with the selected chunk path; make a missing child mapping request finer detail without changing canonical state.
- [x] `cargo check --locked --workspace -j 2` passed after the rebase change.

### Task 5: Present nested face patches through the existing compositor

**Files:**
- Modify only if required: `crates/usf-runtime-workbench-ui/src/ui/visualization/representations/depth_surface.rs`
- Modify: the POC-to-workbench projection that constructs `GeometryRenderMapping`/`SurfaceBatch`

**Interfaces:**
- Consumes: resident surface patches with one mapped parent region per chunk.
- Produces: a depth-correct nested aperture presentation in which each fine patch replaces its mapped coarse patch and no unrelated cube face is cleared.

- [ ] Feed face-patch geometry and exact mapped apertures into the current depth/stencil path; do not add a second compositor.
- [ ] Preserve parent geometry as fallback while child chunks are absent or still preparing.
- [ ] Keep translucent fill and existing antialiasing behavior. Do not mix unrelated toolbar/provider UI changes into this pass.
- [ ] Inspect both a front-on face and a grazing edge view at coarse, middle, and fine chart levels; verify no cracks, double edges, missing surface, or stencil overflow through 71 nested levels.
- [ ] Run `cargo check -p usf-runtime-workbench-ui` and record the result.

### Task 6: Verify the full proof, reduce dead code, and update the research record

**Files:**
- Modify: `crates/usf-poc/INVARIANTS.md`
- Modify: `docs/usf-todo.md`
- Modify: `docs/USF-Living-Research-Map.md`
- Modify: this plan's progress ledger

- [ ] Compare the exact touched POC geometry/runtime and renderer code-line counts to the pre-pass values (1,193 generation lines; 343 cube scenario lines; 186 six-face kernel lines; 1,406 depth-surface lines). Remove unused code and avoid retaining duplicate systems.
- [ ] Run `cargo check --workspace`; do not run `cargo test` or add tests for this pass.
- [ ] Launch the runtime workbench and inspect Cosmic Cube at S+35, traverse all 70 adjacent transitions to S-35, reverse back, change camera demand, and confirm the canonical one-cube/Field/Semantic-State state is unchanged.
- [ ] Confirm tick cadence is unchanged and record the inspected behavior and any limits in `INVARIANTS.md` and the research map.
- [ ] Mark only evidence-backed acceptance items complete in `docs/usf-todo.md`; leave unresolved terrain/LOD, additional domains, gravity, portals, and non-Euclidean spacetime work open.
- [ ] Commit and push the completed branch work.
