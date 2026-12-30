# USF Prototype branch decision and complexity audit

**Snapshot:** 30 December 2026, branch usf-multiscale-worlds-and-compositor at commit 4669cd3.

This records material design choices implemented or assumed across the two current feature branches. It is an audit of code and branch history, not a claim that every choice is final or owner-approved. “Owner-directed” means the user gave that direction or approved the specific proposal; “implementation choice” means the user authorized the work but did not separately settle that detail; “open” means current code is evidence to review, not a settled requirement.

The current branch descends from usf-poc-ecs-integration; neither branch has been merged to main. Read this alongside usf-todo.md, USF-Living-Research-Map.md, USF-Changeset-Checklist-Review.md, and crates/usf-poc/INVARIANTS.md.

## 1. Branch-scale change

Tracked Rust under crates/, counted from Git blobs at each branch tip (nonblank lines not beginning with //, an approximate code-line count):

| Snapshot | Files | Code-ish lines | Blank + line-comment lines | All Rust lines |
|---|---:|---:|---:|---:|
| main (cc341f2) | 90 | 12,759 | 1,362 | 14,121 |
| usf-poc-ecs-integration (303357f) | 158 | 31,793 | 4,645 | 36,438 |
| Current feature branch (4669cd3) | 190 | 36,535 | 5,105 | 41,640 |

The first branch adds about **19,034 code-ish lines net** over main; the second adds about **4,742** over the first. These are net branch-tip counts, not gross added lines or authored-only code. The first jump is mainly the imported usf-ecs / usf-app / proc-macro substrate plus a large POC integration/rewrite; the second is primarily POC geometry/runtime and workbench multiscale support.

## 2. Material decisions and interpretations

### A. Substrate and crate boundaries

| Decision embodied in code | Direction source | What is true now | Review status |
|---|---|---|---|
| Keep usf-core independent of Bevy and run the POC on a USF-named ECS/App surface. | Owner explicitly chose a full USF ECS approach, then authorized bringing the ECS prototype into this repo and using it for the POC. | usf-ecs, usf-app, and usf-ecs-macros are workspace crates; the POC calls those APIs rather than importing bevy_ecs directly. | Direction owner-approved. The import/fork boundary and how much of Bevy to mirror are implementation choices. This brought roughly 10.9k code-ish lines of substrate into the repo; it is not a thin adapter. |
| Pin the substrate to Bevy 0.20.1 source from USF-ECS-Prototype commit c6a3012. | Implementation choice, recorded in the research map. | Cargo source/dependency state corresponds to that snapshot. | Maintenance/fork synchronization remains open. “95% use-case coverage” was a target, not proven by this POC integration. |
| Put POC domain meaning in usf-content/ and POC runtime/Bevy wiring in src/. | Owner repeatedly clarified this split and rejected gravity as the POC’s identity. | Authored gravity, orbital, box, and scenario content is under crates/usf-poc/usf-content/; host and transition work stays in src/. | Direction approved. Current src/runtime/ and src/orbit/ still mix overlapping responsibilities. |
| Keep one POC Universe, with optional typed domain buckets rather than a separate CubeUniverse. | Owner explicitly said one Universe and no second POC; the one-Universe plan followed. | PocUniverseDefinition/PocUniverseState host gravity and geometry through one POC. | Direction approved. Composition is still concretely shaped around gravity plus Option<CubeContent>, so unified but closed over current domains. |
| Use typed Rust composition, not graph authoring or a heterogeneous runtime content registry. | Owner rejected graph authoring and asked for focused Rust content modules and Universe composition. | Homogeneous structs/buckets compose current content. | Direction approved. Whether this is sufficiently direct to author remains open. |

### B. Field, semantic and phenomenon lifecycle

| Decision embodied in code | Direction source | What is true now | Review status |
|---|---|---|---|
| Rebuild the two-mass POC around analytical Field procedures, classification, Semantic State and Phenomenon materialization. | Owner approved the field-first redesign, then clarified that richer explicit creation may initialize multiple layers and a Field-only input may still be inferred. | Startup combines PocFields.mass procedures and PocPhenomena.spherical_mass_creations; both are classified into SphericalMass state then materialized as PointMass. | Core direction approved. The two sources converge on the same classifier route; explicit creation is not a distinct direct cross-layer creation mechanism. |
| Give each Field an empty/root baseline and treat unsupported non-root contributions as temporary; do required classification/materialization in the same initial transition. | In the approved design proposal; later corrections changed which origins were allowed and made initial objects removable. | Mass and Gravity have zero baselines. There is no cross-tick pending classification. Required transition failure does not publish partially accepted state. | POC rule, not Core law. |
| Remove a contribution when its originating procedure is removed. | User directly answered that losing backing means removing the contribution. | Removal and reset paths retract related accepted state. | Owner-directed. |
| Keep Fields, Semantic State and Phenomena distinct, but publish linked candidate changes through one POC authority. | Owner ontology direction and approved transition proposal. | Candidate preparation and accepted publication are separated; POC ECS publication checks/updates Field, Semantic State, Phenomenon and mechanism projections together. | Proof for this content, not a generic Core coherence guarantee. |
| Make accepted mass Semantic State the steady-state gravity input after Field bootstrap; Phenomenon components are checked mirrors. | Implementation choice made to keep a single accepted source and atomic publication. | Later transitions read AcceptedSemanticState<SphericalMass>, evolve and rebuild Fields, then publish Phenomenon property components as mirrors. | **Not a user-settled ontology rule.** It means the implemented system is not symmetric three-layer co-evolution. |
| Keep classifier working memory separate from accepted classification state. | Supported by the approved design and Core contract, but specifics are POC choices. | Orbital coordinator retains process/regime evidence; accepted Orbit state is a separate Semantic State value. Classifier dependencies remain metadata strings rather than executable bindings. | Principle sound; mechanisms and ownership still need review. |
| Use a preallocated PhenomenonId as Mass procedure identity; Box procedures use separate IDs and a realization association. | Implementation choice for two domain examples. | MassContribution.identity is a PhenomenonId; BoxProcedure has a procedure ID and is joined to a Phenomenon through CubeRealization. | **Inconsistent identity semantics across domains**, now tracked. |
| Put sample(address) and procedures() on the Core Field contract. | Owner explicitly said both are equally legitimate, then selected “Every Field supports both.” | Core Field API exposes both capabilities. | Owner-directed contract. A semantic coherence rule between procedures and samples is still missing, especially for acceleration/approximation. |

### C. Gravity, orbits and Solar System content

| Decision embodied in code | Direction source | What is true now | Review status |
|---|---|---|---|
| Keep gravity algorithms in POC content and support multiple gravity/evolution mechanisms by operational domain. | Owner asked for content-defined gravity kernels and domain-specific operating regimes. | Content includes Gravity, N-body, Kepler-pair, scale gravity and hyperbolic variants. A coordinator selects mechanisms. | Content direction approved; family and selection details are implementation choices. The scheduled path still requires orbital Semantic State even for N-body evolution. |
| Preserve N-body trajectory as physical truth; allow orbital semantics/Kepler mode only while an isolated pair is eligible, otherwise fall back. | Owner approved exact isolated two-body mode then fallback, with hysteresis and no snapping as requirements. | POC has an exact-pair / N-body split; Solar System does not receive a Universe-level orbital classification. | Direction approved. Classifier remains narrow; regime selection is partly coordinator-owned, not a general classifier-to-kernel composition. |
| Add a named 36-body Solar System with same-epoch Cartesian vectors and provenance. | Owner explicitly requested it. | SolarSystem scenario includes Sun, planets, selected moons, dwarf planets and asteroids with pinned epoch/frame/units and source note. | Target owner-requested. Exact source data, body set, epoch/frame, and numerical method were chosen during implementation. Close-moon convergence remains poor at default timestep; this is not a validated ephemeris model. |
| Use a spatial index and direct-small-source / Barnes–Hut-large-source path. | User required very high gravity performance and accepted storage/index implementation as POC/engine tooling rather than Core ontology. | Field implementations maintain spatial acceleration; N-body evolution uses fused direct procedure evaluation up to 64 sources, then a materialized/indexed Gravity Field route. | Performance architecture was an implementation choice. The route switches numerical method at the threshold; the displayed Field is not literally sampled by the common small-N evolution path. |
| Optimize both tick and paused-observation work; cache unchanged workbench projections. | Owner reported paused lag and demanded deeper performance improvements. | Research map records 47.6 µs/tick mean in one local release probe; initial/steady observation 1.10/2.46 ms release for the 36-body POC, but full GUI FPS and multiscale All performance are unmeasured. | Local evidence only. No claim that all workbench paths meet the target. |

### D. Scale, time, cube generation and presentation

| Decision embodied in code | Direction source | What is true now | Review status |
|---|---|---|---|
| Interpret scale label s as one local unit representing 10^s metres; positive/coarse labels are ancestors of negative/fine labels. | Owner confirmed the engine convention. | Scale labels are PocScale(i32); per-scale ScaleSpacetime carries numeric mappings. | Convention approved, but generic validation does not enforce the formula; geometry observation derives display units from 10^s m while gravity uses authored names/mappings. |
| Keep tick cadence fixed while mapping local simulated time by scale. | User clarified “nothing should actually change the tickrate.” | Nested local clock changes per-scale simulated time progression inside transition prep, not Bevy update frequency. | Constraint owner-directed; mapping is an implementation experiment, not a general spacetime model. |
| Add Earth–Moon nested-scale and cube/fractal geometry proofs instead of treating 71 labels as proof of multiscale. | User asked to make multi-scale real and proposed cube/fractal geometry proofs. | NestedEarthMoon and several cube scenarios exist. Charts span scale labels; generated cube realizations are demand-driven. | Scope owner-directed; exact scenario structures and conversion/clock algorithms are implementation choices. |
| Split logical Phenomenon identity from scale-local realization and view-only projection. | User described one Phenomenon spanning entities/representations; later approved the entity-realization proposal. | Core has RealizationId; POC stores logical Phenomenon once plus realization/semantic data; workbench computes view projections. | Owner approved the split in principle. Specific data model, projection algorithm and anchor choice remain reviewable. |
| Treat chart conversion, world topology and view projection as different things. | Derived from the user’s entity split, portal/wrapping concerns and approved design. | Cube mappings/projected vertices are not portal or wrapping interactions. | Useful seam; no portal, non-Euclidean, or general topology behavior is implemented. |
| Feed frustum/anchor demand into Bevy-owned geometry generation, with domain generation logic selecting content. | Owner explicitly clarified the frustum provides information but domain code decides. | View demand calls generation/service machinery and generated realizations, Semantic State and Field procedures are accepted into POC ECS state. A global cap admits work according to service order. | **Current architecture conflicts with the intended separation.** Demand can affect accepted membership and order; this is not just a disposable renderer residency cache. |
| Implement recursive fractal cube generation and composite rendering with bounded local geometry. | Owner asked for recursive multi-scale cube and view composition; specifically suggested aperture/stencil as a principle. | Current content has recursive generation below an S0 root; chart ancestry exists across scales. Projection composes mappings toward a coarsest mapped chart. | **Not the promised broad proof yet:** upper S+1…S+35 entries are charts, not pass-through generated Phenomena/Fields/semantic states; no proven scalable aperture/LOD chain; generated state is demand-order-sensitive; All view has DTO duplication and lags. |
| Keep geometry translucent with depth-buffered surface rendering and MSAA. | User directly requested depth-buffered visibility and selected translucent fill; later reported aliasing and accepted its eventual fix. | Workbench uses a depth-buffered path and multisampling. | Visual fix owner-requested/accepted; renderer remains a substantial bespoke block. |
| Add registerable visualization providers and field/geometry display modes. | User asked for reusable, configurable representations/providers. | Runtime workbench has provider registration/configuration and multiple drawing paths. | Intent is owner-directed; implementation modularity and domain neutrality are not established. |

### E. Scheduling, command/observation surfaces and audit decisions

| Decision embodied in code | Direction source | What is true now | Review status |
|---|---|---|---|
| Use one exclusive Bevy Update system as the POC-wide transition authority. | Implementation choice to preserve atomic publication while integrating the POC with USF ECS/App. | It loops POC scales, coordinates gravity/orbit, prepares one candidate and publishes. Kernels are content Rust calls, not independently registered Bevy schedule systems. | **Not approved as the long-term authoring model.** It preserves atomicity but does not demonstrate mechanism composition through Bevy schedules. |
| Put Universe lifecycle and runtime observation/command exchange in Core. | Earlier owner direction moved the app-facing Rust exchange into Core; changeset also asks to separate fundamental contracts from workbench integration. | usf-core/src/runtime.rs contains snapshots, view demand, sampling, commands, inspectable values and runtime traits. | Material unresolved boundary decision; small LOC, high architectural reach. |
| Keep one typed content composition but let current integration know concrete gravity/geometry buckets. | One-Universe plan and readable authored modules. | Central POC validation/installation/observation still knows concrete domains. Adding another domain needs central edits. | **Closed composition is an implementation tradeoff.** No dynamic registry was added; “add one focused file and register it” is not yet true. |
| Expose mechanism inventory, active selection, Field snapshots, chart mappings and relations to workbench. | User wants inspectable simulation; DTO shape was an implementation decision. | DefinitionInventory, UniverseSnapshot and RuntimeCommand include more than this POC supports. Some fields lose chart or scale availability; active Kernel selection uses a synthetic mechanism-state entry the inspector cannot join. | Observation is incomplete/inconsistent; tracked in TODO. |
| Make Core command vocabulary broad and let POC reject unsupported operations. | Implementation choice inherited from broad Core exchange contract. | Core exposes Field writes, representation replacement and sequence duplication; POC rejects some. UI can imply actions content cannot accept. | Known contract/UX mismatch. |
| Keep persistent research map/checklist and correct stale claims against current source. | Explicit owner instruction. | Map and TODO record decisions and source-backed gaps; stale checked claims have been corrected. | “Documented” does not mean “resolved.” |

## 3. Current LOC distribution

cloc on current tracked Rust gives **36,535 code lines**, 2,713 blanks and 2,392 comment lines across 190 Rust files (41,640 physical lines). The earlier “about 41k” used physical lines; “36.5k” is code lines. Neither count measures complexity.

| Crate | Code lines | Share | Files | Main contents |
|---|---:|---:|---:|---|
| usf-poc | 13,152 | 36.0% | 86 | 7,679 engine/host/runtime + 5,473 authored content |
| usf-runtime-workbench-ui | 11,845 | 32.4% | 46 | 3D surfaces, providers, viewport, panels, selection and pages |
| usf-ecs | 6,068 | 16.6% | 31 | World, queries, components, commands, observers, relationships, system parameters |
| usf-app | 3,464 | 9.5% | 13 | App, schedules, plugins, systems, observers and sub-app lifecycle |
| usf-ecs-macros | 1,376 | 3.8% | 4 | Proc-macro support |
| usf-core | 608 | 1.7% | 9 | Stable identities/contracts plus runtime exchange DTO/traits |
| runtime workbench binary | 22 | <0.1% | 1 | Entry point |

POC content alone is more than twice the earlier aspirational ~2,500-line ceiling; full POC is over five times that. It now contains several domains/experiments, not only the two-mass scene, but the gap is still a valid architecture review signal.

### POC subtree code counts

| Area | Code lines | Files |
|---|---:|---:|
| src/runtime/ | 5,366 | 26 |
| src/ecs_integration/ | 949 | 6 |
| src/orbit/ | 636 | 4 |
| usf-content/kernels/ | 1,399 | 6 |
| usf-content/fields/ | 1,011 | 5 |
| usf-content/scenarios/ | 913 | 5 |
| usf-content/universes/ | 702 | 2 |
| usf-content/classifiers/ | 433 | 3 |
| usf-content/geometry/ | 344 | 3 |

### Complexity distribution

There is no defensible universal scalar for “code complexity.” I separate algorithmic, state/authority, integration/boundary, and presentation/interaction complexity.

1. **Highest concentration: POC geometry/runtime.** It combines authored recipe evaluation, frustum demand, caps, generated entity lifecycle, relations, Field procedure edits, classification, realization mapping, commands, observations, and presentation-facing data. The key issue is not length alone: view demand can affect accepted simulation membership.
2. **Gravity/orbit/transition integration.** Startup classification, accepted Semantic State, PointMass ECS components, orbital coordinator, Kernel choice, Field rebuilding and publication cross several layers. Current metadata does not bind declared dependencies to executable typed inputs; N-body cannot run independently of orbital state.
3. **Workbench UI.** 32.4% of code lines. Largest current files include depth_surface.rs (1,324), providers.rs (977), phenomena page (944), viewport_ui.rs (659), runtime.rs (655), fields page (645), viewport.rs (561). This surface contains specialized rendering, chart projection, provider configuration, navigation and data shaping; reusable panel grammar does not yet imply reusable responsibility boundaries.
4. **ECS/App substrate.** 10,908 code lines, broad and distributed across a Bevy-like API. User explicitly wanted a substantial USF ECS dialect, so size alone is not a reason to delete it. Open: how much the POC exercises and whether fork maintenance remains aligned.
5. **Core.** 608 code lines (1.7%), but its 344-code-line runtime.rs carries snapshots, Field sampling/procedures, view demand, commands and inspectable values. Small by LOC, high leverage by contract.

Largest file sizes are review signals, not verdicts: ECS query/world/observer are 967/905/635 code lines; POC observation is 712; App system is 695; POC spherical procedures is 562. The worst complexity can be in couplings rather than the largest files: view demand vs accepted world, generic commands vs actual POC capabilities, inconsistent scale units, and multiple builders of a complete UniverseSnapshot.

## 4. Open queue beyond the newest findings

The current TODO has 91 unchecked and 79 checked rows. Major open groups:

- **Transition/lifecycle:** explicit creation versus inference; Field-originated changes after semantic-state authority; cross-domain startup preflight; removal/invalidation; classifier/Kernel memory ownership; atomicity boundary.
- **Mechanism execution:** N-body independent from orbit; scale-scoped and joinable active Kernel inventory; typed dependencies vs provenance; exclusive host system vs independently composable schedule systems.
- **Field semantics:** sample/procedure coherence; chart-qualified procedure/sample observation; Box Field dispatch; procedure vs Phenomenon identity; Mass procedure’s kinematic payload; exact/approximate regimes.
- **Scale:** validate unit convention; chart-local conversion vs display labels; frame-qualified extents; scale ancestry vs pass-through generation; per-scale availability; general spatial/temporal dimensional coupling.
- **Geometry/generation:** separate deterministic recipe truth from frustum/residency; preserve domain decision authority; remove view-order dependence; real All/LOD/aperture behavior; avoid duplicated topology and dropped floor; measure total multiscale path.
- **Observation/workbench:** one Universe snapshot owner; demand trajectory products; expose supported command capabilities; preserve chart and scale availability; fix active-Kernel join; avoid copying Field indexes; distinguish view demand from simulation commands.
- **Content/organization:** reduce POC size; clarify runtime/orbit/geometry/ecs integration boundaries; decide what adding a focused content file should require; isolate or compose H³.
- **Validation/performance:** no whole-app All-scale benchmark; Solar System close-moon convergence issue; no general multi-scale benchmark; keep tests sparse and invariant-driven.

The map has further foundational research on causality, semantic persistence, spacetime, aggregation, temporal reconstruction, world topology, observer time and multiverse operations. These are not implemented by this branch.

## 5. Main corrections for review

- This is not “the USF is nearly implemented.” It is an integrated substrate experiment plus one increasingly broad POC.
- The POC is no longer a small two-mass proof by source count; the baseline scenario may remain small, but its crate contains Solar System, multiple gravity regimes, nested scales and geometry.
- Current scale charts do not prove pass-through world generation at every scale. OrdinaryFractal generation starts at S0 and recurses finer.
- The cube path is not a general scalable multiscale compositor. It has logical identities, realizations, mappings and view projections, but not a proven view-independent world-generation/residency split or general aperture/LOD system.
- Field sample and procedure access are both first-class by owner decision, but their required relation is unexpressed.
- TODO checkmarks describe implementation/documentation evidence, not owner-approved final architecture.

## 6. Evidence limits

Branch counts were calculated from tracked Git blobs. “Code-ish” excludes blank lines and lines beginning with //; it is not a Rust parser and may count block-comment lines as code. Current per-crate/per-file code counts use cloc 2.10. No builds or tests were run for this documentation audit. Findings in the map/TODO are queue items, not fixes.

## 7. Post-audit source checkpoint

**Current branch tip:** `96be9ab` (`usf-multiscale-worlds-and-compositor`). The tables and detailed inventory above remain a snapshot of `4669cd3`; the following source changes supersede its cube and observation descriptions.

- The recursive cube generator, four cube scenarios, child materialization, view-order-dependent membership, generation queue/cap, and cube relation records were removed. The active geometry content is one S+35 cube, 71 declared scale domains, a focused surface-partition Kernel, and transient Bevy-owned surface residency. Residency reads the accepted root Box procedure and clears when the root or procedure is removed.
- Surface residency is presentation state, not canonical cube content. Lower scale domains do not yet have detailed Box Field, Semantic State, or Phenomenon state. This is a bounded presentation proof path; it is not top-down world generation and it has not passed the user’s S+35-to-S-35 visual acceptance gate.
- All-scales observation now builds geometry through one all-scale projection instead of re-running the geometry ECS scan for each scale. It forwards the view’s scale floor, filters gravity observations against that floor, and no longer copies chart mappings once per scale. The observer still constructs public DTOs and mixes metadata ownership; the runtime cost has not been measured in the running workbench.
- Field snapshots inspect stored Mass and Gravity Field representations through a scoped borrow. They no longer clone the complete Field representation and its spatial index just to build observation DTOs.
- `cloc` 2.10 currently counts **34,864 Rust code lines across `crates/`** (182 files). The `4669cd3` snapshot counted 36,535 across 190 tracked Rust files. The current source count is 1,671 lower by that measure; this is a real reduction, but the POC and workbench remain large and the count does not prove that their boundaries are sound.
- `cargo check -p usf-poc -p usf-runtime-workbench-ui` passes for the source checkpoint. No tests were added or run. Formatting and whitespace checks pass. Frustum traversal through every transition, camera-pose continuity, crack/overlap behavior, all-scale frame time, and unchanged canonical state under view servicing remain unverified.

## 8. Snapshot and scale-invariant cleanup

**Checkpoint:** `1b6d24c` (`usf-multiscale-worlds-and-compositor`). Three focused commits followed the `1474a40` source checkpoint. Across those changes, the tracked diff was 123 insertions and 142 deletions (19 net lines removed); this is a small structural cleanup, not a claim that the POC bloat is resolved.

- The Core snapshot contract now describes `UniverseSnapshot::spatial_extent` as bounds in one coordinate chart. POC observation no longer numerically unions gravity and geometry extents, since those domains may use unrelated local charts. Geometry aggregation now selects one demanded chart, or a single unambiguous chart when there is no demand. Workbench scale-change framing uses one chart's authored bounds and refuses to aggregate multiple chart IDs at the same scale. The representation still omits chart identity from individual Phenomenon and Semantic-State extents; camera-target framing can therefore still consume a chart-local extent without proving it matches the active observer chart.
- Geometry observation no longer constructs a second complete `UniverseSnapshot`; it appends geometry-domain observations into the POC snapshot. This removes duplicate Universe metadata assembly in that path. `gravity_snapshot` still constructs a full snapshot, and All-scales observation still merges per-scale gravity snapshots, so complete assembly ownership remains open.
- The one-cube content validator now enforces `10^s` metres per local unit for each of its 71 scale domains, in addition to the adjacent S+35…S-35 parent chain. This is intentionally a cube-proof rule; it does not force the same unit convention on every POC scenario. `NestedEarthMoon` and display-unit consistency remain unresolved.
- Scoped Rust formatting and whitespace checks passed. `cargo check -p usf-poc -p usf-runtime-workbench-ui` passed without warnings after removing the stale geometry metadata import. No tests were added or run. The GUI is still not interactively verified through the full scale chain; current desktop automation fails while writing its kernel assets because of a quota error.

## 9. Extent frame identity

**Current branch tip:** pending commit on `usf-multiscale-worlds-and-compositor`.

- `SpatialExtent` now carries an optional chart ID. `None` means the scale's default frame; chart-local geometry extents identify their chart. Cube Semantic-State projections obtain the chart by joining through their `RealizationSubject`, because the realization and accepted Semantic State are separate ECS entities.
- POC extent aggregation rejects mixed chart IDs. Workbench scale framing tags its selected chart; composite framing tags the unique chart-tree root when one exists. Subject tracking transforms a charted extent through the authored chart mappings into the active composite chart and declines to apply it if no path exists. This removes the prior implicit coordinate mixing for charted extents. A scale-default extent still has no authored mapping into a local chart and is intentionally not tracked in composite mode.
- The Core/POC/workbench compile and scoped Rust formatting/whitespace checks pass. No tests were added or run. Interactive validation remains required, including selecting/tracking the cube while traversing charts, checking boom framing after mapping, and traversing all 70 refinements in both directions.
