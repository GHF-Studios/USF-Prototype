# USF / POC Development Checklist

**Status:** Working checklist. This records the current direction and acceptance work; unchecked items are not a claim that the design details are already settled.

**Architectural target:** keep `usf-core` small and meaningful; keep USF-specific authored content in `usf-poc/usf-content/`; keep the POC engine and hosting machinery in `usf-poc/src/`; keep Bevy substrate crates and the workbench downstream. The workbench observes accepted simulation state and sends supported commands; it does not define the simulated Universe.

**Guardrails:** Use the [Living Research Map](USF-Living-Research-Map.md) and [USF Proposed Changeset review](USF-Changeset-Checklist-Review.md) as evidence and constraints. Keep the POC deliberately small until an actual content requirement pressures it. Do not grow the test pile casually; document a real invariant at its owner, and add tests only when they meaningfully protect it. Scale labels remain POC content, not a Core default. The ordinary two-mass and Solar System scenarios are single-scale; `NestedEarthMoon` is a first, bounded two-scale proof, not a general multiscale solution.

## 0. Cross-layer creation and accepted transitions — active

- [x] Keep Fields, Semantic State, and Phenomena distinct while allowing one authored cause to affect more than one layer.
- [x] Keep Field values/procedures separate from Phenomenon instances; a Mass Field is not a container of PointMass Phenomena.
- [x] Keep the POC's preparation and accepted publication boundary as the place that checks and publishes linked Field, Semantic-State, Phenomenon, and mechanism changes.
- [x] Make the two-mass startup an explicit POC cross-layer creation: authored Phenomenon name plus a Mass Field procedure; classify the procedure into accepted spherical-mass Semantic State; materialize the Phenomenon from that accepted result.
- [x] Keep a distinct Field-originating procedure path available for classification without a pre-authored rich creation.
- [x] Carry authored startup names on Phenomena instead of reconstructing them from identity in the workbench projection.
- [x] Allow the scenario's initial Phenomena to be removed at runtime; initial membership does not mean permanence.
- [x] Trace create, edit, classify, revise, invalidate, remove, and reset as explicit changes across all affected layers. The current POC information-preservation table is in `crates/usf-poc/INVARIANTS.md`; it also states what Field sampling cannot recover.
- [ ] Clarify the POC meaning of an **influence**: a content-authored causal input may carry typed manifestations across layers, but the manifestations and their accepted states remain separate. Do not promote a universal influence or transaction type into Core without evidence.
- [x] Make valid semantic loss/retraction distinct from inability to perform required simulation work. The POC's explicit removal and orbital fallback are valid retractions; malformed mass state or failed required evolution remains an error and does not partially publish.
- [x] Determine how a Field-only procedure can be classified, named or left unnamed, materialized, and later removed without fabricating information the Field did not contain. The current path classifies procedures, keeps identity explicit, uses only a generic fallback label when no name was authored, and removes all linked accepted representations together.
- [x] Record the current identity choice: a Mass procedure carries a preallocated logical Phenomenon identity so classification and a later materialization can refer to the same intended object. This is POC policy, not a claim that a Field contains a Phenomenon. Revisit distinct contribution IDs and authored relations if a scenario needs a contribution to live independently or map to multiple Phenomena.
- [x] Preserve the rule that classification is completed in the current required transition; do not allow pending required classification to silently span ticks.

## 1. POC scenarios and content authoring — progressive validation

- [x] Make scenario composition easy to read as typed Rust content groups for Phenomena, Fields, Semantic States, Classifiers, Kernels, and Universe composition; do not introduce a graph authoring tool or a heterogeneous content-unit registry. Each scenario now lives in its own POC `*.scenario.rs` content module and constructs a complete validated `PocContent` value.
- [x] Keep the two-spherical-mass scene as the smallest runnable scenario and keep its gravity transition representative of the real POC path. It is an explicit scenario factory, not an implicit `Default` Universe or a scene hidden in `POC.universe.rs`.
- [x] Add a POC-owned typed scenario catalog and scenario selection/reset to the runtime workbench. A scenario constructs and validates candidate state before replacing the current run; reset restores the selected scenario. Keep scenario execution and data in the POC, selection UI downstream.
- [ ] Leave an external scenario file format open until a typed Rust catalog proves insufficient for the actual authored body lists. If external data becomes necessary, define how it references executable Field, Phenomenon, Classifier, and Kernel content.
- [x] Add the **named Solar System** as a required later POC acceptance scenario: the Sun, eight planets, Earth's Moon, and a selected, explicitly named set of additional moons, dwarf planets, and large asteroids. Stage the collection if that keeps the first complete version reviewable.
- [x] Build Solar System initial state from same-epoch Cartesian ephemeris vectors with pinned frame, center/origin, time scale, units, and source solution. Do not initialize accurate interacting dynamics from rounded mean orbital speeds or circularized elements.
- [x] Store source/provenance alongside each imported scenario dataset. Check body mass versus system GM carefully so explicitly simulated moons are not double-counted.
- [x] Run the Solar System through the POC's actual N-body gravity Field/Kernel path, with named Phenomena and scenario reset. Keep visualization labels and physical radii as distinct observables.
- [ ] Expand orbital Semantic State beyond the present two-body-only classifier. Preserve N-body trajectories as physical truth; classify a pair only while authored evidence/perturbation rules support orbital interpretation, and fall back to raw trajectories otherwise.
- [x] Distinguish an actually measured zero pair-perturbation ratio from an unevaluated metric in runtime observation; the current multi-body path reports “not evaluated” instead of a false zero.
- [ ] Choose explicit conservation and trajectory-error criteria, then expand the pinned independent reference comparison beyond the Saturn/Mimas endpoint. The 365-day refinement probe in `docs/usf-solar-system-scenario.md` shows that excellent energy/angular-momentum conservation does not imply converged close-moon geometry: adjacent refinements differ by 191.5% for Saturn/Mimas at the current `dt = 0.01` day, and the two finest measured runs still differ by 15.85%. Exact-source refinement found 25.79% pair-separation disagreement between `dt = 0.01` and `0.005` day over 36.5 days. The pinned 2028-01-01 JPL endpoint shows Saturn position error around `2.73e-8 AU`, while Saturn-relative Mimas position/velocity residuals at `dt = 0.01` are `2.483e-3 AU` and `1.651e-2 AU/day`; halving the step reduces each by about 3.1x. This residual includes both numerical and model-physics differences, so no threshold is inferred. At `dt = 0.01`, exact-source and default-tree runs matched bit-for-bit over both 36.5 and 365 days, making time resolution the demonstrated issue for this scenario/settings. Choose policy against trajectory and runtime-cost criteria; do not treat conservation alone as acceptance.
- [ ] Keep the complete 36-body, single-scale POC gravity/Field transition comfortably below 1 ms per tick. The first optimized headless baseline is 153.9 µs/tick mean and 168.4 µs maximum batch mean on an Intel Core i3-9100F, timing 20,000 public `step()` calls after warm-up; it includes Field preparation, accepted publication, and bounded history, but excludes workbench observation/rendering. Confirm on intended hardware and workload conditions, and profile major phases if needed. Accuracy probes that execute hundreds of thousands of simulated ticks are offline diagnostics, not the runtime design; refine accuracy only within an explicitly measured runtime budget.

## 2. Scale and physical modeling — active multi-scale proof

- [ ] Define what a Scale label means independently of loop order or schedule order.
- [ ] Use the owner-approved magnitude convention: Scale `s` interprets one local coordinate unit as `10^s` metres, with `S+35` coarsest and `S-35` finest. This describes unit interpretation, not the physical extent of every object at that Scale. Keep ordinary calculations in bounded local-unit coordinates; do not convert the simulated world into enormous SI-valued coordinates to connect Scales. Convert only at explicit boundaries that require a physical unit.
- [ ] Research scale-aware dimensional state beyond position: local spatial and temporal units affect velocity, acceleration, angular rates, inertia, and Kernel coefficients; temperature, electric current, magnetic quantities, and other Field values have their own dimensions and magnitude ranges. A cross-scale relation must preserve these meanings, not multiply every value by the spatial ratio.
- [ ] Keep outer application/simulation cadence fixed while allowing content to parameterize each local solver by spatial and temporal context. Distinguish a valid local time-unit reinterpretation from a coarse temporal model that skips unresolved fast processes; the latter needs domain-specific aggregate/effective behavior, not merely a larger `dt`.
- [ ] Keep logical/model fidelity separate from coordinate and quantity units. Observer distance, projected size, causal relevance, and interaction accessibility may choose which representation/model is demanded without changing the underlying unit interpretation.
- [ ] Preserve the owner-clarified distinction between scale ancestry and generation effort: every scale has an ancestor chain, but an ancestor may use a pass-through generator that contributes no additional detail. A desired middle-scale result does not mean ancestry is absent; the chain can be present without every ancestor doing substantial generation work.
- [x] Establish the owner-selected coarse-to-fine cube rule: moving from a cosmic cube toward S0 yields a bounded local region linked to the larger cube, with room for added detail; it does not represent the whole cosmic extent again. A logical Phenomenon may have multiple scale-local ECS manifestations; `refines` (same/related reality across scale) and `part-of` (distinct Phenomenon membership) remain distinct authored relations. Root is parentless; finer generated descendants retain an ancestry chain, with pass-through ancestors allowed.
- [x] Populate authored fractal geometry through each scale in its selected 36-domain span: Cosmic Fractal has manifestations at S35 through S0; Ordinary Fractal has manifestations at S0 through S-35. The repeated root keeps one logical Phenomenon identity with explicit adjacent-scale `refines` links; each scale has six distinct attached Phenomena linked by `part-of`. No intermediate scale is an empty ancestry-only placeholder in these proofs.
- [x] Keep `All scales` as an observation scope rather than a scale label. `ScaleSelection::{Default, All, Specific}` expresses the view request; `UniverseSnapshot.scales` contains only actual content-defined domains. The POC composes multi-scale observations for the All request and leaves physical/chart alignment to the workbench's display-only atlas.
- [ ] Separate spatial coordinate magnitude and numerical dynamic range from nested scale membership, local resolution, and representation detail.
- [x] Establish the POC's units, coordinate/reference frames, time convention, precision, and valid range before importing physical scenario data.
- [ ] Verify whether the single-scale Solar System can meet its dynamics/field-sampling goals using one Scale domain with AU and `f64`; do not call this multiscale proof.
- [x] Demonstrate one concrete reason the Solar System needs multiple representations: the parent resolves Sun/Earth–Moon barycentre while the child resolves Earth and Moon, and parent-source gravity appears in the child Field as a differential tide.
- [x] Model a concrete parent/detail relation only after a scenario demonstrates its semantics: the nested Earth–Moon scenario has a parent-scale aggregate and child-scale Earth/Moon representations with one shared barycentre and mass.
- [x] Couple related scales without double-counting the aggregate: the parent evolves the aggregate once; the child excludes that aggregate and imports other parent mass procedures into its own Gravity Field as related-scale influences.
- [x] Prepare all scale candidates before the POC publishes one accepted transition. Validate aggregate mass and the child group's mapped barycentre and velocity at the shared canonical epoch.
- [x] Preserve frame acceleration for a parent-relative child domain by sampling the parent Field at the aggregate origin and at its child members, removing bulk acceleration and the members' mass-weighted mean tide while retaining differential external gravity.
- [x] Keep scale membership, coordinate/time units, unit conversion, semantic-time rate, solver substeps, and relation membership as distinct authored values. Runtime observation carries local and canonical epoch/unit/frame context; orbital history begins at the mapped local epoch.
- [x] Reject live edits that would break a declared aggregate/detail relation before publishing them; rebuild dependent child Gravity Field procedures when a parent source changes.
- [ ] Decide which additional Solar System requirements need multiple scales: local resolution, alternative Field representations, precision, or interactions. Keep the decision tied to measured scenario needs.
- [x] Give the Universe an explicit canonical host interval and let each scale advance a distinct authored local-time interval with local solver substeps, while all candidates still publish at one canonical endpoint. `NestedEarthMoon` now integrates two child substeps using exact durations from a nonlinear clock map; its clock starts at 2× and its rate increases 1% per 200 canonical days. Parent Field procedures are interpolated in canonical time at each child substep. This is a deliberately Newtonian coordinate-time experiment, not GR.
- [ ] Extend the POC-authored spacetime chart beyond a nonlinear clock: moving/rotating frames, nonlinear spatial maps, and their full chain-rule terms remain unused. The current scale relation has only a fixed Euclidean orientation basis; no non-Euclidean geometry is connected to the nested runtime.
- [ ] Decide and implement what cross-scale dynamics mean under different local clocks. The current nested proof maps imported source positions and velocities at canonical substep times, but it does not transform accelerations through the complete time-map chain rule or claim that both scales are exact coordinate views of one physical trajectory.
- [x] Prototype a genuinely non-Euclidean spatial Field/Kernel path in the POC. The standalone H³ experiment uses one hyperboloid metric for geodesic sampling, its `sinh^-2` point-mass force, tangent-space kicks, exponential-map drift, and parallel transport; it makes no GR claim and is not installed into the Bevy runtime. The equal-pair circular solution is only linearly stable below `r/L < atanh(1/√3)` for this force law, so keep that domain limit explicit. Details and probe evidence are in the [Living Research Map](USF-Living-Research-Map.md#h3-content-proof-and-stability-result--28-december-2026).
- [ ] Compose non-Euclidean spatial geometry with scale relations and runtime clock mappings. Today H³ is standalone and the nested scale scenario remains Euclidean; neither the workbench nor accepted ECS state can yet observe or manipulate H³ content.
- [ ] Give Field and object visualization a finite, explicit spatial support and view-dependent level-of-detail policy before choosing default sample coverage. A 3D viewport has no natural finite “visible volume”; physical extent/shape, camera projection, and a representation budget must jointly determine what is considered and how densely. Do not equate point samples with complete Field geometry: current workbench `WorldSample<T>` carries positions and values, not cell bounds or connectivity.
- [x] Implement and use a non-affine local time mapping in an actual POC transition. `ScaleSpacetime` maps canonical to local time quadratically, exposes instantaneous rate and rate acceleration, rejects a host interval crossing a non-positive rate, and the nested POC integrates each local substep over its mapped duration. This is authored coordinate-time behavior, not relativistic proper time.
- [ ] Model hierarchy/relationships beyond one root aggregate and one direct child only when another scenario demonstrates their semantics; do not turn an integer range or an octree level into USF scale by naming it so.
- [ ] Preserve the possibility of non-spatial and future scale semantics without forcing those into the first single-scale scenario.

### Cube geometry validation — active content proof

- [x] Add four selectable scenarios: cosmic solid cube, cosmic fractal cube, ordinary solid cube, and ordinary fractal cube.
- [ ] Keep cube geometry non-physical unless content explicitly adds mass or other physical meaning.
- [x] Author box procedures, classification-shaped geometry Semantic State, Phenomena, and scale/containment links as focused Rust content modules.
- [x] Carry a finite parent-chart region through each refinement; use pass-through ancestry rather than bypassing parent scales.
- [x] Let one logical Phenomenon have more than one scale-local manifestation without confusing manifestation entities with distinct Phenomena.
- [x] Render content-described geometry with a reusable workbench provider/representation; do not make a cube-specific renderer or authoritative UI sample grid.
- [x] Keep a generic UI path open for inspecting and editing geometric properties/procedures through content-owned commands; edits must update accepted simulation state and derived layers coherently. Do not build cube-specific controls or a general edit framework without a concrete end-to-end property transition.
- [ ] Evolve geometry editing into content-owned domain integrations. When a geometric property such as volume changes, the relevant authored rule may preserve mass and update density, preserve density and update mass, or enforce another domain constraint. The generic geometry editor must show/request the selected policy without deciding physical meaning in Core or in the renderer.
- [x] Keep the outer host tick cadence fixed; geometry-only scenes may have no evolving state.
- [x] In “All” scale mode, render separate labeled local charts with display-only spacing; clicking a manifestation drills into its authored scale before exposing scale-local edits.
- [ ] Use these scenes to find the smallest useful general geometry/relationship contract. Do not pre-build a world-generation framework or widen Core beyond evidence from the slice.

## 3. Fields and reusable simulation tools

- [x] Keep Field identity separate from representation; define address sampling and typed procedure access as peer operations on one Core `Field` contract, required of every Field implementation.
- [x] Keep Core neutral about how authored procedures are evaluated, combined, indexed, stored, or accelerated; those meanings and implementations belong to content and its execution machinery.
- [x] Make the current POC's root baselines and spherical Mass/Gravity procedures visible through each Field's unified procedure access; state which typed procedures the Classifier and Gravity Kernel accept.
- [x] Record that current spherical Mass procedures are accepted state synchronized with Semantic State and Phenomenon state, and that Gravity procedures are derived from them; explicit removal retracts the linked accepted representations.
- [x] Keep a related-scale Gravity influence in the receiving Gravity Field's procedure set, identify its source scale, and derive its position/radius in the receiving frame. It is not inserted into the local Mass Field or materialized as a local Phenomenon.
- [ ] Define temporary, unbacked runtime Field inputs and their lifetime only when a POC scenario needs them; the current POC has no such runtime input.
- [ ] Keep analytical/procedural evaluation authoritative. Any dense grid, octree, quadtree, or cache is a derived acceleration/representation choice, not a baked-in sampling grid or a second source of truth.
- [ ] Keep reusable spatial acceleration, numerical, and procedural utilities in the Spacetime Engine/tooling layer when that repository is available; avoid expanding USF Core with one POC's Barnes–Hut implementation.
- [ ] Preserve the difference among absent, zero, invalid, and unavailable samples in concrete Field contracts.
- [ ] Use the Solar System scenario to measure whether current spatial acceleration and per-target gravity work are enough before designing broader source-discovery contracts.

## 4. Mechanisms, relationships, and authority

- [ ] Keep Classifier process/working memory distinct from accepted classification-shaped Semantic State.
- [x] Keep orbital transition diagnostics and trajectory provenance with the POC coordinator rather than in the accepted orbital Semantic-State definition.
- [x] Keep POC solver/coordinator modules crate-private; expose the mathematical values needed to author accepted orbital Semantic State through the POC content module.
- [ ] Keep Classifier, Kernel, Field, Phenomenon, and Semantic-State types content-authored and inspectable as focused Rust units; avoid implying that a name/descriptor is executable behavior.
- [ ] State how mechanisms obtain relevant participants, form typed candidate changes, and indicate applicability without making every mechanism globally authoritative.
- [ ] Keep one authored POC composition responsible for resolving and publishing a coherent accepted transition; do not imply Core can guarantee domain coherence for arbitrary content.
- [ ] Clarify stable identity and explicit relations for Field procedures, classifications, Phenomena, and cross-layer influences. Do not require all relations to be encoded as one universal entity.
- [ ] Define event/request/response/message roles only when a concrete POC interaction requires them; make initiating or influencing a change distinct from authority to accept it.
- [ ] Keep the current Bevy/USF ECS substrate public-facing as agreed, while the domain meaning and authoring responsibility remain in POC content.

## 5. Core boundaries and integration

- [ ] Keep `usf-core` independent of ECS/Bevy and focused on stable identity, the unified Field sampling/procedure contract, mechanism/value contracts, lifecycle, and necessary backend-neutral exchange.
- [ ] Keep typed POC content, gravitational laws, orbital classification policy, scenario data, and cross-layer transition decisions out of Core.
- [ ] Promote a new Core contract only when a concrete content scenario needs it and the contract clarifies a behavior/invariant used beyond one POC implementation.
- [ ] Keep Bevy ECS/App scheduling and hosting in the USF ECS/App substrate; do not confuse the host runtime with the Universe's domain definition.
- [x] Give the POC ECS integration separate named modules for composition installation, schedule/tick orchestration, read-only ECS projection, POC transition resources, and accepted publication. Keep preflight and all accepted writes under one publication authority.
- [ ] Keep workbench runtime observations and commands downstream of Core and the POC; it may request supported state changes but cannot rebuild authoritative Fields or invent simulation semantics.

## 6. Workbench and review quality

- [x] Keep scenario browsing/loading/reset separate from scenario definition and simulation transition ownership.
- [x] Make the nested Earth–Moon proof the runtime workbench's initial scenario and let that scenario request its child scale as the initial observation. Fit the viewport to the selected scale; show the active scale in the viewport HUD and compare parent, local units, epochs, and mapped clock rates on the Scales page. This does not change host update frequency.
- [ ] Display the same accepted named Phenomena, Semantic State, Field observations, and trajectories that the POC publishes.
- [ ] Keep representation controls reusable and data-driven, but do not let viewport sampling create the underlying Field data.
- [ ] Audit workbench features after the POC observation/command contracts stabilize; remove redundant adapters and bespoke duplicate panels rather than expanding the layer stack.
- [ ] For each substantial slice, review ownership, authority, line count, and source paths—not just whether it compiles or draws a picture.

## Current acceptance order

1. Finish tracing the explicit cross-layer create/edit/classify/revise/invalidate/remove/reset contract in the POC, including the scoped preallocated identity used by Field-originating procedures.
2. Use interactive workbench inspection of `NestedEarthMoon`: verify the child-scale camera framing, parent/child clock display, scale switching, and that Run/Step still use the unchanged host cadence. Then inspect the named Solar System scenario and its reset flow.
3. Confirm the measured sub-millisecond per-tick baseline on intended hardware, then set Solar System conservation/reference-error criteria and expand the pinned endpoint comparison beyond Saturn/Mimas. The fixed-step probe shows that current settings are not converged for close-moon geometry despite tiny conserved-quantity drift; exact-source refinement confirms material time-step sensitivity, while default-tree and exact-source states match bit-for-bit at `dt = 0.01` over 365 days. Evaluate any finer-step policy within the runtime budget before judging whether single-Scale AU/f64 semantics remain adequate.
4. Revisit multi-body orbital classification against the concrete 36-body scenario while preserving raw N-body trajectories as physical truth.
5. Continue the broader USF Changeset validation stages (including independent interaction and real multiscale representation) only after the preceding evidence exposes what they actually require.
