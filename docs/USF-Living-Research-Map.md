# Spacetime Engine / USF — Living Research Map

Checkpoint 10 research inventory · living implementation addenda through 30 December 2026

## Reusable math and geometry ownership — 30 December 2026

The POC now has the start of a small math framework at `usf-poc/src/math/`:
`vector.rs` owns shared `Vec2`/`Vec3` values and operations, while `geometry/`
owns reusable spatial primitives and algorithms, separated into basis, bounds,
plane/frustum, mesh, shapes, and cube-surface modules. Geometry includes typed
planes/frusta, bounds, oriented regions, cuboids, spheres, triangle mesh data,
and cube-surface subdivision. `Basis3` now owns local/target vector mapping,
inverse mapping, and rotation validation, and the scale-frame relation uses
those same operations. Cube and Sphere content files express shape data
through these values. Box Field sampling delegates its containment query to a
geometric cuboid; Cube mesh construction no longer comes from the Box Field.
The spherical Mass Field uses the Sphere geometry content for its existing
containment calculation without changing mass procedure state or the
uniform-sphere law. Bounds now provide point aggregation, a shared
center/half-extent constructor, center/extent access, overlap, intersection,
and union operations; planes and frusta query AABBs and spheres using their
support against each boundary plane. POC observation projections now use the
same bounds code for mesh and sphere groups, rather than maintaining separate
min/max loops. This keeps the geometry math reusable and independent of the
workbench renderer.

The H³ geometry source now contains manifold points/tangents and geometric
operations only. Its point-mass gravity equation moved into the H³ Gravity
Field, and its mass-bearing participant state moved into
`HyperbolicPointMass.phenomenon.rs`. This is a useful boundary check for the
framework: the same H³ geometry can support other authored laws without
inheriting gravity or mass as geometric assumptions. The H³ proof remains a
standalone POC experiment rather than a normal hosted `PocScenario`.

Frustum coefficients arrive as a backend-neutral Core view-demand exchange;
the cube runtime converts them at the geometry boundary to `Frustum3`.
Geometric intersection code consumes that typed math value rather than raw
four-number arrays. Common dot/cross operations in orbit classification and
scale-frame relations now use the same `Vec3` implementation. The math module
remains POC-local for now: current consumers are POC content and runtime, with
no independently useful package boundary yet. This is a framework surface
that can grow from recurring content needs, not a promise to model all
mathematics in advance.

This also clarifies dependency direction: pure math needs no Core import, but a
math/geometry library may depend on `usf-core` to provide reusable Field
implementations or adapters. Core does not depend back on a chosen math
library, and this pass adds no standalone package before more consumers exist.

### Spatial values and authored capabilities — 30 December 2026

The POC now uses its math distinction at the simulation boundary: `Point3` is
the address/location type for Mass and Gravity Fields and for spherical mass
procedures and accepted SphericalMass state; `Vec3` remains the velocity,
displacement, and acceleration type. Orbital barycenters are points too. The
spatial index still uses vectors internally for its tree centers and weighted
moments, converting from points explicitly at that algorithm boundary. This
keeps an address from silently behaving as a direction while retaining the
existing local-coordinate calculations.

Reusable ECS pieces are ordinary authored code units under
`usf-content/capabilities/`: `Position`, `Velocity`, `SphericalExtent`, and
`AverageDensity` are independent components, and PointMass composes them in its
manifestation. They do not become properties intrinsically owned by the
Phenomenon marker. Likewise, `Mesh` remains a reusable component while
`MeshPartition` remains a data/capability contract implemented by Cube
geometry. Math values and algorithms stay under `src/math/`; the capability
files supply USF content meaning and ECS composition. No dynamic loader or
runtime plugin registry is involved.

This does not settle spatial-chart ownership. `Point3` deliberately carries no
chart ID. PointMass state is interpreted in the POC scale-domain chart, while
Cube realizations carry explicit `SpatialChartId` values. Scale identity and
chart identity are not the same concept, and a general relation between them
remains open; do not smuggle a chart identifier into a generic Position
component or make Core depend on POC chart policy. Physical extent is also
still domain-owned: the reusable component is a sphere radius, while general
shape and partition algorithms live in geometry math and authored shape
capabilities.

Cube surface tiling is a source-owned pure geometry algorithm with an explicit
tile-count input. The POC runtime still owns ViewDemand, frustum selection,
chart IDs, and residency publication; the workbench still owns projection and
drawing. The current Cube shape data retains per-axis extents,
so this pass does not redefine or enforce the distinction between an exact
cube and a general cuboid. It also does not establish curved-surface
partitioning for Sphere, generic manifold composition, or crack-free nested
rendering. Locked workspace compilation passes; no tests were added or run.

## Typed Field capability versus runtime inspection exchange — 30 December 2026

The Core `Field` contract permits a content-defined address type and backing
procedure type; these are peers of `sample(address)` on one Field. The runtime
workbench exchange currently accepts sampled addresses as `&[f64]` and projects
procedures as `FieldProcedureSnapshot { id, value }` inside a flat vector. Those
DTOs are practical for the current GUI, but cannot express every typed address
or an arbitrary compositional procedure representation. This is a boundary
between executable Field access and inspection data, not evidence that the
underlying Field is stored as a flat list. The checklist now records the open
question: keep the current DTOs intentionally limited, or add content-owned
inspection projections for richer Fields without narrowing the Core contract.
No API or behavior changed in this audit.

## Provider request surface cleanup — 30 December 2026

The provider registry had an unused `provide` wrapper that supplied no camera
or runtime state; every in-repository caller used the camera-aware API. The
provider configuration module also offered a generic `default_request` for all
provider IDs, while its only callers asked for the two Phenomenon providers
and each other source already had its own choice function. Those wrappers and
the unreachable branches are removed; the two Phenomenon choice functions now
construct their request variants directly. Internal UI behavior is unchanged,
and the redundant public helper surface is gone. Static formatting and the
locked workspace compile pass; no tests were added or run. The separate
selection/context authority question remains open and was not changed.

## Composite zoom can reach the next finer chart — source correction, 30 December 2026

The one-level view service previously stopped when the active chart equaled the
displayed scale floor. Composite zoom needs the mapping to the next finer chart
before it can enter that chart, so starting at S+35 left no S+34 mapping to
follow. The POC now keeps one adjacent finer aperture/mapping ready below the
displayed floor. It still services one level at a time, retains the active
ancestor chain, and writes only the presentation-residency resource; no
simulation schedule or tick cadence changes.
Below-floor patch geometry stays out of the observed render geometry until
the user enters its scale; only its chart/mapping metadata is available to
the navigation step.

The viewport preserves excess composite wheel movement when one frame's
snapshot does not yet contain the next mapping. It retries against the next
observed frame after view servicing, and discards only movement at a declared
scale boundary. Camera-distance zoom still responds only to the actual wheel
event.

This removes a source-level first-step dead end, not the acceptance gate. The
full S+35→S-35 round trip, fine-scale geometry continuity, hidden ancestor
geometry behavior in specific-scale views, and nested rendering remain to be
confirmed interactively. Directly selecting a distant unresident scale is not
implemented by this adjacent-navigation path. Workspace compilation passes;
no tests were added or run.

## Content/runtime boundary cleanup (30 December 2026)

The POC's gravity-scale authoring bucket now lives in `usf-content/Gravity.content.rs`, separate from the Universe composition definition. The Cube scenario composes its own `PocUniverseDefinition` from its authored scenario module; the scenario catalog only selects it. The runtime chart record is derived from accepted geometry, so it lives in runtime integration as `RuntimeCubeChart`, not in the authored geometry inventory as a definition. Transition construction now receives the specific scale-content bucket and its already-validated local epoch, not the whole Universe definition. Semantic State to Mass Field procedure projection has one named POC content mapping; this documents the existing synchronization path and does not settle more general Field/Semantic-State lifecycle or authority.

These are ownership and duplication corrections only. They do not prove generic mechanism composition, independent gravity evolution, or the end-to-end cube traversal gate. Workspace compilation is the validation bar for this slice; no test suite expansion is intended.

The concrete `RuntimeAccess` implementation is now a child module of `PocUniverseState` at `runtime/poc_universe_state/access.rs`. This puts the implementation that exchanges observations, Field samples, and commands beside the private state it operates on, without adding forwarding methods to the host or exposing its `App`/World. The POC and authored content use the `usf_app`/`usf_ecs` surfaces; the current `usf-poc` manifest has no direct `bevy_*` dependency. The 26 December note below records an earlier integration stage and should be read as historical evidence, not the current dependency boundary.

Follow-up cleanup keeps three related boundaries explicit. The authored Cube partition Kernel returns the complete deterministic set of geometric candidates; frustum intersection now lives in the runtime residency service that consumes `ViewDemand`. Kepler spectator forcing and perturbation diagnostics now consume accepted Mass Field procedures instead of rebuilding a new source Field from PointMass projections. The unintegrated H³ pair experiment remains available inside the crate as research code, but is no longer exported as a public POC scenario. Authored content references the POC's public `crate::Vec3` surface rather than reaching through the private engine `crate::math` module. These changes do not resolve the presentation-Kernel classification, general Field/Phenomenon identity policy, or integration of non-Euclidean content into the POC runtime.

One remaining module-direction smell is visible in geometry installation: `ecs_integration/install.rs` calls a re-exported module through `runtime.rs`, which reaches back into the nested `PocUniverseState::cube_runtime` module to write ECS resources and entities. The code is small, but the path crosses ownership boundaries twice. A real cleanup should give initial geometry materialization one clear owner while preserving the geometry runtime's private topology and realization preparation; replacing the re-export with another forwarding function would not solve it. This is now tracked in the POC checklist rather than changed speculatively.

A Core contract review found that `ViewDemand::is_valid` checks finite plane coefficients and nonzero normals only; it does not prove a bounded, inward-facing frustum. The API docs now state that limit rather than implying geometric validation, and the normal check accepts every finite nonzero component including subnormal values. `SpatialChartMappingSnapshot` has optional region and basis data; absence means the mapping does not supply that information, never an identity transform. The Field trait exposes sampling and typed procedures as peer access paths, while their correspondence, approximation, and update timing remain content-defined. These are contract clarifications, not stronger geometric runtime validation.

## Active branch acceptance correction — one cosmic cube, S+35 through S-35 (30 December 2026)

The owner clarified that the current branch's multiscale coherence gate is not a broad collection of scenarios. It is one static, non-fractal geometric cube authored at S+35, then navigated by semantic zoom through bounded local charts to S-35. The finer views must reveal linked regions of the same represented geometry, with real partitioning and nested stencil/depth apertures; merely declaring scale charts or repeating copies does not pass. Every intermediate scale must be connected, and a pass-through generation step is acceptable where that scale adds no detail. Keep host tick cadence unchanged; gravity, orbits and fractal repetition are not prerequisites for this proof.

View frustum/anchor demand is information supplied to content-owned refinement policy. It must not itself define geometry or silently let request/service order determine canonical world membership. This does not forbid demand-driven realization; it requires the domain mechanism to own the decision and the same accepted content/demand to produce a coherent result. The concrete acceptance checklist is in [`docs/usf-todo.md`](usf-todo.md#active-acceptance-gate--one-cosmic-cube-across-the-full-scale-range).

## Composition installation now covers the authored geometry bucket — implementation update (30 December 2026)

`UniverseComposition::install` for the POC previously installed gravity only;
`PocUniverseState::create_runtime` then performed a separate geometry install.
That meant a direct composition install could produce a valid but incomplete
geometry-only World. Geometry installation now receives the same `WorldMut`
and runs inside the POC composition installer; runtime construction no longer
has a second install path. This fixes scope, not full transactional
preparation: gravity state is prepared before ECS writes, while geometry
classification and Box Field construction still happen inline during
publication. The current Box classifier is infallible and authored procedures
are validated, so no partial-running-App path is observed. A future fallible
bucket must be prepared before publication rather than extending this inline
installer. Targeted `cargo check -p usf-poc -p usf-runtime-workbench-ui` passed;
no tests were added or run.

## All-scales observation has one metadata owner — implementation update (30 December 2026)

The All-scales path used to call the complete gravity snapshot builder once per
gravity scale, which rebuilt Universe-wide scale labels and clock contexts
every time, then discarded those duplicate metadata fields while merging
content. Gravity now appends domain collections into the one base snapshot
already owned by POC observation. This makes shared metadata construction
linear in declared scales instead of repeated for every gravity scale. It
removes duplicated snapshot assembly and that avoidable metadata work; no
wall-time claim is made for total observation or interactive frame latency.
Targeted compilation passed, no tests were added or run, and the full
interactive cube acceptance remains unverified.

The runnable app now opens the Cosmic Cube scenario at its authored S+35
default, so the acceptance object is visible at launch rather than hidden
behind scenario selection. This is a reviewability correction only; no GUI
surface was available for visual traversal during this pass.

## Repeated cube view demand is a no-op — implementation update (30 December 2026)

`service_view` is called from the runtime workbench's view path, and the same
frustum can be submitted on many paused redraws. It now remembers the last
validated `ViewDemand` inside view-only residency and skips exact repeats
after confirming the accepted root procedure still exists. When demand does
change, it keeps only patches in the active chart's retained ancestry and
preserves IDs by stable patch address; it no longer clones the entire prior
residency resource. Content edit, materialization, and removal paths clear the
residency, invalidating that demand key. This removes repeated identical view
work but is not a simulation cache or a measured frame-time claim. Targeted
compilation passed; interactive workload measurement remains open.

## Cube-chart navigation preserves the complete camera frame — source correction (30 December 2026)

Reviewing the affine map from face patches into their parent chart exposed a
camera-state mismatch: chart navigation mapped position and forward direction,
but `ViewState` represented orientation with yaw and pitch only. A rotated face
chart can also rotate the observer's up direction, so the prior representation
could not guarantee continuous orientation through entry and reverse mapping.
`ViewState` now retains roll, `apply_view_transform` reconstructs it from the
mapped up direction, and subject-specific camera preferences preserve it.
The cube face basis is documented as right-handed. This is a geometric
correctness change, not a performance change. Compilation and runtime/GUI
round-trip evidence are still required before considering pose continuity
verified.

## Implementation update — explicit scenario ownership (28 December 2026)

The two-mass startup is now authored in its own `TwoMassDemo.scenario.rs`
module beside `SolarSystem.scenario.rs`. Scenario-local names and initial IDs
live with that scenario. `PocUniverseDefinition` no longer supplies an implicit
default scene or a two-mass-specific constructor, and its unused partial
construction/mutation helpers were removed; each scenario builds the complete
typed `PocContent` and passes it through the same validation path. The
`UniverseComposition` implementation moved into `ecs_integration/install.rs`,
so the authored Universe file does not itself implement its Bevy/USF ECS
installation boundary. This makes ownership clearer without introducing a
scenario registry beyond the typed `PocScenario` catalog.

The current scale constant is named `POC_SCALE`, because the one declared
scale covers the whole POC composition rather than the Mass Field alone. This
is a naming correction; the POC still declares exactly its existing scale.

## Runtime budget evidence — 36-body single-scale POC (28 December 2026)

The owner set a hard direction that the full single-scale gravity/Field path
should stay comfortably below 1 ms per tick. The first optimized headless
measurement of the public POC `step()` path covered 20,000 Solar System ticks
after 100 warm-up ticks, grouped into 200 batches of 100. On an Intel Core
i3-9100F at 3.60 GHz with Rust `1.103.0-nightly`, mean tick time was 153.9 µs;
the median, p95, and slowest batch means were 153.0, 161.5, and 168.4 µs. This
path includes schedule execution, Field/Kernel preparation, accepted
publication, and bounded trajectory-history recording; it excludes workbench
observation and rendering. The first local result clears 1 ms by about 5.9x,
but batch means are not per-tick tail latency or a cross-machine guarantee.
Reconfirm on intended hardware/workload before treating the target as generally
met. This separates per-tick runtime from the longer offline numerical
convergence probes, which execute many ticks only to compare accumulated error.
Detailed boundary and evidence: [`usf-solar-system-scenario.md`](usf-solar-system-scenario.md).

The same 20,000-transition Release protocol was rerun after small-source exact
pair evaluation: `47.6 µs/tick` mean, `47.3 µs` median batch mean, `50.5 µs`
p95 batch mean, and `53.0 µs` slowest batch mean, versus the earlier `153.9
µs/tick` baseline. This is a local result only; intended-hardware and accuracy
checks remain open. The detailed scenario note records both the tick and
paused-observation evidence.

The paused-workbench diagnosis is a separate budget. A headless diagnostic of
the current 36-body state measured 1.10 ms initial observation and 2.46 ms
observation after 520 steps in Release; the earlier default Debug build
measured 31.42 ms and 35.77 ms. With only `usf-poc` optimized in the
development profile, the corresponding values are 1.21 ms and 2.65 ms. The
initial snapshot includes 64 forecast transitions: temporarily removing those
transitions reduced an earlier Release observation to 0.10 ms, identifying them
as the dominant cost; the forecast was restored. The current forecast still
performs all 64 transitions. POC transition staging avoids rebuilding identity
maps when the Phenomenon sequence is unchanged, and the workbench uses a batch
Field sampling contract so one ECS Field lookup serves all requested sample
addresses. On this host, 125 Release samples fell from 0.134 ms to 0.055 ms for
gravity and from 0.093 ms to 0.010 ms for mass. These measurements do not include
egui layout/tessellation or GPU presentation; full GUI FPS remains unmeasured.
Details and per-field timings:
[`usf-solar-system-scenario.md`](usf-solar-system-scenario.md).

The original integration diagnostics also include one pinned external endpoint
check: at JDTDB
2461771.5, the POC Saturn position residual is `2.729315e-8 AU`; the
Saturn-relative Mimas position and velocity residuals are `2.483002e-3 AU` and
`1.651449e-2 AU/day` at `dt = 0.01` day, versus `7.909954e-4 AU` and
`5.343654e-3 AU/day` at `dt = 0.005`. The step reduction lowers both residuals
about 3.1x, but the result mixes integration error with omitted model physics
and covers one endpoint/pair only. It is not an accuracy threshold. Exact
reference vectors, query settings, and limits are in the linked scenario note.

A cumulative research inventory, not an approved architecture or exhaustive historical review. IDs are stable references; formulations and inferred dependencies remain provisional. Research discovers foundational premises rather than presupposing them. Recover historical work, explore alternatives and contradictions, derive nested requirements, and consolidate periodically. Discuss conceptual mechanisms only insofar as they clarify requirements or feasibility; avoid code-level implementation.

## Discussion checkpoint — cross-layer creation and inference (28 December 2026)

A concrete POC-level design and current implementation direction are recorded in [USF Cross-Layer Transition and Authoring Design](superpowers/specs/2026-12-28-usf-cross-layer-transition-authoring.md). The owner has directed implementation. The document remains POC-specific evidence and does not promote its choices into Core contracts.

The current `Field → Semantic State → Phenomenon` path is one POC bootstrap, not the universal object model. A simulation change may begin at any of the three layers. When content explicitly creates a richer thing—such as a named spherical mass—the authored change may establish the corresponding Phenomenon state, Semantic State, and Field state together. The POC's authored composition is responsible for preparing and accepting those related changes coherently.

Keep explicit creation distinct from inference:

- A Phenomenon-originating change can request corresponding Semantic-State and Field changes.
- A Semantic-State-originating change can request a Phenomenon manifestation and Field grounding. The authored mechanisms may accept and sustain it, revise it, or let it decay if the cross-layer feedback does not support it.
- A Field-originating change may be classified and materialized when its evidence supports those interpretations. Field values alone cannot be expected to reconstruct additional higher-layer facts such as a canonical identity or a human name. Such facts require explicit authored information or a content-defined deterministic source.
- An explicitly authored, richer creation can initialize all affected layers together; this does not imply that every inferred transition can reconstruct that same information in reverse.

This is not yet a complete direction or lifecycle contract. “Higher” and “lower” describe the author's proposed layer order, not an execution schedule. Content-authored mechanisms remain responsible for inference, feedback, decay, and the correctness of their domain. The USF should provide mechanisms and guardrails for coordinating their accepted changes; it should not promise universal cross-domain coherence by itself. Classifier process/working memory, accepted Semantic State, and Phenomenon materialization remain distinct concerns even when one POC transition integrates them.

Do not conflate an expected semantic result with a failed simulation operation. A content-authored classifier may conclude that a state is no longer supported; the composed transition can then accept its decay/removal and any corresponding Phenomenon/Field changes. By contrast, inability to compute or validate a transition that the running content requires is a technical failure and must not silently publish a partial state. Leslie's established POC requirement is to panic the application when required simulation work cannot be performed. The current POC now makes this distinction locally: losing orbital classification is a valid fallback to `GravitationalTrajectory`, explicit Phenomenon removal retracts its linked mass procedure and spherical-mass Semantic State, while invalid required mass/evolution work is rejected or fatal and never partially published. This is not a general Core contract.

Current repository evidence exposes both progress and remaining gaps. The default two-mass scene uses POC-authored `SphericalMassCreation` records: each supplies Phenomenon name metadata and the associated mass procedure, from which the POC classifier establishes accepted `SphericalMass` Semantic State. Runtime layers remain separate, and the same logical ID connects the values. The `Mass Field` contains procedures, not Phenomena or names. The POC also permits Field-originating procedures without a rich creation record. Its current policy allocates their logical `PhenomenonId` before an entity exists, so classification and a later materialization can refer to the same intended object. That is a scoped POC choice; distinct contribution identity and general one-to-many relations remain open if a scenario needs independent lifetimes or multiple manifestations. The complete current information-preservation table is recorded in [`usf-poc/INVARIANTS.md`](../crates/usf-poc/INVARIANTS.md): sampling cannot recover a procedure's identity or name, and a field-originating procedure receives only a generic display fallback if the author supplied no name. Runtime snapshots read authored names from materialized Phenomenon state instead of guessing names from IDs. Runtime removal no longer protects the initial pair: the definition restores those objects only when the scenario is reset. The POC's orbital classifier remains a separate specific case and currently recognizes only a two-body pair; a multi-body scenario can use N-body gravity while reporting trajectory mode rather than recognized orbits for the whole collection.

The POC's Bevy/USF ECS integration is explicitly named at `crates/usf-poc/src/ecs_integration/`. `install.rs` materializes the authored composition and implements its ECS composition contract, `schedule.rs` registers and orchestrates a tick, `observe.rs` projects accepted ECS state read-only, `publish.rs` owns preflight plus the accepted write sequence, and `resources.rs` owns the POC transition resource wrapper. `mod.rs` is a small internal facade. This does not move gravity's domain meaning into the integration: Mass/Gravity Fields, the classifier, kernel, and orbital Semantic State remain POC content and supporting algorithms. A separate 1,000-transition headless probe found exact position, velocity, radius, and density agreement among all 36 accepted mass Semantic States, Field procedures, and exposed PointMass values. This supports the current POC contract only.

Orbital diagnostics now distinguish a measured zero perturbation ratio from a ratio that was never evaluated. The exact isolated two-body scene reports `0.000e0`; the 36-body Solar System reports “perturbation ratio not evaluated” because the current classifier does not select a pair from a many-body source set. This fixes an observation error without changing the model-selection rule. The broader gap remains: the POC currently has one Universe-wide orbital classification and cannot represent multiple osculating pair descriptions. JPL's terminology supports keeping these questions separate: osculating elements describe an epoch-specific two-body conic, while the actual perturbed state is propagated as an N-body trajectory ([JPL orbit guide](https://ssd.jpl.nasa.gov/orbits_doc.html), [JPL FAQ](https://ssd.jpl.nasa.gov/faq.html)). Any future multi-body orbital-semantic design must say whether its accepted state means instantaneous osculating geometry, a persistence-qualified approximate relation, or eligibility for exclusive two-body evolution; these are not interchangeable. The POC currently implements the last of those for one isolated pair.

Accepted orbital classification definitions now live separately from orbital coordinator diagnostics and trajectory provenance. The accepted Semantic State file contains its classification value, pair/Universe subject, definition, and typed instance; process diagnostics and simulation-time/segment bookkeeping are POC coordinator state. This is a source-ownership correction, not a new general lifecycle rule.

The POC's internal orbital solver/coordinator tree is no longer a public crate module. `Vec3`, `OrbitPair`, and `OrbitalElements` remain reachable through the POC API paths used by authored content, while solver steps and transition coordination remain implementation details. This is repository-local API hygiene, not a promise to hide Bevy or a new general module convention.

Scenario authoring is now a POC-owned typed Rust catalog. `PocScenario` selects the two-mass or Solar System `PocUniverseDefinition`; the runtime workbench receives only generic labels and state factories. Loading constructs a fresh validated POC state, clears scenario-local selection, returns to the Universe view, and frames the new content. Reset recreates the currently selected definition. The catalog is content, while the picker and its generic replacement hook remain downstream presentation.

## Solar System as a required POC acceptance scenario — 28 December 2026

The named Solar System now exists as a 36-body POC scenario: the Sun and eight planets, Earth's Moon, selected major moons of Jupiter/Saturn/Uranus/Neptune, Pluto and Charon, four main-belt asteroids, and three outer dwarf planets. Every body is an explicitly named cross-layer creation using a same-epoch Cartesian state vector. The workbench can choose it through a generic scenario picker and reset it; the workbench does not author its body list.

This target pressures several areas at once: named Phenomenon provenance, rich cross-layer creation, scenario reset/loading, stable identity after removals, N-body Gravity Field behavior, trajectory/orbit classification under perturbation, and the mathematical meaning of Scale. The initial states are no longer circularized guesses: the repository pins geometric Cartesian vectors at JDTDB 2461406.5 (2027-01-01 00:00 TDB), SSB origin, ICRF/J2000 ecliptic frame, AU and AU/day. JPL target-specific ephemeris sources and physical-value provenance are recorded in [the scenario data note](usf-solar-system-scenario.md). The source set shares one coordinate/time convention and epoch, though its body-specific ephemerides are not a single globally fitted solution. Planet-only GM values are used where moons are separate Phenomena, preventing explicit moon mass from being counted twice.

The data note records the exact [JPL Horizons API query](https://ssd-api.jpl.nasa.gov/doc/horizons.html), per-target source families, physical-value tables, and conversions. For a concrete cross-check, Earth's stored state is `(-0.1705357653663295, 0.9636943708467524, 0.00002578054186196345) AU` and `(-0.01722257979516588, -0.003027159767906205, 0.0000004761077102199979) AU/day`. This is a pinned development snapshot; the application does not fetch ephemerides at launch.

Scale needs a deliberate distinction. This one-scale scenario combines sub-solar radii and separations out to the outer dwarf planets using AU and `f64`, while preserving each spherical mass's physical radius. A headless diagnostic advanced 36,500 POC transitions (365 simulated days), checked projected state values for finiteness, and then removed and reset the scenario. Under the current softened N-body setup, the diagnostic measured relative total-energy change of `4.055221e-10` and relative angular-momentum change of `1.895581e-15`. Energy used the corresponding softened Newtonian pair potential. These are single-run observations, not acceptance thresholds or a reference-ephemeris error bound. The scenario does not demonstrate nested scale hierarchies or locally refined representations, so it remains a scale-design pressure gate rather than multiscale proof.

The existing exact isolated two-body orbital mode/fallback direction remains relevant: N-body trajectories stay the physical truth, while a pair receives orbital Semantic State only while the content classifier's evidence and perturbation policy support that interpretation. A temporary probe of the default two-mass ellipse observed an accepted pair at tick 3 and no discontinuity across 100 steps (largest single-coordinate position change `0.005`, velocity change `0.002499612`). This is one content-specific continuity observation, not a threshold. The current classifier's exact two-body limitation does not yet satisfy the Solar System's multi-body semantic acceptance criteria.

A fixed-step convergence probe advanced the 36-body Solar System for 365 days at `dt = 0.01`, `0.005`, `0.0025`, and `0.00125` day. Relative softened-energy drift fell from `4.06e-10` to `5.62e-12`, and relative angular-momentum change remained around `1e-14`. Yet the maximum pairwise relative-separation disagreement between adjacent refinements was `191.5%`, `62.0%`, and `15.85%`; Saturn/Mimas was the worst pair. This is evidence that conserved quantities alone do not validate local trajectory resolution and that the current settings are not converged for close moons. A 36.5-day exact-source run found `25.79%` Saturn/Mimas relative-separation disagreement between `dt = 0.01` and `0.005` day, establishing material timestep sensitivity over that shorter span. At `dt = 0.01`, the default Barnes–Hut tree and zero-angle exact-source runs produced bit-identical final states over both 36.5 and 365 days. For this scenario and setting, the spatial tree introduces no observed trajectory difference; timestep is the demonstrated issue. These are not reference-ephemeris error bounds or accepted tolerances. Finer-step runtime and independent trajectory comparison remain open. Adaptive or per-domain stepping would still need to preserve coherent accepted Field/Semantic-State/Phenomenon publication. Detailed values are in the [Solar System data note](usf-solar-system-scenario.md).

Spatial acceleration remains an Engine-tool concern, not USF ontology. The current POC octree is local prototype evidence only; the public Spacetime Engine repository has no source tree available in this checkout to receive or validate an extraction. Do not treat its present POC location as the intended long-term ownership boundary.

## Integration experiment — move the POC onto the USF ECS/App surface (28 December 2026)

This feature-branch experiment brings the current USF ECS prototype into this repository and makes the POC use it for its actual execution path. It is evidence about feasibility and boundaries, not an approved final ontology or a claim that the POC now realizes the full USF vision.

The `usf-ecs`, `usf-app`, and `usf-ecs-macros` source snapshot came from the separate USF-ECS-Prototype repository at commit `c6a3012`. This prototype pins Bevy ECS/App `0.20.1`; future substrate work should compare against that source commit and deliberately port improvements instead of maintaining an unexplained fork.

- The Core remains ECS-independent. `usf-ecs`, `usf-app`, and `usf-ecs-macros` are workspace crates; the POC's content uses USF ECS names and no longer directly depends on `bevy_ecs`.
- `PocUniverseDefinition` implements `UniverseComposition`. Its `install` implementation creates the POC's typed Phenomenon, Field, and accepted orbital Semantic-State entities and installs POC transition working state. `PocUniverseState` owns `usf_app::App`; its `step` runs the POC system in the USF `Update` schedule.
- The live PointMass entity carries `Phenomenon<PointMass>` plus independent `Position`, `Velocity`, `SphericalExtent`, and `AverageDensity` components. `PointMassBody` / `PointMassState` remain content-side value records used by the pure POC algorithms and observations; they are reconstructed from the accepted ECS component state at the transition boundary. These records are not the live ECS storage.
- Mass and Gravity are ECS entities carrying typed `FieldRepresentation<R>` components. The accepted orbital classification is an ECS component. POC classifier/evolution working state is a resource, so mechanism memory is distinct from accepted Semantic State.
- One POC-authored exclusive Update system owns the current transition. It reads participants and accepted orbital state, prepares the candidate and dependent Field instances, checks identity and representation targets, then publishes participant properties, Fields, Semantic State, and transition working state. This is POC-local authority and preflight policy; it is not a generic atomic transaction guarantee supplied by Core or ECS.
- The backend-neutral `RuntimeAccess`, command, observation, and definition-description contracts now live in `usf-core`; the runtime workbench UI depends on those contracts, not on Bevy or POC types. The POC still owns its concrete observation and command projection modules and implements the Core exchange. This removes the old `usf-bevy-host` crate, whose App/World role is now supplied by `usf-app` and `usf-ecs`.

The experiment deliberately does **not** close the object-model question. Current initial Mass Field procedures are authored directly in `PocFields`, then classified into accepted SphericalMass Semantic State and materialized as PointMass Phenomena. Each accepted transition rebuilds Field representations from the candidate accepted semantic values. The orbital Semantic State does not mediate all physical evolution. Therefore the wider question of whether Field → Semantic State → Phenomenon is the universal object model remains open. This branch demonstrates that specific field-first path; it does not establish a universal USF rule.

The authored content is still gravity/orbit themed because that is the POC's current validation scenario, not because the POC crate or Universe has a gravity-defined identity. No tests were added or run for this experiment; the invariant worth retaining in documentation is that a POC transition must finish preparation and destination preflight before its first accepted-state write, with one authored transition path publishing all participating state together.

#### Spatial Field addressing follow-up — derive query acceleration from procedures (28 December 2026)

The previous Gravity Field sampler linearly visited every Mass procedure for every address. The velocity-Verlet transition samples that field twice per target, which made a tick's force work all-pairs even when bodies were spatially separated. That is a current implementation cost, not a desired Field contract.

The POC now builds a derived octree from the accepted spherical procedures. The Mass Field uses its spatial bounds to skip cells that cannot contain a sphere at a query position, then checks candidate spheres exactly. The Gravity Field walks nearby cells and evaluates their sphere procedures exactly; a distant internal cell is replaced by its aggregate mass at its center of mass when the Barnes–Hut opening criterion accepts it, following the hierarchical spatial tree approach described by [Barnes and Hut (1986)](https://www.nature.com/articles/324446a0). The procedure values remain the source of truth; the tree is a disposable acceleration structure rebuilt with each prepared Field representation. It is not a visualization grid and does not change Core.

This changes typical force queries from visiting every source per target to visiting a hierarchy plus nearby leaves, while tree construction itself still examines the contribution set. A two-body scene and crowded/degenerate local distributions still perform direct interactions; Barnes–Hut is an approximation whose accuracy depends on the opening angle (currently POC-private `0.5`). This is one credible spatial backend, not a decision that all future Fields must use octrees or that this metric/tolerance is final. No tests were added or run; workspace compilation is the current validation evidence.

#### Field access contract — sampling and procedures are peers (28 December 2026)

Leslie clarified that address sampling and typed access to backing procedures are equally legitimate operations of a Field. They belong together on the same Core `Field` trait, and every Field implementation must provide both. Core does not rank one above the other or prescribe the procedure's internal form, evaluation, combination, storage, or spatial acceleration. Sampling keeps its `Result<Option<Value>, Error>` distinction: a present zero is different from absence, and both differ from failure.

`FieldInstance<R>` forwards both operations while keeping `FieldId` independent of the chosen representation. The ECS `FieldRepresentation<R>` forwards the same complete `Field` contract. POC `MassField` and `GravitationalField` implement both operations directly; the POC-only `MassContributionField` trait is removed. `GravityKernel` consumes typed procedures from a generic Core `Field` input; its use of procedures does not make sampling a lesser or separate Field capability.

This establishes a contract surface, not a universal procedure model. Each POC Field now exposes its complete typed procedure set, including its root baseline: Mass uses `BaselineDensity` and `UniformSphere`; Gravity uses `BaselineAcceleration` and `SphericalMass`. The Mass Classifier recognizes only the finite sphere variant. The Gravity Kernel copies those sphere variants and rejects a nonzero uniform-density baseline because the current model has no finite domain or background-gravity rule. The spatial tree indexes sphere variants without allocating a temporary source list during sampling. The current POC has no temporary, unbacked runtime Field input: accepted Mass procedures stay synchronized with accepted Semantic State and Phenomenon state, while Gravity procedures derive from that Mass procedure set. Lifetimes for future temporary inputs remain open. This current contract supersedes earlier dated entries in this map that described `FieldRead` as a separate trait or ranked procedures above sampling.

#### POC content versus POC engine ownership (28 December 2026)

`usf-content/` is authored content: typed Field, Phenomenon, Semantic-State, Classifier, Kernel, scenario, and Universe-composition modules. The POC engine/host machinery that installs and executes that content lives in the crate's `src/` tree, including ECS integration and scheduling. Universe composition is the assembled content input; it is not the engine itself. This is the boundary to use when interpreting future paths and extracting responsibilities.

## Research reorientation — reconcile the USF vision with the two current prototypes

This checkpoint starts a research and discussion pass, not an implementation plan. The USF-Core/POC repository and USF-ECS prototype now contain substantial working machinery, but their existence does not settle whether the mechanisms express the intended USF ontology. Keep three evidence levels separate: a facility exists in a prototype; a USF-facing meaning has been proposed; that meaning has been agreed and demonstrated by content. Do not promote one level into another.

The supporting evidence, competing models, current source paths, and proposed sequential discussion order are collected in [USF-Vision-Discussion-Research.md](USF-Vision-Discussion-Research.md). That brief is a discussion aid, not a second architecture authority; this map remains the cumulative research inventory.

### Current evidence and boundary tensions

- **Scale:** Core UniverseDefinition requires a definition-owned scale identity type and scale-domain list, without assigning ontology. usf-bevy-host currently supplies SpatialScale(i32), and its traversal both sets ScaleContext and runs ScaleUpdate in a declared order. The POC uses only Scale 0. USF-ECS provides broad schedule composition, but the semantic dialect example does not yet show how a USF scale domain relates to those schedules. Thus the generic Core identity, the host’s spatial interpretation, and scheduling policy are currently distinct in theory but coupled in the host. The old 71-index traversal is gone; that does not resolve what Scale means.
- **Messages, events, and observers:** USF-ECS now wraps buffered messages, triggered events, observers, and lifecycle observation. These are available computational mechanisms. The current POC transition instead gathers inputs, prepares one candidate, and publishes accepted Phenomena, Semantic State, Fields, relations, and classifier/model state through one authored path. No current evidence shows that messages or observers provide USF authority, ordering, atomicity, or semantic causality. Treat them as possible transport/trigger mechanisms until a distinct USF responsibility is demonstrated.
- **Participants and relations:** the proposed changeset treats Fields, Phenomena, and Semantic State as distinct constituents, with Kernels and Classifiers as mechanisms, and allows content-authored relationships across them. Current Core contracts identify and type some values, but do not establish the proposed three-domain entity/hierarchy model or a general relation lifecycle. USF-ECS supplies Bevy-shaped entities, components, and hierarchy facilities plus early semantic wrappers; its sample does not yet prove the POC’s full composition or participant semantics.
- **Content composition:** the POC’s typed PocContent groups keep conceptual inventories readable, but installation and inspectable inventory are separate handwritten paths. USF-ECS’s UniverseComposition is a typed installation mechanism, but the authored example remains a smaller independent scenario. No single current content authoring path yet demonstrates that a focused Rust module can declare the POC’s content and install that exact content without a second, drifting description.
- **Orbit handoff:** current code classifies a post-N-body state and, after persistent evidence, changes the accepted mode so later ticks use Kepler propagation. The classifier does not directly assign new body states at entry; however, replacing numerical evolution with an orbit fitted from observed state can create a discontinuity if the fit does not reproduce the current positions and velocities. Orbital Semantic State also exposes a barycenter-based spatial extent, which can look like an extra central object in a view. Reproduce and measure these separately before naming the cause or choosing a repair.

These facts describe current implementation only. They are not endorsements of a final USF architecture.

### Questions to resolve through research and discussion

1. **Scale:** What is the minimum USF meaning of Scale? Is it an identity/domain in which participants are interpreted, a spatial/temporal regime, an observer resolution, a hierarchy position, an execution context, or several related concepts? Which of these meanings must remain independent? What belongs in Core, a Bevy-facing dialect, and content?
2. **Communication and authority:** Which interactions should be direct typed dependencies, queued requests/messages, occurrence notifications/events, or reactions/observers? For each, who may propose, accept, order, reject, and publish effects? What guarantees are USF semantics rather than Bevy scheduling behavior?
3. **Relationships:** Are relations first-class simulation participants, ECS links, typed values owned by one participant, or a mixture? Which relations merely associate participants, and which establish required influence or authority?
4. **Classification and materialization:** What exactly is the persistent accepted result of a Classifier, how is its validity revised, and under what content-authored rule can it cause a Phenomenon manifestation? Which properties stay with the actor versus appear as independent property/relationship participants?
5. **Content authoring:** What should an author write in the POC’s main content module, and what is derived from that authored composition? In particular, how can inventory, install behavior, stable identities, and mechanism wiring be made to agree without a second hand-maintained catalog or a speculative reflection system?
6. **POC proof:** Which deliberately small, human-chosen scenarios are enough to exercise the indispensable USF responsibilities together? The current gravity/orbit example is evidence, not automatically the final proof. The approximate 2,500-line content target is a review signal for clarity and ownership, not a LOC requirement.

Do not convert this list into an implementation TODO yet. First investigate current source and the living map’s historical premises, then discuss the few decisions that change the architecture. A later checklist should contain only requirements and acceptance evidence that survive that process, and should distinguish immediate consolidation from intentionally deferred ambition.

## Current implementation evidence — 26 December 2026 (not research closure; test outcomes below are historical)

#### One-hundred-twenty-seventh consolidation slice — keep Bevy storage out of POC transition data and expose real Field procedures

`PocTransitionState` is now plain POC state and no longer implements Bevy's `Resource` trait. The POC's `src/bevy_integration.rs` owns the private `PocTransitionResource` wrapper and the Bevy-specific installation/publication operations. The generic `usf-bevy-host` still owns the App, World, and schedule; the POC integration still uses ECS directly where the transition must gather and publish typed participants. This is a narrow boundary improvement, not evidence that a fully opaque Bevy component/resource API is achievable or desirable. `usf-poc` already depends directly on `bevy_ecs`; authored content modules do not import Bevy, while the POC-to-host integration does.

The POC's small `Vec3` value now lives in `src/math.rs`; the `GravityError` enum lives beside `GravityKernel` in `usf-content/kernels/Gravity.kernel.rs`. `Mass.field.rs` now owns a separate `MassFieldError` instead of importing a gravity error type. This corrects an actual domain dependency without asserting that this POC-local vector type is the final USF math/value layer; that remains an active research question.

Runtime Field-contribution observations now contain the actual accepted `UniformSphereMassProcedure` values from the installed Mass Field—source Phenomenon, center, radius, average density, and derived mass—in addition to the editable source relation. The Fields contribution view renders those values. This observes the procedures the analytical Field uses; it neither manufactures a visualization lattice nor gives the workbench authority over Field construction. The host DTO stays generic by representing the procedure payload through `InspectableValue`.

The runtime projection modules are named by the boundary they serve (`semantic_state_projection.rs` and `trajectory_observation.rs`); they project POC state to host observation values and do not own orbital semantics or authoritative evolution.

This slice does not solve independent ECS components for PointMass properties, dynamic procedure identity/cardinality, generic relationship contracts, or the inventory-versus-installation drift. It provides current runtime evidence for the existing procedure-sharing design and keeps Bevy-specific storage mechanics out of the POC transition type itself. No tests were added or run; the locked offline workspace compilation was rerun.

#### One-hundred-twenty-sixth consolidation slice — separate the hosted ECS runtime from authored Universe State

`usf_bevy_host::Universe` was the Bevy `App`/World/schedule container, while the POC and Core also use Universe for the authored definition and its lifecycle state. The host container is now named `BevyEcsRuntime`; `PocUniverseState` owns a `runtime` field of that type. This makes the runtime machinery explicit at use sites and avoids treating the host container as the content's simulation state. The POC still implements the same Core lifecycle and host interaction contracts; no simulation or authority behavior changed. The `PocUniverseDefinition` now owns `inventory()` for its selected inspection descriptions, while the separate POC Bevy integration remains an explicit installation path that can drift. No tests were added or run; the locked offline workspace check and scoped formatting pass.

#### One-hundred-twenty-fifth consolidation slice — give POC composition and Field contributions honest shapes

The earlier `PocContentUnit` enum/list claimed more than the POC actually did: Kernel and Classifier entries were descriptive, while executable behavior was wired elsewhere. That heterogeneous list is removed. `POC.universe.rs` now groups POC initial values and configuration in a typed `PocContent` structure with separate Phenomena, relations, Kernels, Classifiers, and Semantic-State groups. This follows the user's correction away from a heterogeneous list and keeps the POC deliberately at Scale 0. It is not an executable registry: the selected Universe Definition assembles its inspection inventory, while the host separately installs concrete participants. Compile-time agreement between descriptions and installed behavior remains open.

The relation is now represented as `PocRelations::mass_field_sources`, instead of being presented as a Field value. A selected source Phenomenon is projected into an identified `MassContribution` carrying its stable `source_phenomenon_id` and spherical procedure data. `MassField` samples those contributions; the Gravity Kernel accesses the typed contribution contract and copies those same procedure values into `GravitationalField`. Transition Field preparation and the gravity evolution helper now share one PointMass-to-contribution conversion. This is a concrete procedural path, not a general Field contribution framework. It currently permits one contribution per source Phenomenon, and runtime inspection exposes the source relation rather than the contribution payload or an independent contribution identity. Host commands and UI language now describe inclusion of Field contributions rather than treating Phenomena as “contributors.”

The previous `src/gravity_runtime.rs` resource combined classifier evidence, model choice, source relation state, and coordinated publication. It is now `src/runtime/transition.rs`, with the resource named `PocTransitionState`; the Bevy host still owns its World and schedule. This identifies the state by its actual role and avoids assigning the POC's identity to gravity. The previous checkpoint's claim that `gravity_runtime.rs` was a settled module boundary is superseded.

`GravityKernel` now implements the existing Core `Kernel` contract over `GravityFieldInputs`, producing a typed `FieldInstance<GravitationalField>`. Its inspected `rust_type` names that same kernel type rather than a function-pointer shape. The stateless `MassClassifier` now implements Core `Classifier<PointMassState>` as well, while the orbital classifier remains stateful and keeps persistence evidence in its own object. Their inventory declarations name these actual implementation types. This makes the POC exercise the Core behavior contracts without turning the Mass Classifier's result into accepted Semantic State, and it keeps Kernel evaluation separate from the transition owner's publication authority.

Orbit-element edit preparation now also lives behind `PocTransitionState`. The runtime command parser validates the incoming editable value and target subject, then asks the transition owner for a `PreparedPocTransition`; it no longer reads the coordinator, rebuilds source membership, or assembles that cross-domain candidate itself. Tick, Phenomenon/source edits, and orbit-element edits therefore reach the same POC publication preflight through the same candidate type.

The current `PointMassState` still packages radius, density, position, and velocity together. That is implementation evidence, not a resolved ontological decision: the user's requested separation into reusable property/components remains an open and potentially architectural change. No tests were added or run. With Vapor Rust 1.97.0, `cargo check --locked --workspace --offline` succeeds after the composition, contribution, and mechanism-contract changes; no visual acceptance is claimed.

#### One-hundred-twenty-fourth consolidation slice — name the state after its Universe

The POC's Core `UniverseState` implementation was publicly named `GravityState`, even though the concrete content is selected by `PocUniverseDefinition` and gravity is only one part of that content. It is now `PocUniverseState`, exported under that name, and its implementation file is `runtime/poc_universe_state.rs`. Internal command and observation modules use the POC-level name. This removes a misleading gravity identity from the Universe lifecycle boundary; it does not change gravity content, host ownership, or runtime behavior.

The broader module map remains mixed in responsibility: `runtime/` contains POC lifecycle, Bevy installation/publication, workbench-facing commands and projections; `orbit/` contains orbital math as well as policy coordination; and `gravity_runtime.rs` owns the hosted POC transition resource. These are real boundaries with cross-cutting naming, not yet a clean singular ownership tree. This rename is the smallest source-level correction supported by the current pass. Further moves should follow a reviewed responsibility split rather than another path-only reshuffle.

No tests were added or run. The workspace compile check and tracked whitespace checks are rerun after the rename.

#### One-hundred-twenty-third consolidation slice — keep accepted classification distinct from model selection

The current source treats the Orbital Classifier's candidate and persistence evidence as mechanism output. The accepted orbital Semantic State is instead a typed `OrbitalClassification` (`GravitationalTrajectory` or `EllipticPair`) paired with a subject; the selected evolution model is held separately by `OrbitalCoordinator`. This makes classification a persistent semantic result without equating it with the mechanism's working memory or the POC's numerical solver choice. The POC still deliberately maps `EllipticPair` to Kepler evolution and `GravitationalTrajectory` to softened N-body evolution, so those responsibilities are distinguished in representation but coupled by a local policy.

`OrbitalCoordinator::is_coherent_with` checks the candidate classification, subject, and model mapping. The prepared transition path uses that invariant during preparation, and the host publication preflight checks it again before the first ECS write. Physical Phenomena, accepted Semantic State, dependent Field instances, and coordinator state are only published after this complete candidate has passed preflight. This is a concrete POC authority rule, not a Core-wide transaction or authority contract. It does not settle whether classifications generally materialize Phenomena, how multiple classifications coexist, or how independently authored mechanisms communicate and contribute.

The POC's internal Field-preparation helper is now crate-private because its signature includes the POC-local `ActiveModel`; it was accidentally exposed from an otherwise private module. This narrows the source API to the actual host integration boundary without adding another abstraction. The checklist's current Semantic-State evidence has been corrected accordingly; older dated entries that describe the model as Semantic State remain historical and are superseded by this slice.

No tests were added or run. Vapor Rust 1.97.0 `cargo check --locked --workspace --offline` succeeds; no broad formatting pass was run. The workbench was not launched for visual acceptance.

#### One-hundred-twenty-second consolidation slice — keep crate directories flat

Each Cargo package now lives directly under `crates/` in its crate-named directory: `usf-core`, `usf-poc`, `usf-bevy-host`, `usf-runtime-workbench`, and `usf-runtime-workbench-ui`. The singleton `apps/`, `content/`, `integrations/`, and `libs/ui/` wrapper directories implied package families that this prototype does not currently have or expect. Package roles remain clear from their names, manifests, and library/binary entry points. This changes organization only; dependency direction and ownership are unchanged. No tests were added or run. The locked offline workspace check and `git diff --check` pass.

#### One-hundred-fifteenth consolidation slice — keep authored declarations beside content

The gravity POC's inspectable declarations now live beside their corresponding Rust content: PointMass state, Mass and Gravity Fields, the gravity Kernel, mass and orbital Classifiers, and orbital Semantic State each own their description and typed property/dependency data. The POC inventory is reduced to an explicit assembly list of those declarations. No linker-based discovery or duplicate central schema remains. Stateless mass classification and gravity Field evaluation are plain Rust functions; the orbital Classifier remains an object because its persistence evidence is internal, evolving state. This uses Rust for both declarative data and executable behavior while making state ownership visible.

#### One-hundred-sixteenth consolidation slice — make the content pack the actual module API

The POC's authored Rust lives in `crates/usf-poc/usf-content/`, reached through ordinary source-side collection modules. Its top-level unit is `POC.universe.rs` / `PocUniverseDefinition`: the POC definition owns the inventory and composes its content into the generic Bevy host. Gravity remains authored POC content; there is no Gravity-specific `src/bevy` adapter and no Gravity concern in USF Core. The generic host still owns the Bevy app, World, and schedule. Dotted concept files remain regular Rust modules, and compilation alone does not enroll a unit in the POC Universe. All in-repository imports use the nested paths directly; no compatibility re-exports preserve the former flat `usf_poc::*` API. Orbit remains POC content, not a Core concept. Workspace compilation passes with Vapor Rust 1.97.0; no tests were added or run.

This slice clarifies the content authoring surface, but the inventory is still descriptive: it does not itself activate or schedule a concept. The runtime workbench still owns the generated gravity-composition calls and app-side POC adapter. Moving executable composition to an explicitly owned POC/integration boundary remains open, as does whether the Core `Kernel` contract should be used by function-authored Kernels or remain an optional contract for stateful implementations. The Core was not changed. No tests were added; Vapor Rust 1.97.0 compiled `usf-poc` and `usf-runtime-workbench` offline, with no warnings after cleanup.

### Ninety-fourth consolidation slice — keep the POC at Scale 0

The previous app traversal visited labels 35→0 even though the POC only defines Scale 0 content. The runtime now traverses Scale 0 alone. This removes unused scale setup from the executable path and makes the implementation match the intended content scope: one PointMass Phenomenon type, mass and gravity Fields, the gravity Kernel, and the existing classification/semantic experiment, all at one scale. This does not resolve what Scale means in USF or generalize the POC's content definitions. No tests were added or run; verification is compilation and formatting only.

### Ninety-fifth consolidation slice — keep one authored gravity Kernel

The POC had separate `GravityKernel` and `UnsoftenedGravityKernel` types even though both read the same mass Field and produce the same gravity Field. There is now one authored `GravityKernel`; its typed input selects positive softening or exact inverse-square evaluation. The numerical behavior and the orbital coordinator's model choice remain unchanged. The POC inventory now describes one gravity Kernel, matching the deliberately small content surface. No tests were added or run; verification is compilation and formatting only.

### Ninety-sixth consolidation slice — name the one authored source relation

The POC previously stored contributor membership in a `FieldId → PhenomenonId set` map, although its content defines one contributing Field: mass. The POC now stores a `MassFieldContributors` set directly. It still selects source Phenomena by stable identity and remains independently mutable at definition and runtime; an empty set means no mass sources. The runtime adapter checks that contributor commands target the mass Field. This keeps the relation content-specific and leaves a general cross-domain relation contract open in Core. No tests were added or run; verification is compilation and formatting only.

### Ninety-seventh consolidation slice — contract the content back to one Phenomenon type

The production POC now authors PointMass as its only Phenomenon type. Removed AnchoredMass and the second typed collection, cross-type ID collision logic, conversion/edit/create/remove branches, and the standalone heterogeneous example. The Mass Field contributor set still supports multiple PointMass sources; it no longer hides a second source type behind projection and host plumbing. Scale 0 remains the only installed scale. Historical slices below still record the exploratory AnchoredMass work as it happened; the current implementation summary and checklist describe the contracted state. No tests were added or run.

### Ninety-eighth consolidation slice — use one exact-gravity Field constructor

The POC had both `unsoftened_point_mass_gravity_field` and `unsoftened_gravity_field_from_point_masses`, with the first forwarding directly to the second. The forwarding layer is gone; orbit evolution and runtime integration use the same named PointMass Field constructor. This removes a duplicate API path without changing the Kernel, Field, or orbit behavior. No tests were added or run.

Historical implementation snapshot for the ninety-eighth consolidation slice: the POC stored each PointMass Phenomenon's identity, sphere radius, average density, position and velocity in `PointMassState`; the host gives each manifestation a private ECS entity while stable `PhenomenonId` remains logical identity. The public POC host API is generic over Phenomenon state types, though there is no surviving independent external consumer. The scalar Mass Field analytically sums uniform-sphere density at arbitrary 3D positions. `MassFieldSources` selects source Phenomenon IDs, and each selected source is projected into one identified `MassContribution` procedure. The Gravity Kernel reads the Mass Field's typed contribution interface and copies those procedures into the computed vector acceleration Field; it does not reconstruct them from scalar samples. The shared source validity rule rejects invalid sphere inputs. The POC transition owns updates to Phenomena, the relation, dependent Fields, orbital Semantic State and classifier/model state as one candidate publication. All live Phenomena remain evolution targets even when excluded from the Mass Field source relation. No canonical sample grid is allocated. These relationships and transition rules remain POC-specific; Core has no general cross-domain relation or authority contract.

At that historical checkpoint, Core contained storage-independent Field sampling, typed Field identity and representation, Phenomenon identity/state, Semantic-State identity/value, Kernel and Classifier contracts, data-only content-inventory descriptors, and backend-neutral Universe lifecycle contracts. `usf-poc` owned gravity and orbital content and used `usf-bevy-host` for ECS, scheduling, host interaction, and runtime exchange. The eframe module tree lived in `usf-runtime-workbench-ui`; `usf-runtime-workbench` was the application composition root. This ownership summary predates the USF ECS/App integration recorded above and is retained as historical evidence.

The earlier boundary pass preserved the POC and workbench behavior while moving ownership. At that checkpoint, Vapor Rust 1.97.0 passed 51 POC unit tests, 2 separate authored-content integration tests, and 10 Field-contract tests, plus workspace check, formatter check and whitespace check. All automated tests were subsequently removed in commit `911cc5d`; only compilation, formatting, and the surviving example can currently provide execution evidence. Gravity and orbit failures remain typed through candidate preparation and transition-resource storage, and are formatted only at runtime-facing boundaries. The separate entity/relationship ECS example also runs eight ticks and checks relation-selected identities/state plus three computed gravity Field samples against a plain Rust reference each tick. The earlier focused counts for Core, graph tooling, runtime API and workbenches are historical evidence; those packages were not changed in these slices. No UI was manually launched in this headless pass. POC invariant documentation remains in `crates/usf-poc/INVARIANTS.md` as intent/rationale, not live regression coverage. R02.4, R03.6–R03.7, R14.4 and Q24 remain open; the move does not resolve general Field ontology, Phenomenon recognition/materialisation, or the framework/domain split. R24.3 now has narrow host authorability evidence, but remains open for broader independently authored domain behavior.

#### One-hundred-twelfth consolidation slice — superseded ownership experiment

The previous working-tree experiment gave the POC a private `GravityInstance` that owned a Bevy `World` and schedule. Leslie clarified that the gravity-specific runtime should be owned by the Bevy runtime/host, not own that host. This slice is superseded by the following correction; it is retained here only as the audit trail for why the code briefly moved in that direction.


#### One-hundred-thirteenth consolidation slice — host-owned GravityRuntime

The ownership correction is now implemented. `GravityRuntime` is a gravity-specific POC resource; it holds orbital coordination, source membership, settings and prepared-step outcome. `usf-bevy-host::Universe` owns the Bevy `App`/`World` and schedules a system that stages Phenomena, Semantic State and `GravityRuntime` together. The workbench adapter owns the host Universe and adapts commands/observations. After each host update it rebuilds and publishes the Mass and Gravity Field representations from the accepted Phenomena and active model. Runtime edits prepare the gravity transition and Field replacements through POC code, then publish through host APIs. Core remains Bevy-free; POC depends on `bevy_ecs` but does not own the engine lifecycle. `GravityKernel` remains the gravity interaction algorithm; `GravityRuntime` is only the gravity content's runtime state/coordinator, not a universe-wide engine.

This makes the runtime label accurate without making GravityRuntime an owner: the Bevy host owns it as a resource. It advances the changeset's Bevy integration investigation while leaving general authority and multi-Kernel commit contracts unresolved. Workspace/examples compilation passes, and the existing definition/backend comparison reports zero state and Field error for 240 ticks. No tests were added or run. The current tree contains 15,287 Rust lines: runtime workbench source 7,730 (including 1,434 in the runtime POC adapter), POC content 2,704, and Core 342. The total remains well above the user's indicative 5,000-line ceiling; this ownership correction is not a claim that the broader code-volume/refactor goal is complete.

#### One-hundred-fourteenth consolidation slice — require per-definition scale traversal

The 71-scale range is not present in the active implementation; the Gravity POC already uses only Scale 0. However, the runtime `UniverseDefinition` contract did not require a declaration, and the app-side host setup selected traversal independently. The contract now requires each definition to return its ordered integer scale labels. `GravityPoc` declares `[0]`, and definitions without scale-indexed state declare an empty list. The runtime adapter passes that exact declaration into `usf-bevy-host`; it no longer chooses the traversal itself. The host still validates non-empty traversals for a Bevy `Universe`, so a definition that returns no scales is suitable only for backends that do not require scale traversal. This narrows the API change to the runtime definition contract and does not add a Core scale model or restore a generic range. Workspace/examples compilation passes; the existing 240-tick comparison remains the runtime check. No tests were added or run.

Current Rust source is 15,623 lines: runtime UI 5,957; runtime POC adapter 1,339; POC content including its Bevy instance 3,101; Core 342. This work improves ownership and readability but does not reduce total source toward the user's indicative 5,000-line ceiling; the direct POC ECS instance adds code and the larger simplification pass remains active. With Vapor Rust 1.97.0, `cargo check --locked --workspace --examples --offline` passes, and `definition_backend_comparison` reports zero state and Field error through 240 ticks. No tests were added or run. The workbench was not launched for visual review.

## Prior implementation evidence — 20 December 2026 (not research closure)

The 20 December Rust-authored graph experiment adds a shared graph artifact for the gravity POC. The compile-time UI saves POC composition graph instances; the POC build reads that graph and emits ordinary Rust calls. The graph model, catalogue, validation and Rust glue generator now live in `usf-poc`; both the UI and POC build consume that POC API. One `PointMasses` binding is initialized and accessed through generic adapters using the same Rust `FieldKey`. Typed value edges pass Rust values between graph calls, with compilation checking the selected adapters' actual signatures and return shapes. The model rejects missing or duplicate inputs and dependency cycles and orders field initialization before later uses. The editor selects configurations with different typed sockets and now provides a free-position canvas for creating and disconnecting value edges. Stable, named composition graph ports remain in the POC composition model; canvas node IDs and pin indices are transient. Editor-owned positions are keyed by stable node IDs and do not affect composition order or generated Rust. The structured order, field-use annotations, connection list, and diagnostics remain available next to the canvas. These declarations validate binding types and initialization order; adapter Rust code performs actual field access. This is implementation evidence for the direction of R02.4, R14, and R24.3, not closure or proof of a general node model. The design checkpoint and crate review are recorded in `docs/USF-Workbench-Direction.md` and the node graph design spec.

The runtime workbench now displays read-only provenance generated from the same validated graph description used to emit the POC's Rust calls: ordered node IDs, selected configurations, callable paths, connected input ports, and persistent-field bindings. It does not read the graph artifact at runtime or expose a live graph editor. Port types and field access labels come from authored catalogue declarations; generated calls are checked by Rust compilation, and the UI does not claim compiler reflection. The hierarchy selection remains stable when its phenomenon has no point-mass value at the selected scale. Fields, Phenomena, and Definition / Kernels pages have independent vertical scrolling in source, though scrolling was not visually checked in this headless environment. These are POC/workbench observations only; no `usf-core` API or runtime contract was added.

### Ninety-third consolidation slice — make definition inventory ownership literal

The runtime workbench previously owned both the inventory record types and the concrete gravity inventory builder. That let the app appear to define what the POC contained, while reconstructing type IDs and property schema from POC constants. The data-only descriptor vocabulary now lives in `usf-core`; the concrete gravity inventory builder lives with `GravityDefinition` in `usf-poc`; the runtime app only exposes the resulting inventory through its app protocol. Orbital Semantic State property IDs, its diagnostic type label, and the active-model DTO key now live beside the POC value and are shared by inventory, runtime projection, and diagnostics.

The inventory is explicitly schema-level and invariant across `GravityDefinition` instances. It does not enumerate initial values or Field-to-Phenomenon membership. Removing the previously unused definition parameter makes that limitation visible in the API instead of implying a dependency that did not exist. Core descriptor strings still do not provide Rust reflection, validate dependency IDs, or prove that implementation behavior matches descriptions; reducing those remaining metadata assumptions is future work, not an outcome of this move. This advances checklist 1.1 and 9.9 while retaining the broader integration gaps in 1.F5 and 9.9. No tests were added or run. Verification for this slice is scoped formatting, workspace/example compilation, and whitespace validation.

### Proposed minimal core boundary — 20 December 2026

POC scenario evidence and reusable core guarantees are separate. B01–B08 below remain whole-system research scenarios; their success does not automatically make their runtime semantics a `usf-core` contract. The historical principles, requirements, candidate mechanisms and questions remain intact, including the earlier integrated-foundations rationale.

The current `usf-core` boundary remains backend-free and small. `FieldRead` provides storage-independent sampling, while `FieldId`/`FieldInstance<R>`, `PhenomenonId`/`Phenomenon<T>`, and `SemanticStateId`/`SemanticState<T, Subject>` provide domain-specific identity/value contracts. Semantic State carries a content-defined subject type without prescribing a subject ontology. The POC runtime owns its ordered `Field<K>` map implementation and `FieldKey { type Address: Ord; type Value; }`; that address constraint is a POC storage choice, not a Core requirement. Core's typed values need no ordering, `Send`, `Sync`, `'static`, or Bevy resource bounds. The POC also owns `SpatialScale`, the Bevy `App`, schedules, resource wrappers, graph adapter, and the two-mass definition. Core supplies no Universe runtime, propagation, semantic authority, model responsibility, canonical conflict policy, or workload budget.

Promote an abstraction only with concrete reuse evidence and a stable contract smaller/clearer than POC-local implementations. Record the consumers and shared invariant before extraction. A scenario can succeed using concrete POC code without earning a new core abstraction. B08 therefore distinguishes whole-system/backend experiments from a portability check of the actual small field API; neither result substitutes for the other.

## Principles

| ID | Principle | Status |
|---|---|---|
| P01 | Representation-independent reality: logical identity, state and causal history should remain consistent across representations. | Agreed |
| P02 | Qualitative realism, with quantitative calibration where meaningful. | Agreed |
| P03 | Field-mediated causality: fields provide shared causal communication. Direct interaction exceptions remain open. | Agreed |
| P04 | Decentralised simulation through interacting domain-specific micro-engines. | Agreed |
| P05 | Phenomenological abstraction: recognise and specialise representations of structured state. | Agreed |
| P06 | Multidimensional scale-relative reasoning beyond space. | Agreed |
| P07 | Computational tractability through selective abstraction. | Agreed |
| P08 | Continuous world generation: generation, reconstruction and simulation may be aspects of one process. | Candidate |
| P09 | Scientific grounding for simulation, recognition, reconstruction and validation. | Candidate |
| P10 | Scale separation reduces explicit representation without eliminating causal influence. | Candidate |
| P11 | Canonical precedence over procedural behaviour wherever applicable. | Candidate; direction endorsed |
| P12 | Quantitative and semantic reality can reciprocally influence one another. | Direction endorsed |
| P13 | Semantic state and classification are stateful; their history can matter independently of current quantitative inputs. | Direction endorsed; exact formulation provisional |
| P14 | Fields, semantic state and Phenomena serve complementary roles: background state, interpretive interface and object-like actors. | Direction endorsed; exact boundaries open |
| P15 | Foundational generality: resolve shared complexity once so domain-specific extensions primarily require domain knowledge. | Direction endorsed |
| P16 | Universe State and Universe Definition are distinct responsibilities: what exists versus what governs existence. | Agreed; mutable/local definitions open |
| P17 | Computational cadence is independent of simulated temporal scale; scale is an input to appropriate models, not a change in outer update rate. | User-established design axiom; feasibility across domains open |
| P18 | Phenomena can express identifiable structures and processes across spatial and temporal regimes, including events. | Direction endorsed; separate ontological Event not presently justified |
| P19 | USF governs coexistence of representations; domain logic governs their meaning and behaviour. | Agreed |
| P20 | Persistence preserves deviations from faithfully procedurally reconstructible reality. | Explicitly agreed |
| P21 | State preservation is a minimum guarantee; preservation of causal potential while abstracted is best effort and incrementally improvable. | User-endorsed direction; framework-level allocation proposed |
| P22 | Persistent deviations can become part of the evolving canonical generative basis. | Agreed |
| P23 | Generative context precedes finer-scale materialisation; higher-scale parents already exist before their children are realised. | User-established; parent transition policy open |
| P24 | Every domain must provide a canonical fallback for behaviour it cannot adequately model. | Explicitly agreed |
| P25 | Cross-scale coordination is framework responsibility; determining domain-specific significance and aggregation semantics is not. | Agreed direction |
| P26 | Causal propagation is finite by default; explicitly defined exceptional physics may override it. | User-established direction |
| P27 | One shared canonical reality by default, with explicitly permitted timeline branches rather than per-player universes. | User-endorsed direction |
| P28 | Support multiple causal models rather than hardcoding one time-travel ontology. | User-established ambition; feasibility open |
| P29 | Domain-specific temporal catch-up can approximate evolution without exhaustive intermediate simulation. | User-established design assumption; feasibility unproven |
| P30 | Canonical truths need not have a procedural explanation of their existence. | Explicitly endorsed |
| P31 | Canonical constraints can be applied at arbitrary granularity, including partial state and history. | User-established direction |
| P32 | Incompatible canonical claims can be invalidated through canonical physical consequences. | Agreed; resolution must actually remove incompatibility |
| P33 | The simulated universe may fail or be erased; the framework must remain functional. | Agreed direction |
| P34 | Exported causal influences may outlive their originating history. | Explicitly agreed |
| P35 | Interaction scale is independent of initiator scale. | Explicitly agreed; meaning of scale open |
| P36 | An integrated POC must exercise all indispensable foundational responsibilities together, with minimal domain fidelity. | Agreed direction |
| P37 | Observer spatial and temporal scaling are coupled for experiential and persistence reasons. | User-established design axiom; coupling law and relativistic context open |

| P38 | Causal accessibility is interaction-dependent; coordinate separation alone does not determine relevance. | Direction endorsed |
| P39 | Intrinsic state and embedding relationships are distinct; transformations may change the latter without directly changing the former. | Explicitly endorsed |
| P40 | Spatial and temporal transformations may vary independently of the baseline gameplay coupling. | User-established |
| P41 | Zone overlap has no inherent destructive consequence; effects depend on their composition and compatibility. | Direction endorsed |
| P42 | Reversibility of a relationship transformation does not imply reversibility of physical evolution or identity of arbitrary closed paths. | Direction endorsed; exact scope open |
| P43 | Conservation violations may be intentionally canonical; physical runaway must not imply computational runaway. | User endorses energy-generating loops; framework safety requirement |
| P44 | Spatial embedding, causal connectivity and independent evolution can be distinguished. | Provisional; disconnected evolution tentatively accepted |

## Requirements inventory (provisional)

### R01 — Representation (P01, P05)
- R01.1 Multiple representations of the same reality must coexist.
- R01.2 Representation changes preserve meaningful identity and causal consistency.
- R01.3 Overlapping representations need not imply conflicting ownership.

### R02 — Fields and causality (P03, P04)
- R02.1 Independent processes can indirectly influence one another.
- R02.2 Multiple influences support domain-appropriate composition.
- R02.3 Influences respect applicable propagation and causal constraints.
- R02.4 Fields accommodate heterogeneous information and semantics, potentially scalar, vector, tensor, statistical, event or semantic information. Not all are physical fields in the scientific sense.

### R03 — Phenomena (P01, P05)
- R03.1 Structured state must be recognisable as Phenomena.
- R03.2 Phenomena support specialised modelling of recognised structures.
- R03.3 Phenomena support meaningful sub-resolution information retention.
- R03.4 Phenomena can overlap spatially and semantically.
- R03.5 Computational ephemerality does not inherently imply physical ephemerality.

- R03.6 Phenomena materialise recognised semantic state rather than being directly instantiated from raw field samples.
- R03.7 Distinguish the existence of a Phenomenon from its computational materialisation/detail; user regards Phenomena as irreducible world actors, not merely optional cached objects. Reconcile with R03.5.

### R04 — Ownership and evolution (P01, P03, P04)
- R04.1 Recognition does not automatically confer exclusive ownership.
- R04.2 Informational and computational ownership are distinguishable; physical ownership is a separate semantic concern.
- R04.3 Independent evolutionary contributions are composable.
- R04.4 Equivalent evolutionary contributions must not be double-counted.
- R04.5 Applicability does not automatically confer computational responsibility.

### R05 — Scale and resolution (P01, P06, P07, P10)
- R05.1 Distinguish characteristic magnitude, representational resolution and computational applicability.
- R05.2 Support scale-relative reasoning across relevant measurable properties.
- R05.3 Explicit spatial simulation respects the active lower-resolution boundary; precise boundary unresolved.
- R05.4 Sub-resolution effects remain capable of influencing represented reality.
- R05.5 Larger spatial scales provide progressively broader contextual simulation.
- R05.6 Distinguish intrinsic, observational and representational scales.
- R05.7 Logical LOD accommodates multiple factors of observer-relative significance (distance, angular extent, relative magnitude, causal relevance, interaction accessibility); logical and visual LOD need not coincide.

### R06 — Kernel applicability (P04, P06, P07)
- R06.1 Support multidimensional operational domains.
- R06.2 Operational boundaries support interdependent properties and dynamic conditions.
- R06.3 Overlapping applicability does not inherently imply compatibility or conflict.
- R06.4 Alternative models can represent equivalent physical behaviour.
- R06.5 Model selection accommodates fidelity and cost trade-offs.

### R07 — Scientific knowledge (P02, P09)
- R07.1 Scientific relationships inform evolution and recognition.
- R07.2 Distinguish empirical relationships from underlying causal mechanisms.
- R07.3 Models account for domains of validity.
- R07.4 Scientific knowledge supports validation of emergent behaviour.

### R08 — Canonical and collective behaviour (P01, P08, P09, P11)
- R08.1 Support local, relational and global behavioural correctness.
- R08.2 Support calibration, constraints, corrections and canonical overrides of procedural behaviour.
- R08.3 Support conditionally applicable canonical relationships.

### R09 — Semantic reality (P01, P05, P12, P13)
- R09.1 Support semantic interpretation of quantitative state.
- R09.2 Support classification of identity, conditions, regimes, potentials, transitions and relationships.
- R09.3 Semantic state can inform and influence simulation behaviour.
- R09.4 Classification can depend on previous semantic state and history, not solely on instantaneous quantitative state. (New candidate requirement.)
- R09.5 Distinguish recomputable derived semantics from persistent semantic information whose loss would alter meaningful reality. (New candidate requirement.)

### R10 — Phenomenological hierarchy (P01, P08, P14)
- R10.1 Larger-scale parent Phenomena establish canonical context for finer-scale children.
- R10.2 Parents actively facilitate generation, re-aggregation and de-spawning of children, preserving sufficient meaningful state for reconstruction.
- R10.3 Changes of generative parentage preserve meaningful identity, history and state.
- R10.4 Hierarchical parentage must be acyclic; simultaneous multiple generative parents remain an open design decision. Causal feedback is not prohibited.

### R11 — Universe Definition (P11, P16)
- R11.1 Distinguish state from the rules and relationships governing it; this is a distinction of responsibility, not necessarily storage.
- R11.2 Support rule applicability under relevant conditions. Spatially/temporally varying and mutable laws are candidates, not settled requirements.

### R12 — Temporal scale (P06, P17)
- R12.1 Keep outer simulation cadence independent of simulated time scale; pass temporal scale/context to domain models. Internal numerical methods are not prescribed.
- R12.2 Provide appropriate abstractions for temporally unresolved processes, including populations, sequences and cycles of events.
- R12.3 Preserve meaningful consequences of fast processes at coarser temporal scales; simple timestep or force scaling alone is not generally sufficient.
- R12.4 Account for the intended coupling between current spatial scale and simulated time progression: even brief high-scale visits may imply extensive lower-scale evolution. Exact mapping and exceptions remain open.

### R13 — Phenomenological lifecycle and Events (P14, P18)
- R13.1 Support spatially localised/distributed and temporally brief/extended manifestations without imposing rigid universal categories.
- R13.2 Domain logic can materialise, dematerialise, transform, merge and fragment Phenomena; field and semantic state may evolve without an active materialisation.
- R13.3 Support identity and history across discontinuities where domain semantics require them; continuity is evidence, not a universal identity criterion (candidate).
- R13.4 Distinguish occurrences in reality from computational notifications; do not require a separate ontological Event primitive absent a demonstrated unique responsibility (candidate).

### R14 — Framework versus domain responsibilities (P15, P19)
- R14.1 USF governs coexistence and consistency of representations; domain-specific logic supplies their meaning, transformations and behaviour.
- R14.2 Kernels understand their evaluation scale, validity and scale dependence without needing explicit knowledge of neighbouring scales or their kernels. Exact context contract remains open.
- R14.3 Support evolution and representation transformation as distinct responsibilities, without assuming reconstruction is perfectly lossless or introducing a required third realisation primitive.
- R14.4 Support classification, generation, aggregation and evolution as domain-specific transformations; whether classifiers are separate primitives or kernel roles is open.

### R15 — Persistence and reconstruction (P01, P20–P22)
- R15.1 Preserve meaningful established information not faithfully reconstructible from the current procedural basis; deviations may arise from simulation or player action.
- R15.2 Treat statistically/imprecisely specified reality as constrained reality; finer-scale sampling must respect established canonical context.
- R15.3 Minimise changes introduced solely by reconstruction; legitimate evolution may transform or invalidate established facts.
- R15.4 Preserve state as a minimum framework guarantee; preserve causal potential while abstracted on a best-effort basis, improving domain models over time.
- R15.5 Reconstruct plausible causal successors after elapsed simulated time, rather than blindly restoring old snapshots.
- R15.6 Allow deviations to become part of the evolving generative basis, where meaningful information remains preserved.
- R15.7 Account for compounding statistical imprecision across successive refinements; exact tolerance and mitigation remain open.


### R16 — Upward aggregation and coverage
- R16.1 Higher-scale generative context must precede finer-scale materialisation; a terrain parent can precede a settlement classification.
- R16.2 Lower-scale changes significant at a larger scale must be reflected there regardless of their origin.
- R16.3 Domain logic supplies aggregation semantics; USF supplies reusable coordination and transfer capabilities.
- R16.4 Aggregation fidelity must be independently improvable without foundational redesign.
- R16.5 Classifiers may use evolving quantitative and semantic state to inform higher-scale materialisation or transformation; classifier/kernel boundary remains open.
- R16.6 Incomplete classification coverage must be handled canonically, without requiring exhaustive ZLM partitions.
- R16.7 Every domain must provide a canonical fallback for unsupported behaviour; fallback consequences must themselves be representable and simulatable.
- R16.8 Logical as well as visual asset failures should support soft, physical manifestations where feasible.


### R17 — Causality and execution
- R17.1 Default causal influences obey finite propagation constraints; canonical exceptions are expressible.
- R17.2 Distinguish computational ordering from physical causal ordering; sequential execution must not inadvertently create instantaneous propagation.
- R17.3 Support consistent phased execution and best-effort local determinism without requiring global reproducibility.
- R17.4 Distinguish authoritative execution order, canonical spacetime location and observer-experienced time.
- R17.5 Allow domain rules to express causal dependencies through existing field, semantic and Phenomenon relationships where possible; distinguish association from causal necessity.
- R17.6 Support abstracted causal dependencies at relevant scales; fidelity is incrementally improvable, not exhaustive tracking.


### R18 — Multiplayer and causal histories
- R18.1 Default to one shared canonical universe with explicitly permitted branches, not one universe per player.
- R18.2 Support authoritative server adjudication with client prediction and correction as a candidate engineering approach; authority is not identical to determinism.
- R18.3 Accommodate observers with differing temporal progression while maintaining applicable causal constraints; reunion semantics remain unresolved.
- R18.4 Express self-consistent, mutable-history and branching time travel in addition to relativistic temporal divergence; their coexistence is an open feasibility problem.
- R18.5 Permit domain-defined acceptance, prevention or physical resolution of inadmissible historical interventions.
- R18.6 Branch-specific deviations should be preservable relative to a shared procedural basis where valid.
- R18.7 Investigate branch merging as an optional capability subject to causal and semantic reconciliation; no automatic merge guarantee established.

### R19 — Temporal reconstruction
- R19.1 Support domain-specific catch-up from prior state without exhaustive replay; accuracy is incrementally improvable.
- R19.2 Use higher-scale and same-scale context in reconstruction, alongside historical and evolutionary constraints.
- R19.3 Support retroactive reconstruction after historical alterations.
- R19.4 Permit canonical overwriting instead of demanding reconciliation of all previous experiences.
- R19.5 Support explicit policies for which established constraints survive temporal alteration.

### R20 — Canonical constraints and failure
- R20.1 Allow canonical truths without procedural provenance, including temporally orphaned state.
- R20.2 Permit arbitrary-granularity authored, procedural, simulated and persistent information to interleave.
- R20.3 Support conditional constraints over relevant parameters, including observer identity where explicitly intended; distinguish presentation from shared state.
- R20.4 Allow overrides to establish precedence or change behaviour under bounded conditions.
- R20.5 Provide domain-defined conflict resolution that invalidates, reconciles or replaces incompatible claims, not merely manifests an effect.
- R20.6 Permit catastrophic physical consequences and anomalous states as canonical outcomes.
- R20.7 Keep framework operation and recovery independent of simulated universe destruction; checkpoint before destructive operations where feasible.

### R21 — Causal survival and temporal correction
- R21.1 Allow temporal shielding to protect a transition without requiring perpetual protection afterwards.
- R21.2 Allow exported influences to survive historical erasure until affected by applicable causal rules.
- R21.3 Do not assume causal signals encode their origin identity or complete reconstructible state.
- R21.4 Support historical interventions with chronological precedence as a candidate mutable-history policy, not universal law.
- R21.5 Support domain-defined temporal correction, regression, reseeding and canonical failure; precise propagation and extent open.
- R21.6 Permit deliberate preservation of enough information to reconstruct erased reality.

### R22 — Multiverse operations
- R22.1 Support independently evolving branches with shared procedural bases and branch-relative deviations.
- R22.2 Permit traversal and ongoing causal interaction between branches without necessarily merging them.
- R22.3 Support domain-defined merging of realities at different extents, including partial merges.
- R22.4 Use merged higher-scale context to inform subordinate merges.
- R22.5 Resolve conflicts before declaring a merge complete; distinguish unresolved materialisation from unresolved conflicts.
- R22.6 Allow lower-scale discrepancies to inform parent reconsideration where domain policy permits; carry mechanism provisional.
- R22.7 Do not require preservation of all contents through destructive large-scale transformations.
- R22.8 Keep compute and memory safeguards independent of gameplay gating.

### R23 — Scale and spacetime
- R23.1 Allow an interaction to operate at a scale independent of its initiator or observer.
- R23.2 Distinguish spatial extent, duration, characteristic magnitude, resolution, significance and model applicability.
- R23.3 Couple observer spatial scaling to simulated time progression under the intended Loo Cast premise; exact relationship open.
- R23.4 Account for relativistic effects separately from observer zoom-induced temporal scaling.
- R23.5 Investigate the distinction between physical spacetime geometry and computational coordinates without assuming equivalence.

### R24 — Integrated validation
- R24.1 Draft an integrated POC specification as a design-time stress test rather than a declaration of theoretical completeness.
- R24.2 Include every indispensable foundational responsibility in the first integrated prototype; domain breadth and accuracy may be minimal.
- R24.3 Validate whether a human can add domain behaviour without routinely changing framework foundations.
- R24.4 Preserve unresolved scale questions as blockers before drafting the POC, per latest user direction.

### R25 — Connectivity and relevance
- R25.1 Distinguish computational coordinates from physical geometry and interaction-dependent accessibility.
- R25.2 Allow connectivity to differ by field or transport domain, including selective portal transmission.
- R25.3 Derive relevance from accessible influences as well as conventional spatial proximity; exact LOD policy open.
- R25.4 Permit connectivity across spatial, temporal and branch contexts without requiring full merger.

### R26 — Zones and transformations
- R26.1 Give physical Zones meaningful spatial extent and identity; distinguish region, interface and ownership.
- R26.2 Allow Zones to modify embedding relationships without necessarily mutating intrinsic state.
- R26.3 Support independent spatial and temporal modifications relative to baseline coupling.
- R26.4 Specify admission, transmission, transformation and rejection at interfaces by domain.
- R26.5 Support transformation composition in nested and overlapping Zones; do not require tree containment.
- R26.6 Distinguish compatible, composable and conflicting modifications; specify conflict policy where needed.
- R26.7 Treat inverse transformation separately from intervening physical evolution.
- R26.8 Allow domain-specific external effects to differ from intrinsic properties, including effective density.
- R26.9 Distinguish changes of representation, physical rescaling and embedding transformation; player zoom semantics remain open.
- R26.10 Reconcile material occupancy after transformations, with canonical displacement or damage as candidates.

### R27 — Exotic connectivity and computational bounds
- R27.1 Allow intentional nonconservative closed traversal paths under Universe Definition.
- R27.2 Support domain-defined field feedback and amplification without unbounded computation.
- R27.3 Define admissible behavior of zero-duration or otherwise singular causal cycles; no policy chosen.
- R27.4 Distinguish portal connectivity from independent internal geometry and handle loss of connectivity.
- R27.5 Investigate zero external extent and nonzero internal extent without assuming ordinary invertible scaling at zero.
- R27.6 Permit independent evolution after causal disconnection as a provisional capability.
- R27.7 Distinguish warp geometry, horizons and fictional transformations rather than asserting physical equivalence.

## Candidate mechanisms (not architectural commitments)

| ID | Concept | Purpose |
|---|---|---|
| C01 | Recognisers | Interpret/classify structured state; analytical, statistical or learned methods possible. |
| C02 | Script/event fields | Propagate invocation handles causally; overlapping signals and composition semantics unresolved. |
| C03 | Hierarchical ray traversal | Accelerate spatial transport and queries; not all transport is ray-compatible. |
| C04 | Phenomenological condensation | Instantiate specialised abstractions from recognised state. |
| C05 | Semantic residual state | Preserve meaningful information below local representational thresholds. |
| C06 | Evolutionary responsibility | Assign responsibility for contributions rather than entire states or regions. |
| C07 | Decentralised world generators | Phenomena participate in generation and reconstruction. |
| C08 | Reverse-stalactite coverage | Broader context with fewer larger chunks; scale ratios (2x, 10x, etc.) unresolved. |
| C09 | Weighted kernel metadata | Human-authored trade-off tags for dynamic selection among alternative models. |
| C10 | Physical relationship descriptors | Scientific knowledge expressed in computationally useful forms. |
| C11 | Generalised scale primitives | Unify compatible scale-related mechanisms without assuming all are identical. |
| C12 | Observer-relative significance | Assess relevant logical detail using multiple factors. |
| C13 | Canonical intervention | Calibrate, constrain, correct, override or reconstruct procedural behaviour. |
| C14 | Semantic classification feedback | Quantitative state informs semantics, which inform subsequent evolution. |
| C15 | Semantic classification caching | Avoid redundant classification; not a substitute for preserving authoritative semantic state. |
| C16 | Semantic materialisation | Phenomena arise through semantic recognition and act upon reality. |
| C17 | Generative parentage | Higher-scale Phenomena actively contextualise, generate and re-aggregate finer-scale Phenomena. |
| C18 | Scale-parameterised temporal models | Fixed outer cadence with domain-specific representations of elapsed simulated time. |
| C19 | Domain-governed materialisation | Rules determine lifecycle and identity rather than rigid spatial/temporal categories. |
| C20 | Unified transformation roles | Classifiers and generators may be specialised kernel roles; not a settled merger. |
| C21 | Deviation-based persistence | Preserve non-reconstructible information relative to a changing generative basis. |
| C22 | Causal potential aggregation | Retain abstractions of possible future effects; best effort, exact mechanism open. |
| C23 | Dynamic generalised ZLMs | Stateful, potentially overlapping and incomplete semantic regions; no universal dense partition requirement established. |
| C24 | Physical error manifestations | Soft canonical anomalies for missing logical or visual coverage; optional infectious, irreversible or harvestable behaviour. |
| C25 | Phased authoritative execution | Stable scheduling, server authority, prediction and correction; distinguish ordering from determinism. |
| C26 | Causal dependency abstraction | Reuse existing relationships where meaningful; domain-specific significance and provenance. |
| C27 | Branch-relative persistence | Git-inspired shared procedural baseline and branch-specific changes; not a proven storage or synchronization design. |
| C28 | Branch reconciliation and merging | Candidate capability for combining histories; conflicts require semantic and causal resolution. |
| C29 | Physical paradox resolution | Canonical prevention, catastrophe, self-correction or timeline fracture under defined rules. |
| C30 | Domain-specific catch-up | Analytical, statistical, Monte Carlo or other temporal reconstruction. |
| C31 | Constraint-based reconstruction | WFC-inspired higher- and same-scale contextual generation; bidirectional temporal constraints speculative. |
| C32 | Chronological intervention precedence | Earlier canonical interventions may overwrite later ones under mutable-history policy. |
| C33 | Causal backtracking and reseeding | Regress, change seed/conditions and retry; record execution-time revision history; termination not guaranteed. |
| C34 | Local temporal correction fronts | Expanding correction with physical conflict at interfaces; finite propagation semantics unresolved. |
| C35 | Temporal shielding | Preserve selected state through historical overwriting as canonical constraints. |
| C36 | Canonical annihilation | Invalidate conflicting claims and affected state; energy release or physical error are configurable fictional outcomes. |
| C37 | Reality versioning | Git-inspired multiverse, branch baselines, deviation histories; tick is not necessarily a persisted commit. |
| C38 | Cross-branch bridges | Portals and other ongoing causal connections between independently evolving realities. |
| C39 | Recursive contextual merge | Parent merge informs children; possible upwards carry and iterative revision. |
| C40 | Gameplay resource gating | Rare costly cosmic transformations align gameplay progression with computational expense, not a substitute for resource limits. |
| C41 | Physical metric representation | Potentially evolving spacetime geometry represented by field state, distinct from computational coordinates. |

| C42 | Domain-dependent accessibility | Interaction-specific paths and relevance beyond coordinate distance. |
| C43 | Transformation Zones | Spatial regions modifying relationships between intrinsic and embedded frames. |
| C44 | Selective transformation interface | Admission, transformation and reconciliation; policy per domain and direction. |
| C45 | Composed Zone transformations | Nested or overlapping effects, multiplicative for the scalar example; general order unresolved. |
| C46 | Intrinsic/embedded scale distinction | Preserve internal regime and expose transformed external properties. |
| C47 | Nontrivial closed paths | Individually reversible maps can compose to nonidentity; energy amplification intentionally permitted. |
| C48 | Disconnected internal geometry | Pocket universe or inaccessible region candidate; not equivalent to portal-only connectivity. |

## Open research questions

| ID | Question |
|---|---|
| Q01 | What are the irreducible philosophical premises? |
| Q02 | What information may reality legitimately forget? |
| Q03 | How is causal consistency maintained across heterogeneous abstractions? |
| Q04 | Are spatial and temporal scales fundamentally different from other scales? |
| Q05 | Does current scale belong to observer, phenomenon or their relationship? |
| Q06 | Could logical LOD emerge from multidimensional applicability? |
| Q07 | How can reality be decomposed into independently modellable aspects? |
| Q08 | How do overlapping or equivalent evolutionary responsibilities coexist? |
| Q09 | What constitutes a recognisable Phenomenon, and how is it identified? |
| Q10 | What determines condensation, persistence and dissolution of Phenomena? |
| Q11 | When are direct interactions preferable to field mediation? |
| Q12 | How should alternative applicable kernels be compared and selected? |
| Q13 | How do top-down reconstruction and bottom-up emergence coexist? |
| Q14 | How should scientific relationships respond to altered physical conditions? |
| Q15 | How do multiple observers with differing scales share consistent reality? |
| Q16 | What determines spatial scale ratios, boundaries and coverage? |
| Q17 | Which fundamental computational primitives are needed? |
| Q18 | When is a field, entity, Phenomenon or relationship appropriate? |
| Q19 | What establishes canonical truth, and when may it change? |
| Q20 | How do local, relational and global correctness constrain one another? |
| Q21 | When is semantic information derived, authoritative or both? |
| Q22 | How do ZLMs relate to generalised classification? |
| Q23 | Which semantic information is safely recomputable, and which constitutes persistent reality? |
| Q24 | How do quantitative state, semantic state and Phenomena divide authoritative state and responsibilities? |
| Q25 | What determines generative parentage and transitions between parents? |
| Q26 | Are multiple simultaneous generative parents necessary, and if so what responsibilities overlap? |
| Q27 | How can Universe Definition vary by location, time or conditions, and how do changes to laws become state? |
| Q28 | Can scale-parameterised temporal abstractions remain valid across the intended range without changing outer cadence? How is time coupled to spatial scale? |
| Q29 | Do Events have an irreducible ontological responsibility beyond Phenomena? Distinguish notifications; provisionally no unique role identified. |
| Q30 | What determines identity through discontinuity, merging, splitting and recurrence? Which aspects are domain-specific? |
| Q31 | What universal guarantees belong to USF rather than domain logic, and what scale context must kernels receive? |
| Q32 | How can statistical imprecision compound across refinement without violating established reality? |
| Q33 | What minimum meaningful state must persist, and when can legitimate evolution invalidate or absorb deviations? |
| Q34 | How can abstracted lower-scale causal potential remain accessible to higher-scale evolution, within finite compute? |
| Q35 | How do individual changes aggregate upwards and become canonical context for subsequent generation? Next proposed thread. |
| Q36 | How should dynamic ZLM coverage, overlap and fallback semantics relate to classifiers and kernels? |
| Q37 | What minimal universal cross-scale transfer guarantees suffice for domain-specific aggregation? |
| Q38 | How can physical anomaly fallbacks remain simulatable and avoid uncontrolled computational failure cascades? |
| Q39 | What causal guarantees must execution phases preserve, independently of determinism? |
| Q40 | How can independently time-scaling multiplayer observers reunite in one canonical branch? |
| Q41 | What makes a historical fact or causal prerequisite protected under each causal model? |
| Q42 | How can causal dependencies be inferred or abstracted from existing relationships without exhaustive provenance? |
| Q43 | Which causal models can coexist, and how are their incompatible rules reconciled? |
| Q44 | How can branch-specific deviations be merged while preserving applicable causal and semantic constraints? |
| Q45 | What constitutes a paradox, and how can canonical physical correction resolve it rather than merely hide it? |
| Q46 | What minimum temporal reconstruction guarantees are practical across domains, and how are same-scale constraints obtained? |
| Q47 | How do ordinary catch-up and retroactive reconstruction differ, including already-established future constraints? |
| Q48 | Can chronological precedence, regression and reseeding resolve self-invalidating interventions without endless retries? |
| Q49 | What is the spatial and temporal extent of a correction, and does correction itself or only its consequences propagate finitely? |
| Q50 | Which temporal shielding and causal orphan rules apply across causal models? |
| Q51 | How can arbitrary-granularity canonical constraints be composed, prioritised, invalidated and safely resolved? |
| Q52 | What state and revision history must be persisted in Git-inspired reality versioning? |
| Q53 | How can cross-branch portals and interactions coexist with branch identity and merge semantics? |
| Q54 | Can recursive merging converge with upward carry, and what constitutes completion before finer materialisation? |
| Q55 | What precisely is characteristic scale: scalar, vector, relationship or family of mechanisms? |
| Q56 | Are spatial and temporal scales distinct but coupled, or one primary spatiotemporal regime? What is the role of other property scales? |
| Q57 | How do physical spacetime geometry, computational coordinates, observer experience and scale-dependent representation relate? |
| Q58 | Can spacetime geometry itself be evolving field state without circular or inconsistent scale semantics? |
| Q59 | What minimum complete integrated POC specification tests all essential responsibilities together? |

| Q60 | How should interaction-specific accessibility affect logical LOD, coverage and kernel applicability? |
| Q61 | What is the exact relation between player zoom, intrinsic rescaling, representation and embedding? |
| Q62 | What state and influence semantics must be transformed at a Zone boundary, and what belongs to domain logic? |
| Q63 | What happens to extended Phenomena straddling a boundary or overlapping Zones? |
| Q64 | How do noncommuting or contradictory Zone transformations compose, including moving boundaries? |
| Q65 | Are transformations invertible only on admissible crossings, and how are singular limits treated? |
| Q66 | How are intentional nonconservative loops distinguished from bookkeeping errors, including any maintaining source? |
| Q67 | Can zero-duration causal loops exist under the intended topology and rules; how is computation bounded? |
| Q68 | What happens to occupied space and identity when portals close or collapse? |
| Q69 | How do physical metric fields, warp geometries and horizons relate to Zones and computational coordinates? |
| Q70 | Can zero external extent or disconnected geometry persist, evolve, and later reconnect? |
| Q71 | Are spatial and temporal scales foundational because they govern relationships, or do other property scales also do so? |

## Historical integration targets

These mappings are working hypotheses from conversation, not independently verified against original documentation. Recover the historical corpus before treating equivalences as established.

| Historical thread | Current connections |
|---|---|
| Canonical semantic reality | P01, P11, R01 |
| Top-down world generation | C07, C13, Q13 |
| Scale-local direct interaction | Q03, Q11 |
| Scale-relative time | R05, Q04 |
| Phenomenon lineage | R03, Q10, R09 |
| Persistent world reconstruction | Q02, Q13 |
| Authored/procedural equivalence | P08, P11 |
| Observer-specific presentation | Q05, Q15 |
| Data Point Matrices (DPMs) | Quantitative/metric field representation; R02 |
| Zone Lookup Maps (ZLMs) | Metric-space zones, semantic classification, applicability; R06, R09, Q22 |
| Phenomena Models | Specialised representation/evolution; R03 |
| Constraint-Template-Sets | Canonical constraints on procedural generation; R08 |

Historical ZLMs were described as complete, mutually exclusive partitions; generalised classifiers may instead be incomplete, overlapping, probabilistic, hierarchical or stateful. This is a distinction to investigate, not an instruction to replace ZLMs.

## Cross-cutting examples and unresolved tensions

- Iron–carbon phase diagrams can inform classification, model applicability, equilibrium constraints, reconstruction and validation; kinetics and history are separate concerns. Scientific descriptors can be inputs, outputs, constraints or tests.
- A vortex and pressure wave overlap in a fluid. Recognising both does not confer ownership; their contributions may coexist but nonlinear coupling and double-counting require care.
- Fields versus Phenomena as ground truth: historical and contemporary proposals differ. Representation-independent reality resolves the need to prescribe a single canonical representation, not the practical question of authority over information.
- A human-sized observer does not require explicit simulation of every microscopic constituent; collective effects remain relevant. Microscopes, instruments and multiple observers complicate the boundary. Larger scales retain broad context.
- Kernel overlap may be complementary, competitive, transitional, conditional or synergistic. Suitability and applicability are distinct; weighted tags are only a candidate.
- Top-down canonical constraints can deliberately override procedural behaviour or adapt inputs/outputs. Individual calibration does not by itself guarantee collective consistency.
- Quantitative → classification → semantic state → kernel evolution → quantitative state is a potential feedback loop. Persistent semantics and cached derived semantics must not be conflated.

## Checkpoints

- 01: 9 principles, 32 requirements, 11 mechanisms, 18 questions.
- 02: Added P10–P12, seven requirements, C12–C15, Q19–Q22; historical DPM/ZLM links.
- 03: Added P13, R09.4–R09.5, Q23; clarified distinction between caching and persistent semantic state.

- 04: Added P14–P15, R03.6–R03.7, R10.1–R10.4, C16–C17, Q24–Q26. Introduced foundational closure criteria and initial question triage.

- 05: Added P16–P22, R11–R15, C18–C22, Q27–Q35. Refined ontology, temporal scale, framework/domain boundary, statistical reconstruction and deviation-based persistence.

- 06: Added P23–P28, R16–R18, C23–C29, Q36–Q45; aggregation, ZLM coverage, physical fallbacks, causal execution, multiplayer and time travel.

- 07: Added P29–P37, R19–R24, C30–C41, Q46–Q59. Consolidated temporal reconstruction, canonical constraints, conflict resolution, multiverse operations, integrated POC and scale blockers.

- 08: Added P38–P44, R25–R27, C42–C48, Q60–Q71. Zones, embedding, selective connectivity, composition and exotic causal paths.

Current inventory (counted from actual entries): 44 principles, 145 provisional requirements, 48 candidate mechanisms, 72 research questions.

## Foundational closure programme

Agreed direction: converge on a coherent and extensible theory, not exhaustive domain knowledge or code-level design. Completion criteria: foundational completeness (every essential responsibility has a home), internal coherence (no contradictory guarantees), extensibility (domain additions do not routinely change foundations), and practical validation (diverse representative use cases can be expressed and tested).

Provisional triage of questions; classifications are proposed, not settled. Some questions span multiple categories.

| Category | Questions | Resolution criterion |
|---|---|---|
| Foundational blockers / closure checks | Q01–Q03, Q07–Q08, Q13, Q15, Q17–Q21, Q23–Q24 | Establish coherent responsibilities, canonical authority, continuity, composition and information guarantees. Q01 is the overarching research objective, not a single prerequisite. |
| Conceptual design decisions | Q04–Q06, Q09–Q12, Q14, Q22, Q25–Q26 | Establish necessary semantics and guarantees without prescribing code. Promote to blockers if contradictory guarantees emerge. |
| Implementation decisions | Numeric aspects of Q16; caching, data layout and acceleration choices | Defer concrete scale ratios, data structures and algorithms unless feasibility depends on them. |
| Domain-specific problems | Particular classifiers, scientific models and kernel calibrations | Express within the shared theory; use representative cases to expose missing general capabilities. |

Initial closure concern: distinguish the responsibilities and authority of Fields, semantic state and Phenomena (Q24), including what survives de-materialisation and what constitutes an actor. Then investigate consistency across transitions, composition and canonical intervention. Parent multiplicity is not yet a demonstrated foundational necessity.

Historical integration remains incomplete; the triage cannot establish that all foundational gaps are known. Maintain this aggregate file at checkpoints, preserving IDs and distinguishing proposed from agreed conclusions.


## Checkpoint 05 — Closure ledger and conceptual corrections

### Preserve the evolution of our thinking

- Q24: Fields (distributed/fuzzy state), Semantic State (stateful interpretation and persistent knowledge), Phenomena (concrete world actors/manifests) appear collectively sufficient as a working Universe State ontology; this is not a proof of completeness. Universe Definition supplies rules. Earlier insistence that semantic existence requires a Phenomenon is in tension with the later acceptance that field and semantic state evolve without active materialisation. Distinguish an actor's semantic identity from its active computational manifestation; exact boundary remains open. See R03.7, R13.2.
- Historical Phenomena + Events separation (user recalls early USF work, circa 2023) was challenged, not silently deleted. Objects and occurrences may share a spacetime manifestation concept. Photon emission/propagation/absorption, explosions and clouds motivate unification. Events as notifications remain useful. User acknowledged a preference for unification; seek counterexamples rather than treating that preference as evidence.
- Spatial and temporal localisation are not rigid categories: pulsar emissions, migratory populations, epidemics, wars and merging/splitting fires illustrate discontinuous manifestations. Identity policy may depend on domain semantics.
- Classification is a semantic transformation, possibly a kernel role; generation, evolution and classification remain conceptually distinguishable even if unified computationally. Kernels are not alone; do not assume every responsibility belongs to individual kernels.
- Earlier three-way split (evolution, representation, realisation) was explicitly disliked by the user. Retain the evolution/representation distinction as a useful working distinction; reconstruction can reveal implicit state, instantiate statistically constrained details, and introduce new state (minimise the latter). Do not frame statistical imprecision as absence of all prior determination.
- Temporal-scale axiom is not a claim that arbitrary force scaling is correct or that all domains are solved. The earlier immediate zoom-out/back example was rejected: the intended spatial-scale-inherent temporal progression makes significant elapsed time unavoidable in normal high-scale visits. No pause/zero-time exception has been established.
- Persistence is not synonymous with exact snapshots. A cut tree, city, hut or power plant can have non-reconstructible history and different causal significance. Higher-scale evolution may legitimately erase or transform deviations; abstraction alone should not arbitrarily erase meaningful established information. A city can become canonical context for its own finer-scale reconstruction. Deterministic sampling alone does not solve evolution while abstracted.

### Provisional closure triage (addendum)

| Question(s) | Current disposition |
|---|---|
| Q24, Q17, Q29 | Substantially narrowed; ontology working hypothesis, Events not yet shown necessary; materialisation/authority tension remains. |
| Q27, Q28 | Foundational checks for mutable laws and time-scale axiom; practical universality unproven. |
| Q31, Q03, Q08 | Foundational boundary and consistency guarantees remain blockers. |
| Q02, Q23, Q33 | Persistence principle agreed, concrete minimum information guarantees remain open. |
| Q34 (fidelity) | Best-effort fidelity problem; minimum interfaces/guarantees may be foundational, specific accuracy improvements are domain work. |
| Q13, Q32, Q35 | Foundational aggregation/reconstruction coherence; next investigation focuses on upwards information flow. |
| Q30, Q25–Q26 | Domain identity and generative parentage semantics; distinguish general capabilities from individual policies. |

No claim of historical corpus verification or complete theory. The inventory and triage are editorial formulations, not automatically approved specifications. Continue slow, one conceptual question at a time; user steers. Next thread: bottom-up aggregation and when local changes alter a parent's canonical state. Avoid jumping into algorithms or further expanding the map for its own sake.


## Checkpoint 06 — Closure ledger and conceptual corrections

- **Parent-first reality:** The user rejects a building-first ontology. A larger-scale generative Phenomenon precedes finer manifestations; an existing terrain parent can contextualise a house before a city is recognised. Bottom-up change is feedback into established context, including possible reclassification or new higher-scale Phenomena. How parentage changes remains open. Q35 is narrowed, not solved by a universal algorithm.
- **Generalised ZLMs:** The user recalls biome/zone lookup maps and tightly filled n-dimensional regions, now leaning toward fluid, dynamic runtime classification. Partial coverage is acceptable when canonical fallback exists. The assistant's recognised/unclassified/unrepresentable distinction was not accepted as a final ontology; the user explicitly wants truly unsupported state to undergo material transformation, not merely receive an invisible error flag. Classifiers may mediate field-to-semantic and semantic-to-Phenomenon changes; whether they are separate primitives remains unsettled.
- **Physical errors:** Source Engine missing model/texture is inspiration for soft and physical failures across assets, including logical assets. Missing coverage can become a canonical anomaly: strange-matter/false-vacuum-decay-inspired irreversible transformations, infection, erasure, possible harvesting, Lovecraftian horror. These are gameplay candidates, not mandated universal properties or claims about real physics. Strange matter is not generally made solely of strange quarks; the analogy is speculative. Every domain must provide a canonical fallback (explicit agreement); the fallback itself must be representable. This does not imply actual software crashes or arbitrary memory corruption can safely become gameplay. Incrementally building the universe throughout 2027 is a user goal.
- **Framework boundary:** User rejects a universal solution for what crosses scales; provide reusable abstractions for domain experts to answer repeatedly. Large-scale changes remain large-scale regardless of origin (mountain excavation). ECS/data-oriented design and field-mediated information access are favoured; no OOP mandate, data layout or scheduling algorithm is specified. Information discovery is provisionally an engineering concern, not a foundational blocker.
- **Causal ordering:** Causality has finite speed by default, with canonical magic/technology/god-power exceptions. User initially favoured arbitrary stable phased ordering, no global determinism guarantee, best-effort determinism locally; later proposed server authority, client prediction and correction and a schedule. These are compatible aspirations, not proof that scheduling or authority yields deterministic outcomes. Computational order is distinct from physical causal order. A global computational clock does not require globally privileged physical simultaneity. Avoid same-update propagation artifacts.
- **Relativity:** User wants relativistic restrictions as an invariant/default: approaching light speed can reduce traveller proper time for a journey while substantial external time passes; finite local light speed remains. Length contraction is frame-relative, not locally superluminal travel. Relativistic time dilation is distinct from gameplay scale-dependent time acceleration; how these interact is unresolved. The user sees even brief high-scale visits as potentially having lasting consequences. Neither relativity nor networking alone solves two independently time-scaling players reuniting in a shared world.
- **Three notions of time:** Execution order, canonical spacetime location and observer-experienced time need not coincide. Later computation may operate on earlier canonical coordinates under applicable rules. History as mutable Universe State is a tentative direction, not a proven architecture. Server correction cannot by itself resolve already experienced incompatible histories.
- **Time-travel ambition:** Support relativistic forward divergence, self-consistent closed histories (Harry Potter analogy), mutable histories and branching. User wants default canonical timeline(s), not per-player copies, with deliberate branch creation and other players able to join. Git-like storage of deviations from procedural base is a candidate; number of branches is not proven bounded by player count. Latest user idea: merge branches back together. Merge feasibility, conflict policy, common baseline, historical dependence and simulation cost are unresolved. Do not equate Git text merging with causal history reconciliation.
- **Paradoxes:** Proposed outcomes include self-consistent intervention, permissible history mutation, prevention, catastrophe, catastrophe that also corrects the violation, or fractured time. User likes catastrophic consequences even where the intervention succeeds. These are alternative canonical policies, not settled universal laws. Physical anomaly fallbacks may resolve a contradiction only if their own outcomes are well-defined and causally admissible under the relevant model; they are not a proof of consistency.
- **Causal dependencies:** Spaceship example: A destroys in the past a spaceship B is currently aboard. Changing historical state alone is not inherently paradoxical; retaining dependent consequences while invalidating their prerequisites may be inadmissible under a particular causal model. Which facts/dependencies are protected remains open. User proposes exploiting existing hierarchies and relationship data; fields, semantics, Phenomena and kernels provide possible evidence, but association does not establish causal necessity. Avoid assuming a separate exhaustive causal graph is required. Abstracting causal dependencies is a research direction, not a solved method.

### Updated closure priorities

| Thread | Disposition |
|---|---|
| Q35, Q37 | Framework/domain boundary clarified; universal aggregation algorithm explicitly rejected. Minimal transfer guarantees remain open. |
| Q36, Q38 | Canonical fallback agreed; domain semantics and safe anomaly propagation remain open. |
| Q39 | Causal versus execution order distinguished; actual guarantees still require validation. |
| Q40–Q45 | Major foundational blocker cluster: shared causal histories, temporal divergence, dependency semantics, multiple time-travel models, branch reconciliation and paradox resolution. |

Next suggested thread: establish the minimal semantics of a causal dependency and what it means to invalidate one within a canonical branch, before attempting branch merging or implementation. Explore one question at a time. Historical corpus integration and practical validation remain incomplete; no claim that multiplayer time travel is solved.


## Checkpoint 07 — Closure ledger and conceptual corrections

- **Catch-up:** User strongly believes domain-specific approximations can catch up regions across enormous durations. Same-scale context is as important as higher-scale context; WFC-inspired constraint propagation is a candidate, not an actual quantum simulation. Future constraints could inform intermediate history. User did not endorse the assistant's broad unification of all reconstruction as direction-independent constraint satisfaction; preserve the individual insights rather than assuming one universal mechanism.
- **Mutable history:** User proposed chronologically earlier interventions taking precedence (not older execution-time revisions). Earlier changes can overwrite later interventions. This does not inherently resolve self-invalidating travellers. Reality may regress, reroll conditions or the universal seed, and retry; record seed revisions in execution history. Player input is not determined by the seed, retries may not converge. Global regression is permissible as extreme fictional consequence; local expanding regressions and physical catastrophe at interfaces are candidates. Temporal phase/incompatibility is speculative.
- **Overwrite, not compulsory integration:** User favours overwriting incompatible reality. Unshielded players may die or be erased; shielded players retain state as canonical constraints, with origin recorded as another reality if necessary. Gameplay consequences are not final. A shield protects transition, not necessarily perpetual existence. Historical inconsistency is distinct from active contradiction. Exported signals can escape corrections by propagation/head start and legitimately outlive their origins. Signals do not magically encode their source; sufficient deliberately transmitted information could enable reconstruction of erased reality. Stress tests 01–03 accepted conceptually, not implemented. Competing corrections (04) led to merge discussion rather than a demonstrated solution.
- **Canonical truth:** An authored fact need not be procedurally explained. Earth can be fixed in place, climate/geography constrained by real data, forest details generated, a particular tree and trunk/history fixed while leaves are procedural. Same freedom applies to histories, rules, observer-specific conditions and other properties. Constraints express requirements; overrides can express precedence or transform behaviour. Exact distinction remains provisional. WFC is inspiration, not a universal algorithm or a guarantee of tractability.
- **Conflict resolution:** Two equally authoritative contradictory Earth constraints cannot both be satisfied. User proposes annihilating conflicting actors, Earth and the sustaining constraints, potentially releasing energy or placing physical error instead. These are fictional laws, not real matter-antimatter or quantum physics. Explosion alone is not a logical resolution; the conflict must actually cease or be represented under a coherent alternative policy. Rules themselves may be arbitrary procedural Rust via an exposed API; Turing completeness is not termination or correctness. Universe destruction can be canonical, framework failure is not; pre-destruction checkpoint proposed for bug recovery.
- **Multiverse:** One repository analogy, default/main and independently evolving branches. User corrects rebase framing: branches may remain accessible and merge later; portals allow cross-interaction without merger. Persistent deviations are consequences, not necessarily action logs; provenance matters only if separately meaningful. Git analogy is limited: reality is partially determined, and commit/tick persistence policy is unsettled. Gameplay may gate expensive branch/merge operations via rare cosmic agency, but actual resource limits still necessary.
- **Hierarchical merging:** User rejects completing merges with unresolved finer conflicts. Distinguish conflict resolution from deferred materialisation. Merge scale and participant scales should be compatible; huge spatial/temporal transformations need not preserve smaller contents. Human-sized actor may nevertheless initiate planetary merge. Merge recursively at subordinate scales using new parent context; upward carry suggested for irreconcilable discrepancies, with convergence unproven. Collective invalidation of deviations was proposed by assistant but not explicitly agreed.
- **POC:** User wants first integrated implementation to exercise all core aspects together, even with ~14 kernels and many physical errors. Foundation completeness rather than functional breadth. Draft specification itself should expose conceptual gaps; user explicitly postpones drafting until ancient scale uncertainties are examined. Previous percentage estimates were illustrative, not measurements.
- **Scale:** User insists spatial zoom drives temporal scaling because it makes gameplay perceptible at human-friendly rates and justifies natural evolution/persistence differences. Assistant's alternative game examples were rejected as unhelpful generalisation. Primary spatiotemporal scale versus domain property scales is a promising hypothesis, not a settled taxonomy. Spatial and temporal dimensions may be coupled without being identical; relativistic proper time and geometry add contextual dependence. Gravity challenged simple coupling. Physical spacetime geometry versus computational coordinate representation is the next question. Dynamic metric as field state is candidate, not agreed.

### Current closure priorities

1. Q55–Q58 (with Q04–Q06, Q16, Q28): scale ontology and spacetime representation are the immediate foundational blockers, per user direction.
2. Q40–Q54: temporal divergence, causal correction, constraint authority and hierarchical merge are substantially narrowed but not proven feasible; preserve unresolved issues for the integrated specification.
3. Q59: draft Integrated POC Specification v0.0.1 only after the current scale investigation; use design-time contradictions to guide subsequent research.

Next discussion: challenge the separation between computational coordinate hierarchy and physical spacetime geometry. One question at a time. Historical corpus integration remains incomplete; no claim of validated implementation or solved multiplayer time travel.


## Checkpoint 08 — Zones, embedding and connectivity

- **Portals as pressure tests:** User explicitly wants to keep portals in the investigation, not defer them until scale is solved. Light-only portals, matter transmission, cross-scale, cross-time and cross-branch connections are desired expressive possibilities. A forced subject zoom upon cross-scale traversal was floated, then reconsidered; no final traversal policy. Computational distance is not physical accessibility; neither alone determines logical LOD.
- **Scale ambiguity:** Observation, intrinsic physical rescaling and changes of operating regime were proposed as distinctions; the user initially answered both to physical and observational zoom. Later user distinguishes additional scaling from changing intrinsic scale. A scale bubble can preserve intrinsic human-scale processes while altering external embedding. This is not yet a full theory of ordinary zoom.
- **Boundary exchange:** User agrees that isolated internal regimes are easier than exchange between them; domain-specific rules required. Illustrative shrink preserves mass and internal density, while effective external density increases for reduced external volume. Weighing should reflect retained mass in unchanged external gravity. Swimming, impact and material exchange are unresolved. User suggests selective admission (whitelist/blacklist by transport or kind), scaling admitted matter and reverse scaling on exit. Expanding ejected fragments may displace surrounding matter or break under stress; canonical reconciliation candidate, not universal policy. User used temporal shield terminology in this spatial example; do not assume temporal protection and scale modification are identical.
- **Zones:** User wants meaningful spatial extent/identity. Region, boundary and owner distinguished provisionally. Connection to historical ZLMs: regions in parameter space versus regions in spacetime; shared terminology does not prove a single primitive. Nested and partially overlapping Zones allowed in principle. User initially suggested energetic contact rejection, then explicitly withdrew it for partial overlap: nothing inherently happens. Two scalar ×0.1 effects compose to ×0.01 in their intersection (provisional acceptance). General noncommuting transformations, moving boundaries and extended objects crossing multiple regimes remain unsolved.
- **Baseline:** Spatial zoom and temporal progression are coupled as ordinary Loo Cast behaviour; additional spatial and temporal transformations may be independent. User explicitly endorses modifying relationships between frames rather than directly modifying all intrinsic properties. Whether local light speed or other laws are preserved in every fictional Zone remains domain-defined. A geometric Zone need not be an active evolutionary actor; a sustaining mechanism may be. Reverse mapping should undo the transformation, not intervening evolution; rejection and singular maps are caveats.
- **Closed loops:** User enthusiastically endorses intentional energy creation and self-amplifying fields via closed traversal loops. Individual reversible maps do not imply identity around distinct paths. Mere coordinate changes cannot physically generate energy; an intended physical coupling or fictional rule must distinguish actual change from description. Conservation belongs to Universe Definition, not a universal framework guarantee. Infinite or singular computation must remain bounded. Zero-duration loops were challenged rather than accepted; no policy or proof of their craftability.
- **Topology and pockets:** User proposes facing surface portals approaching contact with a cube between them, then collapse causing the cube to remain where it was and potentially be bisected. This is a candidate closure rule, not proven geometric consequence. Distinguish portals connecting existing regions from independent internal geometry; a pocket with zero external extent and nonzero intrinsic extent is speculative and not ordinary invertible scaling. User provisionally accepts that a fully causally disconnected region may continue evolving. Relationship to branches, ownership, reconnection and persistence remains open.
- **Warp and black holes:** User specifically wants Alcubierre-like warp bubbles and black-hole interiors/horizons as side quests. Metric geometry and topology are distinct; fictional Zones may share conceptual interfaces without being general relativity solutions. No scientific or historical corpus verification performed in this checkpoint.

### Closure priorities

Return to Q04/Q55–Q58/Q71: identify why spatial and temporal scales might be foundational, without conflating physical relationships, computational organisation, observer resolution or property magnitudes. Q60–Q70 are stress tests and unresolved capabilities, not all mandatory pre-POC blockers. The integrated POC remains deferred pending foundational scale clarity. No implementation architecture or universal transformation law has been approved. The new inventory wording and grouping are editorial and provisional.

## Checkpoint 09 — Shared topology, causal coverage and research synthesis

17 December 2026. Cumulative addition; earlier IDs retained. This checkpoint supersedes the earlier closure priorities where they conflict. The synthesis below is an editorial hypothesis, not an approved architecture.

### New principles

| ID | Principle | Status |
|---|---|---|
| P45 | A temporal branch encompasses the conglomerate of its spatial branches (subspaces); subspace and spaceline denote the same concept. | User-established direction; cross-branch reconciliation open |
| P46 | The USF defines canonical reality and its topology; Bevy/ECS is a computational backend, not the public ontology. | Explicitly endorsed |
| P47 | Observation demands fidelity; causal relevance demands sufficient evolution; other evolution may be deferred. | Agreed direction; sufficiency unresolved |
| P48 | Reality continues meaningfully without players; explicit materialisation has a configurable default baseline (human-scale in Loo Cast). | User-endorsed; coverage policy open |
| P49 | The Universe Definition is intentionally incomplete and iteratively refined by human investigation of integrated behaviour. The USF is the subject of experimentation, not an autonomous discoverer. | Explicitly clarified |

### New requirements

- R28.1 Represent multiple spatial branches within one temporal branch, including disconnected spaces and selectively connected subspaces (P44–P45; R22, R25).
- R28.2 Temporal branching includes all constituent subspaces; do not assume a local causal correction must affect every subspace instantaneously (P26, P45; R21).
- R28.3 Cross-timeline and cross-subspace connectivity is permitted; traversal itself is not necessarily a paradox (R22, R27).
- R28.4 Provide topology-aware spatial/temporal relationships to domain logic without requiring every kernel to explicitly understand portal mechanisms (P46; R02, R14, R25).
- R28.5 Canonical positions, topology and representation selection must not depend on public Bevy Transform or ECS concepts; backend local Euclidean coordinates and hardware floats remain available (P46).
- R29.1 Observation through portals, including magnification through a telescope, must contribute to loading and representation selection at the destination (P38, P47; R05, R25).
- R29.2 Unobserved activity may evolve via analytical, statistical, aggregate or deferred models; do not require individual NPCs to force explicit simulation merely because they exist (P29, P47–P48).
- R29.3 Off-screen events must be capable of producing on-screen consequences without requiring direct simulation of every antecedent (P10, P47; R02, R16).
- R29.4 Account for causal effects that can reach relevant reality before the next evaluation; the horizon follows applicable connectivity and propagation, not necessarily Euclidean rings (P26, P38, P47).
- R29.5 Distinguish lack of causal reachability from lack of representational resolution. A causally relevant aggregate can omit a small but consequential event (P21, P47).
- R30.1 Maintain the distinction between framework capability gaps and incomplete domain knowledge; do not require automatic discovery or self-writing kernels (P49, R14, R24).

### New candidates

| ID | Mechanism | Notes |
|---|---|---|
| C49 | Shared spatiotemporal topology | Graph-like relationships among locally representable spaces; no settled graph structure, metric split or addressing scheme. |
| C50 | Computational causal horizon | Account for influences reachable before next evaluation; not a physical event horizon or guarantee against future shortcuts. |
| C51 | Graded causal coverage | Direct, aggregate, predictive and deferred regimes across the inverted scale stack; exact number and shape of tiers provisional. |
| C52 | Experimental synthesis | Human-led integration experiments and cataloguing of unanticipated interactions; methodology, not an engine subsystem. |

### New questions

| ID | Question |
|---|---|
| Q72 | How is location unambiguously specified across spatial branches, temporal branches, Zones and portal paths? |
| Q73 | How do whole-conglomerate temporal branching and local finite-speed correction coexist? |
| Q74 | How should canonical topology expose domain-selective propagation, geometry and transformations without leaking backend coordinates? |
| Q75 | What is the shared scale organisation before any observer arrives, and what is merely observer-demanded materialisation? |
| Q76 | What causal coverage and evaluation policy is sufficient for off-screen consequences? |
| Q77 | How can newly created connectivity invalidate a deferred region's previous irrelevance, especially if its aggregate model omits the creating event? |
| Q78 | What constitutes an architectural capability gap versus missing domain knowledge, and how should experiments distinguish them? |

### Discussion corrections and status

- The user explicitly rejected the premature question about observer-specific scale hierarchies. Shared organisation with observer-specific fidelity is the current working interpretation, not a fully specified hierarchy. Different observer quantisations are not an approved requirement.
- Einsteinian relativity is not implied by observer-relative representations. Earlier topology/metric/representation layering and C41 remain hypotheses, not settled separations.
- Subspace means spatial branching, not another coordinate dimension; pocket universes may use subspace, provisionally. All spaces of a timeline form a conglomerate. Cross-timeline portals accepted provisionally subject to applicable causal rules. Distinguish membership from accessibility.
- Fields should be able to propagate through permitted connectivity; Earth gravity through an Earth–Moon portal was tentatively accepted as intended fictional behaviour. Not a claim about real general relativity.
- Bevy public API independence is a strong user preference/requirement; this note predates the 20 December 2026 migration. Commits `656f03b` and `653085a` subsequently implemented the backend-free field core and moved runtime ownership into the POC.
- Player observation drives finer explicit representation provisionally, rather than NPC existence itself. Human-scale default does not establish uniform worldwide fine simulation. Outer aggregate/predictive coverage and deferred catch-up are candidate mechanisms. Causal reachability is only a sufficient scheduling criterion under appropriate assumptions on available paths and detectable changes.
- The distant civilisation / three-metre portal scenario remains unresolved. Restricting shortcut creation, global monitoring and retroactive correction were discussed, none approved. User explicitly rejects the premise that efficient abstractions can preserve virtually all details. Do not silently adopt statistical representativeness as a replacement for causal guarantees.
- Research is human-led: the integrated USF exposes behaviour by running it; no special automatic discrepancy detector or automatic theory discovery required. POC now plausible as a theoretical/experimental next step; no approved final spec.

## Synthesis pass 01 — Cross-reference audit

This pass groups existing uncertainties by shared obligations, not by proposed new engine objects. References point to existing inventory entries. The groups overlap deliberately. No question is closed merely because it has been grouped.

| Cluster | Existing anchors | Shared unresolved obligation |
|---|---|---|
| A — Canonical meaning and continuity | P01, P12–P14, P20–P22, P30–P32; R01, R03, R09, R13, R15, R20; Q02, Q09–Q10, Q19, Q21, Q23–Q24, Q30, Q32–Q33, Q41, Q51 | Identify which established facts survive changes of representation, embedding, classification and history, and which may legitimately change. |
| B — Context and relationships | P06, P23, P35, P37–P45; R05, R10, R23, R25–R28; Q04–Q05, Q15–Q16, Q25–Q28, Q53, Q55–Q58, Q60–Q65, Q68–Q75 | Define location, characteristic magnitude, generative context, embedding, causal connectivity and resolution without treating them as one relation. |
| C — Evolution and exchange | P03–P04, P17, P19, P25–P26, P29; R02, R04, R06, R14, R16–R19, R26; Q03, Q07–Q08, Q11–Q12, Q13–Q14, Q20, Q31, Q35–Q39, Q46, Q62, Q64 | Determine applicable models, responsibility for effects, and domain-specific transfer between representations and regimes. |
| D — Selective computation | P07, P10, P21, P29, P43, P47–P48; R05, R15–R17, R24, R27, R29; Q06, Q12, Q16–Q17, Q28, Q34, Q38, Q59–Q60, Q67, Q75–Q77 | Allocate finite computation without pretending omitted detail or changing connectivity is fully known. |
| E — Revision and reconciliation | P11, P24, P27–P34, P42–P45; R08, R18–R22, R27–R28; Q19–Q20, Q38–Q54, Q65–Q70, Q73 | Resolve conflicting established facts, history changes and incompatible boundary outcomes while bounding work. |
| F — Knowledge and extensibility | P02, P08–P09, P15–P16, P19, P24, P36, P49; R07, R11, R14, R24, R30; Q01, Q14, Q17–Q18, Q22, Q27, Q31, Q36, Q59, Q78 | Distinguish foundational expressiveness from incomplete models and choose experiments that expose the difference. |

### Strong cross-links

- A ↔ B: A Phenomenon's identity must survive a change of location/embedding; parentage may change without identity loss. Conversely a topology address alone cannot identify persistent reality (Q25, Q30, Q61, Q72).
- A ↔ C: Semantic state can be authoritative and influence evolution, so classification and ownership must not create competing truth (Q08, Q21, Q24).
- A ↔ D: Persistence is only meaningful relative to what regeneration and deferred evolution can reconstruct. Causal potential is not equivalent to stored state (Q02, Q33–Q34, Q77).
- B ↔ C: Zone-boundary exchange and cross-scale transfer both require domain-defined mappings, but physical transformation is not identical to changing computational resolution (Q37, Q62–Q64).
- B ↔ D: Geometry/connectivity determine reachable regions; observation determines detail demand; representation affects which connectivity-changing events can be discovered. Circular dependency, not a one-way hierarchy (Q60, Q74–Q77).
- C ↔ E: Ordinary overlapping kernel contributions and contradictory canonical claims both require determining compatibility and responsibility, but compatible additive effects must not be handled like mutually exclusive facts (Q08, Q20, Q51).
- D ↔ E: Retroactive correction, catch-up and merge can all require reconstructing deferred state; none guarantees convergence or bounded cost simply by sharing a reconstruction interface (Q46–Q49, Q54, Q67, Q77).
- F ↔ all: A failed model is not necessarily a failed framework. Conversely a missing capability cannot be repaired merely by adding empirical domain data (Q31, Q59, Q78).

### Tensions to weed out before declaring foundational closure

| ID | Tension | Provisional clarification or remaining blocker |
|---|---|---|
| T01 | Representation independence vs statistical determination (P01, P20–P22; Q32–Q33) | Preserve established meaningful facts; not every unresolved microscopic detail is an established fact. Still need criteria for what is established and how statistical refinement is constrained. |
| T02 | Irreducible Phenomena vs optional materialisation (P05, P14; R03.5–R03.7) | Object-like identity may persist without an explicit backend object; not every evolving field pattern must be an actor. Domain boundary remains open. |
| T03 | Field-mediated interaction vs direct effects / topology (P03, P38; Q11, Q74) | Topology-aware transport is compatible with domain-defined influence; direct exceptions not settled. |
| T04 | Shared scale organisation vs characteristic, embedded and observational magnitudes (P06, P37–P40; Q04–Q05, Q55–Q61, Q75) | Do not equate quantised computational levels with physical magnitudes or Zone transformations. Ordinary player zoom still underspecified. |
| T05 | Causal continuity vs selective detail (P10, P21, P47; Q34, Q76–Q77) | State preservation and best-effort causal potential are different guarantees; the portal counterexample remains a genuine obstacle, not a solved scheduling problem. |
| T06 | Global branch membership vs finite-speed local corrections (P26, P45; Q49, Q73) | Branch membership need not imply simultaneous physical effects; correction policy unresolved. |
| T07 | Reversible Zone mappings vs energy-generating loops (P42–P43; Q65–Q67) | Passive coordinate re-description alone cannot create physical energy; intended path-dependent physical transfer or fictional rules can. Singular/zero-time cases unresolved. |
| T08 | Arbitrary Universe Definition vs bounded framework execution (P16, P24, P33, P43; Q27, Q38, Q48, Q67) | Physical fallbacks and execution safeguards are separate; an arbitrary model is not guaranteed to terminate. |
| T09 | Top-down context vs upward feedback (P23, P25; Q13, Q35, Q54) | Context can precede reconstruction without being immutable; convergence and completion criteria remain open. |
| T10 | Canonical precedence vs incompatible canonical claims (P11, P31–P32; Q19, Q45, Q51) | Precedence is a policy, not proof of consistency; destructive consequences must actually remove or reconcile incompatible claims. |
| T11 | Complete merge vs deferred lower-scale detail (Q44, Q54) | Resolving all meaningful conflicts need not materialise every detail; whether this can be certified remains open. |
| T12 | Observer-only refinement vs causal computation (P47–P48; Q75–Q77) | Observer-driven fidelity can coexist with causality-driven aggregate evolution. Whether emergency refinement is allowed without observation remains undecided. |

### Candidate broad-stroke synthesis (not approved)

**S1 — Continuity of established reality.** Combine P01/P19/P20/P21: a change in how reality is represented should not itself be a physical change to established facts. Actual evolution, physical transformation and explicitly authorised revision may alter those facts. This could narrow identity, persistence, semantic authority, promotion/demotion and reconstruction together. It does not define the minimum canonical information or imply a separate central truth database.

**S2 — Contextual relationships are distinct from computational choices.** Combine P06/P23/P35/P38–P46: distinguish the actual relationships of reality (location, connectivity, embedding, generative context) from choices about how much of them to materialise. Different kinds of relationships may require different semantics. This could narrow the special role of spacetime, scale hierarchy, Zones, parentage and topology-aware loading. It does not establish a universal graph schema, new ontology, observer-specific hierarchy or an independent metric layer.

**S3 — Responsibility for meaningful consequences.** Combine P03/P04/P19/P25/P47: USF coordinates which representations and domain contributions are needed; domain models determine what effects mean, how they combine and how they cross boundaries. This could narrow ownership, applicability, aggregation and causal coverage. The word “meaningful” needs a domain-specific criterion, and detecting omitted events is still a blocker.

**S4 — Explicit handling of limits, not universal knowledge.** Combine P07/P21/P24/P33/P36/P43/P49: distinguish ordinary approximation, physical exceptions, contradictory facts and computational failure; permit defined physical consequences while constraining execution. Use integrated experiments to improve the incomplete definition. This does not guarantee complete causal consistency, convergence or automatic detection of unknown phenomena.

These are four readings of existing principles, not four new subsystems. S1 and S2 are particularly intertwined: identifying what a transformation must preserve requires knowing whether it changes reality or merely its expression. S3 then determines who maintains the distinction; S4 limits the guarantees that can honestly be offered.

### Integrated discriminator for the next discussion

Use one persistent tree, on a planet, seen through a scale-changing portal. Change only observation resolution; then change its actual embedding; then allow a fire to evolve while unobserved; finally revise its past via a timeline intervention. At each step ask: what established facts must survive, what physically changed, which model is responsible, and what detail need not exist explicitly? This single scenario stresses S1–S4 without inventing new primitives. Begin with observation alone; do not settle the other steps in advance.

### Audit scope and next closure priorities

Cross-reference pass covers the available cumulative Checkpoint 08 inventory and subsequent conversation, not the full historical research corpus or repository. Existing entries are retained even where superseded to preserve stable identifiers; tension references flag the relevant disagreements. The map is not validated by running a simulation. Start with S1/S2 as working hypotheses, then evaluate S3/S4 against the portal and catch-up counterexamples. Prepare POC specification only with explicit unresolved assumptions; do not quietly convert candidate mechanisms into commitments.


## Checkpoint 10 — Research-to-roadmap traceability (proposed)

17 December 2026. Source: entire Checkpoint 09 inventory, including closure ledger, tensions T01–T12 and synthesis S1–S4. Original entries retained. This is a manually assigned first-capability map, not an approved scope or evidence of passing tests. Under the 20 December boundary proposal, these stages describe whole-system research experiments, not allocation of responsibilities to the `usf-core` crate. Historical references to baseline contracts do not require promotion into the minimal core.

### Reading the matrix

Every row is considered in Stage 0 (C column); S is the first bounded specification decision, I the first minimal implementation, V the first substantive validation target. Later extensions are not implicitly complete. `opt` means candidate adoption contingent on evidence; `exp` means experiment, not a commitment to a solution; `—` means research/process only. For questions V means investigate or bound, not guarantee closure. Stage numbers: 0 research/specification; 1 baseline; 2 multiscale; 3 partial simulation; 4 Zones; 5 topology; 6 history; 7 mutable laws.


### Principles traceability

| ID | C | S | I | V | Rationale / boundary |
|---|---:|---:|---|---:|---|
| P01 | 0 | 0 | 1 | 1 | Baseline contract or research discipline; broaden in later slices. |
| P02 | 0 | 0 | 1 | 1 | Minimal executable domain model and bounded evolution; fidelity remains incremental. |
| P03 | 0 | 0 | 1 | 1 | Minimal executable domain model and bounded evolution; fidelity remains incremental. |
| P04 | 0 | 0 | 1 | 1 | Minimal executable domain model and bounded evolution; fidelity remains incremental. |
| P05 | 0 | 0 | 1 | 1 | Baseline contract or research discipline; broaden in later slices. |
| P06 | 0 | 1 | 2 | 2 | Shared scale, context and continuity; baseline identity/cadence anticipated at 0. |
| P07 | 0 | 0 | 1 | 1 | Minimal executable domain model and bounded evolution; fidelity remains incremental. |
| P08 | 0 | 0 | 1 | 1 | Minimal executable domain model and bounded evolution; fidelity remains incremental. |
| P09 | 0 | 0 | 1 | 1 | Minimal executable domain model and bounded evolution; fidelity remains incremental. |
| P10 | 0 | 1 | 2 | 2 | Shared scale, context and continuity; baseline identity/cadence anticipated at 0. |
| P11 | 0 | 0 | 1 | 1 | Minimal authored constraints and precedence; arbitrary granularity expanded at 7. |
| P12 | 0 | 0 | 1 | 1 | Baseline contract or research discipline; broaden in later slices. |
| P13 | 0 | 0 | 1 | 1 | Baseline contract or research discipline; broaden in later slices. |
| P14 | 0 | 0 | 1 | 1 | Baseline contract or research discipline; broaden in later slices. |
| P15 | 0 | 0 | 1 | 1 | Baseline contract or research discipline; broaden in later slices. |
| P16 | 0 | 0 | 1 | 1 | Baseline contract or research discipline; broaden in later slices. |
| P17 | 0 | 0 | 1 | 1 | Minimal executable domain model and bounded evolution; fidelity remains incremental. |
| P18 | 0 | 0 | 1 | 1 | Minimal executable domain model and bounded evolution; fidelity remains incremental. |
| P19 | 0 | 0 | 1 | 1 | Baseline contract or research discipline; broaden in later slices. |
| P20 | 0 | 1 | 2 | 2 | Shared scale, context and continuity; baseline identity/cadence anticipated at 0. |
| P21 | 0 | 1 | 2 | 2 | Shared scale, context and continuity; baseline identity/cadence anticipated at 0. |
| P22 | 0 | 1 | 2 | 2 | Shared scale, context and continuity; baseline identity/cadence anticipated at 0. |
| P23 | 0 | 1 | 2 | 2 | Shared scale, context and continuity; baseline identity/cadence anticipated at 0. |
| P24 | 0 | 0 | 1 | 1 | Baseline contract or research discipline; broaden in later slices. |
| P25 | 0 | 1 | 2 | 2 | Shared scale, context and continuity; baseline identity/cadence anticipated at 0. |
| P26 | 0 | 0 | 1 | 1 | Baseline contract or research discipline; broaden in later slices. |
| P27 | 0 | 0 | 1 | 1 | Baseline contract or research discipline; broaden in later slices. |
| P28 | 0 | 5 | 6 | 6 | Historical policy, branch scope and correction; ordinary conflicts handled earlier. |
| P29 | 0 | 2 | 3 | 3 | Deferred evolution and causal coverage; no completeness claim. |
| P30 | 0 | 0 | 1 | 1 | Baseline contract or research discipline; broaden in later slices. |
| P31 | 0 | 0 | 1 | 1 | Minimal authored constraints and precedence; arbitrary granularity expanded at 7. |
| P32 | 0 | 5 | 6 | 6 | Historical policy, branch scope and correction; ordinary conflicts handled earlier. |
| P33 | 0 | 0 | 1 | 1 | Baseline contract or research discipline; broaden in later slices. |
| P34 | 0 | 5 | 6 | 6 | Historical policy, branch scope and correction; ordinary conflicts handled earlier. |
| P35 | 0 | 1 | 2 | 2 | Shared scale, context and continuity; baseline identity/cadence anticipated at 0. |
| P36 | 0 | 0 | — | 0 | Methodological principle: cumulative integrated slices; scope change from all-at-once requires approval. |
| P37 | 0 | 1 | 2 | 2 | Shared scale, context and continuity; baseline identity/cadence anticipated at 0. |
| P38 | 0 | 1 | 5 | 5 | Connectivity-aware contracts early; exotic connectivity exercised later. |
| P39 | 0 | 3 | 4 | 4 | Embedding and Zone composition; distinguish representation changes earlier. |
| P40 | 0 | 3 | 4 | 4 | Embedding and Zone composition; distinguish representation changes earlier. |
| P41 | 0 | 3 | 4 | 4 | Embedding and Zone composition; distinguish representation changes earlier. |
| P42 | 0 | 3 | 4 | 4 | Embedding and Zone composition; distinguish representation changes earlier. |
| P43 | 0 | 0 | 4 | 4 | Bound computation at 1; energy-generating fictional paths at 4/5. |
| P44 | 0 | 1 | 5 | 5 | Connectivity-aware contracts early; exotic connectivity exercised later. |
| P45 | 0 | 5 | 6 | 6 | Historical policy, branch scope and correction; ordinary conflicts handled earlier. |
| P46 | 0 | 0 | 1 | 1 | Baseline contract or research discipline; broaden in later slices. |
| P47 | 0 | 2 | 3 | 3 | Deferred evolution and causal coverage; no completeness claim. |
| P48 | 0 | 1 | 2 | 2 | Shared scale, context and continuity; baseline identity/cadence anticipated at 0. |
| P49 | 0 | 0 | — | 0 | Human-led research method, no discovery subsystem. |

### Requirements traceability

| ID | C | S | I | V | Rationale / boundary |
|---|---:|---:|---|---:|---|
| R01.1 | 0 | 1 | 2 | 2 | Multiscale transition and contextual aggregation; preserve baseline state/identity interfaces. |
| R01.2 | 0 | 1 | 2 | 2 | Multiscale transition and contextual aggregation; preserve baseline state/identity interfaces. |
| R01.3 | 0 | 1 | 2 | 2 | Multiscale transition and contextual aggregation; preserve baseline state/identity interfaces. |
| R02.1 | 0 | 0 | 1 | 1 | Minimal baseline embodiment; broader cases and fidelity revisited at relevant later stages. |
| R02.2 | 0 | 0 | 1 | 1 | Minimal baseline embodiment; broader cases and fidelity revisited at relevant later stages. |
| R02.3 | 0 | 0 | 1 | 1 | Minimal baseline embodiment; broader cases and fidelity revisited at relevant later stages. |
| R02.4 | 0 | 0 | 1 | 1 | Two simple influence payloads suffice initially; other payload types later as needed. |
| R03.1 | 0 | 0 | 1 | 1 | Minimal baseline embodiment; broader cases and fidelity revisited at relevant later stages. |
| R03.2 | 0 | 0 | 1 | 1 | Minimal baseline embodiment; broader cases and fidelity revisited at relevant later stages. |
| R03.3 | 0 | 1 | 2 | 2 | Multiscale transition and contextual aggregation; preserve baseline state/identity interfaces. |
| R03.4 | 0 | 0 | 1 | 1 | Minimal baseline embodiment; broader cases and fidelity revisited at relevant later stages. |
| R03.5 | 0 | 0 | 1 | 1 | Minimal baseline embodiment; broader cases and fidelity revisited at relevant later stages. |
| R03.6 | 0 | 0 | 1 | 1 | Minimal baseline embodiment; broader cases and fidelity revisited at relevant later stages. |
| R03.7 | 0 | 0 | 1 | 1 | Identity independent of backend object in 1; real promotion/demotion in 2. |
| R04.1 | 0 | 0 | 1 | 1 | Minimal baseline embodiment; broader cases and fidelity revisited at relevant later stages. |
| R04.2 | 0 | 0 | 1 | 1 | Minimal baseline embodiment; broader cases and fidelity revisited at relevant later stages. |
| R04.3 | 0 | 0 | 1 | 1 | Minimal baseline embodiment; broader cases and fidelity revisited at relevant later stages. |
| R04.4 | 0 | 0 | 1 | 1 | Minimal baseline embodiment; broader cases and fidelity revisited at relevant later stages. |
| R04.5 | 0 | 0 | 1 | 1 | Minimal baseline embodiment; broader cases and fidelity revisited at relevant later stages. |
| R05.1 | 0 | 1 | 2 | 2 | Multiscale transition and contextual aggregation; preserve baseline state/identity interfaces. |
| R05.2 | 0 | 1 | 2 | 2 | Multiscale transition and contextual aggregation; preserve baseline state/identity interfaces. |
| R05.3 | 0 | 1 | 2 | 2 | Multiscale transition and contextual aggregation; preserve baseline state/identity interfaces. |
| R05.4 | 0 | 1 | 2 | 2 | Multiscale transition and contextual aggregation; preserve baseline state/identity interfaces. |
| R05.5 | 0 | 1 | 2 | 2 | Multiscale transition and contextual aggregation; preserve baseline state/identity interfaces. |
| R05.6 | 0 | 1 | 2 | 2 | Multiscale transition and contextual aggregation; preserve baseline state/identity interfaces. |
| R05.7 | 0 | 1 | 2 | 2 | Multiscale transition and contextual aggregation; preserve baseline state/identity interfaces. |
| R06.1 | 0 | 0 | 1 | 1 | Minimal baseline embodiment; broader cases and fidelity revisited at relevant later stages. |
| R06.2 | 0 | 0 | 1 | 1 | Minimal baseline embodiment; broader cases and fidelity revisited at relevant later stages. |
| R06.3 | 0 | 0 | 1 | 1 | Minimal baseline embodiment; broader cases and fidelity revisited at relevant later stages. |
| R06.4 | 0 | 0 | 1 | 1 | Minimal baseline embodiment; broader cases and fidelity revisited at relevant later stages. |
| R06.5 | 0 | 0 | 1 | 1 | Minimal baseline embodiment; broader cases and fidelity revisited at relevant later stages. |
| R07.1 | 0 | 0 | 1 | 1 | Minimal baseline embodiment; broader cases and fidelity revisited at relevant later stages. |
| R07.2 | 0 | 0 | 1 | 1 | Minimal baseline embodiment; broader cases and fidelity revisited at relevant later stages. |
| R07.3 | 0 | 0 | 1 | 1 | Minimal baseline embodiment; broader cases and fidelity revisited at relevant later stages. |
| R07.4 | 0 | 0 | 1 | 1 | Minimal baseline embodiment; broader cases and fidelity revisited at relevant later stages. |
| R08.1 | 0 | 0 | 1 | 1 | Minimal baseline embodiment; broader cases and fidelity revisited at relevant later stages. |
| R08.2 | 0 | 0 | 1 | 1 | Minimal baseline embodiment; broader cases and fidelity revisited at relevant later stages. |
| R08.3 | 0 | 0 | 1 | 1 | Minimal baseline embodiment; broader cases and fidelity revisited at relevant later stages. |
| R09.1 | 0 | 0 | 1 | 1 | Minimal baseline embodiment; broader cases and fidelity revisited at relevant later stages. |
| R09.2 | 0 | 0 | 1 | 1 | Minimal baseline embodiment; broader cases and fidelity revisited at relevant later stages. |
| R09.3 | 0 | 0 | 1 | 1 | Minimal baseline embodiment; broader cases and fidelity revisited at relevant later stages. |
| R09.4 | 0 | 0 | 1 | 1 | Minimal baseline embodiment; broader cases and fidelity revisited at relevant later stages. |
| R09.5 | 0 | 0 | 1 | 1 | Minimal baseline embodiment; broader cases and fidelity revisited at relevant later stages. |
| R10.1 | 0 | 1 | 2 | 2 | Multiscale transition and contextual aggregation; preserve baseline state/identity interfaces. |
| R10.2 | 0 | 1 | 2 | 2 | Multiscale transition and contextual aggregation; preserve baseline state/identity interfaces. |
| R10.3 | 0 | 1 | 2 | 2 | Multiscale transition and contextual aggregation; preserve baseline state/identity interfaces. |
| R10.4 | 0 | 1 | 2 | 2 | Multiscale transition and contextual aggregation; preserve baseline state/identity interfaces. |
| R11.1 | 0 | 0 | 1 | 1 | Minimal baseline embodiment; broader cases and fidelity revisited at relevant later stages. |
| R11.2 | 0 | 0 | 1 | 1 | Static conditional applicability in 1; local varying rules in 4; mutable definition in 7. |
| R12.1 | 0 | 0 | 1 | 1 | Minimal baseline embodiment; broader cases and fidelity revisited at relevant later stages. |
| R12.2 | 0 | 1 | 2 | 2 | Multiscale transition and contextual aggregation; preserve baseline state/identity interfaces. |
| R12.3 | 0 | 1 | 2 | 2 | Multiscale transition and contextual aggregation; preserve baseline state/identity interfaces. |
| R12.4 | 0 | 1 | 2 | 2 | Multiscale transition and contextual aggregation; preserve baseline state/identity interfaces. |
| R13.1 | 0 | 0 | 1 | 1 | Minimal baseline embodiment; broader cases and fidelity revisited at relevant later stages. |
| R13.2 | 0 | 0 | 1 | 1 | Minimal baseline embodiment; broader cases and fidelity revisited at relevant later stages. |
| R13.3 | 0 | 0 | 1 | 1 | Minimal baseline embodiment; broader cases and fidelity revisited at relevant later stages. |
| R13.4 | 0 | 0 | 1 | 1 | Minimal baseline embodiment; broader cases and fidelity revisited at relevant later stages. |
| R14.1 | 0 | 0 | 1 | 1 | Minimal baseline embodiment; broader cases and fidelity revisited at relevant later stages. |
| R14.2 | 0 | 1 | 2 | 2 | Multiscale transition and contextual aggregation; preserve baseline state/identity interfaces. |
| R14.3 | 0 | 1 | 2 | 2 | Multiscale transition and contextual aggregation; preserve baseline state/identity interfaces. |
| R14.4 | 0 | 0 | 1 | 1 | Minimal baseline embodiment; broader cases and fidelity revisited at relevant later stages. |
| R15.1 | 0 | 1 | 2 | 2 | In-memory continuity in 2; durable unload/reload and deviation storage in 3. |
| R15.2 | 0 | 1 | 2 | 2 | Multiscale transition and contextual aggregation; preserve baseline state/identity interfaces. |
| R15.3 | 0 | 1 | 2 | 2 | Multiscale transition and contextual aggregation; preserve baseline state/identity interfaces. |
| R15.4 | 0 | 2 | 3 | 3 | Partial simulation, elapsed-time reconstruction and bounded causal responsibility. |
| R15.5 | 0 | 2 | 3 | 3 | Partial simulation, elapsed-time reconstruction and bounded causal responsibility. |
| R15.6 | 0 | 1 | 2 | 2 | Multiscale transition and contextual aggregation; preserve baseline state/identity interfaces. |
| R15.7 | 0 | 1 | 2 | 2 | Multiscale transition and contextual aggregation; preserve baseline state/identity interfaces. |
| R16.1 | 0 | 1 | 2 | 2 | Multiscale transition and contextual aggregation; preserve baseline state/identity interfaces. |
| R16.2 | 0 | 1 | 2 | 2 | Multiscale transition and contextual aggregation; preserve baseline state/identity interfaces. |
| R16.3 | 0 | 1 | 2 | 2 | Multiscale transition and contextual aggregation; preserve baseline state/identity interfaces. |
| R16.4 | 0 | 1 | 2 | 2 | Multiscale transition and contextual aggregation; preserve baseline state/identity interfaces. |
| R16.5 | 0 | 1 | 2 | 2 | Multiscale transition and contextual aggregation; preserve baseline state/identity interfaces. |
| R16.6 | 0 | 0 | 1 | 1 | Minimal baseline embodiment; broader cases and fidelity revisited at relevant later stages. |
| R16.7 | 0 | 0 | 1 | 1 | Minimal baseline embodiment; broader cases and fidelity revisited at relevant later stages. |
| R16.8 | 0 | 0 | 1 | 1 | Minimal baseline embodiment; broader cases and fidelity revisited at relevant later stages. |
| R17.1 | 0 | 0 | 1 | 1 | Minimal baseline embodiment; broader cases and fidelity revisited at relevant later stages. |
| R17.2 | 0 | 0 | 1 | 1 | Minimal baseline embodiment; broader cases and fidelity revisited at relevant later stages. |
| R17.3 | 0 | 0 | 1 | 1 | Minimal baseline embodiment; broader cases and fidelity revisited at relevant later stages. |
| R17.4 | 0 | 0 | 1 | 1 | Minimal baseline embodiment; broader cases and fidelity revisited at relevant later stages. |
| R17.5 | 0 | 0 | 1 | 1 | Minimal baseline embodiment; broader cases and fidelity revisited at relevant later stages. |
| R17.6 | 0 | 2 | 3 | 3 | Partial simulation, elapsed-time reconstruction and bounded causal responsibility. |
| R18.1 | 0 | 0 | 1 | 1 | Single shared state in 1; multiple observers in 2; branches in 6. |
| R18.2 | 0 | 2 | opt | 3 | Candidate networking approach; validate only if multiplayer harness is selected. |
| R18.3 | 0 | 3 | 4 | 4 | Independent observer temporal progression; historical reunion revisited at 6. |
| R18.4 | 0 | 5 | 6 | 6 | At least two explicit historical policies as a test; full model coexistence remains open. |
| R18.5 | 0 | 5 | 6 | 6 | Branching, mutation and historical constraints; cross-branch links follow same-branch links. |
| R18.6 | 0 | 5 | 6 | 6 | Branching, mutation and historical constraints; cross-branch links follow same-branch links. |
| R18.7 | 0 | 5 | opt | 6 | Optional merge capability in source; stage 6 merge gate conditional on approved scope. |
| R19.1 | 0 | 2 | 3 | 3 | Partial simulation, elapsed-time reconstruction and bounded causal responsibility. |
| R19.2 | 0 | 2 | 3 | 3 | Partial simulation, elapsed-time reconstruction and bounded causal responsibility. |
| R19.3 | 0 | 5 | 6 | 6 | Branching, mutation and historical constraints; cross-branch links follow same-branch links. |
| R19.4 | 0 | 5 | 6 | 6 | Branching, mutation and historical constraints; cross-branch links follow same-branch links. |
| R19.5 | 0 | 5 | 6 | 6 | Branching, mutation and historical constraints; cross-branch links follow same-branch links. |
| R20.1 | 0 | 0 | 1 | 1 | Minimal baseline embodiment; broader cases and fidelity revisited at relevant later stages. |
| R20.2 | 0 | 0 | 1 | 1 | Minimal authored/procedural interleaving in 1; arbitrary granularity and history in 6/7. |
| R20.3 | 0 | 0 | 1 | 1 | Minimal baseline embodiment; broader cases and fidelity revisited at relevant later stages. |
| R20.4 | 0 | 0 | 1 | 1 | Static precedence in 1; runtime overrides in 7. |
| R20.5 | 0 | 0 | 1 | 1 | Baseline explicit conflict policy; destructive historical and programmable cases revisited at 6/7. |
| R20.6 | 0 | 0 | 1 | 1 | Minimal baseline embodiment; broader cases and fidelity revisited at relevant later stages. |
| R20.7 | 0 | 0 | 1 | 1 | Minimal baseline embodiment; broader cases and fidelity revisited at relevant later stages. |
| R21.1 | 0 | 5 | 6 | 6 | Branching, mutation and historical constraints; cross-branch links follow same-branch links. |
| R21.2 | 0 | 5 | 6 | 6 | Branching, mutation and historical constraints; cross-branch links follow same-branch links. |
| R21.3 | 0 | 5 | 6 | 6 | Branching, mutation and historical constraints; cross-branch links follow same-branch links. |
| R21.4 | 0 | 5 | 6 | 6 | Branching, mutation and historical constraints; cross-branch links follow same-branch links. |
| R21.5 | 0 | 5 | 6 | 6 | Branching, mutation and historical constraints; cross-branch links follow same-branch links. |
| R21.6 | 0 | 5 | 6 | 6 | Branching, mutation and historical constraints; cross-branch links follow same-branch links. |
| R22.1 | 0 | 5 | 6 | 6 | Branching, mutation and historical constraints; cross-branch links follow same-branch links. |
| R22.2 | 0 | 5 | 6 | 6 | Branching, mutation and historical constraints; cross-branch links follow same-branch links. |
| R22.3 | 0 | 5 | 6 | 6 | Merge target conditional on Q44/Q54 feasibility; no claim of automatic general merge. |
| R22.4 | 0 | 5 | 6 | 6 | Branching, mutation and historical constraints; cross-branch links follow same-branch links. |
| R22.5 | 0 | 5 | 6 | 6 | Branching, mutation and historical constraints; cross-branch links follow same-branch links. |
| R22.6 | 0 | 5 | 6 | 6 | Branching, mutation and historical constraints; cross-branch links follow same-branch links. |
| R22.7 | 0 | 5 | 6 | 6 | Branching, mutation and historical constraints; cross-branch links follow same-branch links. |
| R22.8 | 0 | 0 | 1 | 1 | Framework budgets from baseline; merge-specific gate at 6. |
| R23.1 | 0 | 1 | 2 | 2 | Multiscale transition and contextual aggregation; preserve baseline state/identity interfaces. |
| R23.2 | 0 | 1 | 2 | 2 | Multiscale transition and contextual aggregation; preserve baseline state/identity interfaces. |
| R23.3 | 0 | 1 | 2 | 2 | Multiscale transition and contextual aggregation; preserve baseline state/identity interfaces. |
| R23.4 | 0 | 3 | 4 | 4 | Independent observer temporal progression; historical reunion revisited at 6. |
| R23.5 | 0 | 0 | 1 | 1 | Canonical addressing and topology-facing contract; nontrivial geometry validated at 5. |
| R24.1 | 0 | 0 | — | 0 | Planning acceptance; earlier all-at-once/scale blocker wording requires explicit staged reinterpretation. |
| R24.2 | 0 | 0 | — | 0 | Planning acceptance; earlier all-at-once/scale blocker wording requires explicit staged reinterpretation. |
| R24.3 | 0 | 0 | 1 | 1 | Add a second toy domain without editing core contract; retest each stage. |
| R24.4 | 0 | 0 | — | 0 | Resolve or bound scale assumptions for first slice; original full-scale precondition requires user approval to supersede. |
| R25.1 | 0 | 0 | 1 | 1 | Canonical addressing and topology-facing contract; nontrivial geometry validated at 5. |
| R25.2 | 0 | 4 | 5 | 5 | Topology-aware transport, observation and disconnected regions; singular cases may remain experiments. |
| R25.3 | 0 | 4 | 5 | 5 | Topology-aware transport, observation and disconnected regions; singular cases may remain experiments. |
| R25.4 | 0 | 4 | 5 | 5 | Same-timeline spatial links at 5; cross-time/branch links at 6. |
| R26.1 | 0 | 3 | 4 | 4 | Zone transfer and composition; closed portal paths revisited at 5; zero-duration policy unresolved. |
| R26.2 | 0 | 3 | 4 | 4 | Zone transfer and composition; closed portal paths revisited at 5; zero-duration policy unresolved. |
| R26.3 | 0 | 3 | 4 | 4 | Zone transfer and composition; closed portal paths revisited at 5; zero-duration policy unresolved. |
| R26.4 | 0 | 3 | 4 | 4 | Zone transfer and composition; closed portal paths revisited at 5; zero-duration policy unresolved. |
| R26.5 | 0 | 3 | 4 | 4 | Zone transfer and composition; closed portal paths revisited at 5; zero-duration policy unresolved. |
| R26.6 | 0 | 3 | 4 | 4 | Zone transfer and composition; closed portal paths revisited at 5; zero-duration policy unresolved. |
| R26.7 | 0 | 3 | 4 | 4 | Zone transfer and composition; closed portal paths revisited at 5; zero-duration policy unresolved. |
| R26.8 | 0 | 3 | 4 | 4 | Zone transfer and composition; closed portal paths revisited at 5; zero-duration policy unresolved. |
| R26.9 | 0 | 0 | 2 | 2 | Explicitly separate observation and physical rescaling; full embedding transform in 4. |
| R26.10 | 0 | 3 | 4 | 4 | Zone transfer and composition; closed portal paths revisited at 5; zero-duration policy unresolved. |
| R27.1 | 0 | 3 | 4 | 4 | Zone transfer and composition; closed portal paths revisited at 5; zero-duration policy unresolved. |
| R27.2 | 0 | 3 | 4 | 4 | Zone transfer and composition; closed portal paths revisited at 5; zero-duration policy unresolved. |
| R27.3 | 0 | 3 | 4 | 4 | Zone transfer and composition; closed portal paths revisited at 5; zero-duration policy unresolved. |
| R27.4 | 0 | 4 | 5 | 5 | Topology-aware transport, observation and disconnected regions; singular cases may remain experiments. |
| R27.5 | 0 | 4 | exp | 5 | Investigate singular embedding; no obligation to realize it if incoherent. |
| R27.6 | 0 | 4 | 5 | 5 | Topology-aware transport, observation and disconnected regions; singular cases may remain experiments. |
| R27.7 | 0 | 4 | opt | 5 | Research distinction; full general relativity is not a mandatory POC capability. |
| R28.1 | 0 | 4 | 5 | 5 | Topology-aware transport, observation and disconnected regions; singular cases may remain experiments. |
| R28.2 | 0 | 5 | 6 | 6 | Branching, mutation and historical constraints; cross-branch links follow same-branch links. |
| R28.3 | 0 | 5 | 6 | 6 | Branching, mutation and historical constraints; cross-branch links follow same-branch links. |
| R28.4 | 0 | 0 | 1 | 1 | Canonical addressing and topology-facing contract; nontrivial geometry validated at 5. |
| R28.5 | 0 | 0 | 1 | 1 | Minimal baseline embodiment; broader cases and fidelity revisited at relevant later stages. |
| R29.1 | 0 | 4 | 5 | 5 | Topology-aware transport, observation and disconnected regions; singular cases may remain experiments. |
| R29.2 | 0 | 2 | 3 | 3 | Partial simulation, elapsed-time reconstruction and bounded causal responsibility. |
| R29.3 | 0 | 2 | 3 | 3 | Partial simulation, elapsed-time reconstruction and bounded causal responsibility. |
| R29.4 | 0 | 2 | 3 | 3 | Partial simulation, elapsed-time reconstruction and bounded causal responsibility. |
| R29.5 | 0 | 2 | 3 | 3 | Partial simulation, elapsed-time reconstruction and bounded causal responsibility. |
| R30.1 | 0 | 0 | 1 | 1 | Minimal baseline embodiment; broader cases and fidelity revisited at relevant later stages. |

### Candidate mechanisms traceability

| ID | C | S | I | V | Rationale / boundary |
|---|---:|---:|---|---:|---|
| C01 | 0 | 0 | opt | 1 | Candidate baseline mechanism; compare with alternatives, no automatic implementation obligation. |
| C02 | 0 | 0 | opt | 1 | Candidate baseline mechanism; compare with alternatives, no automatic implementation obligation. |
| C03 | 0 | 1 | opt | 2 | Candidate multiscale representation/transfer mechanism; adopt only if experiment warrants. |
| C04 | 0 | 0 | opt | 1 | Candidate baseline mechanism; compare with alternatives, no automatic implementation obligation. |
| C05 | 0 | 1 | opt | 2 | Candidate multiscale representation/transfer mechanism; adopt only if experiment warrants. |
| C06 | 0 | 0 | opt | 1 | Candidate baseline mechanism; compare with alternatives, no automatic implementation obligation. |
| C07 | 0 | 1 | opt | 2 | Candidate multiscale representation/transfer mechanism; adopt only if experiment warrants. |
| C08 | 0 | 1 | opt | 2 | Candidate multiscale representation/transfer mechanism; adopt only if experiment warrants. |
| C09 | 0 | 1 | opt | 2 | Candidate multiscale representation/transfer mechanism; adopt only if experiment warrants. |
| C10 | 0 | 0 | opt | 1 | Candidate baseline mechanism; compare with alternatives, no automatic implementation obligation. |
| C11 | 0 | 1 | opt | 2 | Candidate multiscale representation/transfer mechanism; adopt only if experiment warrants. |
| C12 | 0 | 1 | opt | 2 | Candidate multiscale representation/transfer mechanism; adopt only if experiment warrants. |
| C13 | 0 | 0 | opt | 1 | Candidate baseline mechanism; compare with alternatives, no automatic implementation obligation. |
| C14 | 0 | 0 | opt | 1 | Candidate baseline mechanism; compare with alternatives, no automatic implementation obligation. |
| C15 | 0 | 0 | opt | 1 | Candidate baseline mechanism; compare with alternatives, no automatic implementation obligation. |
| C16 | 0 | 0 | opt | 1 | Candidate baseline mechanism; compare with alternatives, no automatic implementation obligation. |
| C17 | 0 | 1 | opt | 2 | Candidate multiscale representation/transfer mechanism; adopt only if experiment warrants. |
| C18 | 0 | 1 | opt | 2 | Candidate multiscale representation/transfer mechanism; adopt only if experiment warrants. |
| C19 | 0 | 0 | opt | 1 | Candidate baseline mechanism; compare with alternatives, no automatic implementation obligation. |
| C20 | 0 | 0 | opt | 1 | Candidate baseline mechanism; compare with alternatives, no automatic implementation obligation. |
| C21 | 0 | 1 | opt | 2 | Candidate multiscale representation/transfer mechanism; adopt only if experiment warrants. |
| C22 | 0 | 2 | opt | 3 | Candidate partial simulation/reconstruction strategy; benchmark limitations. |
| C23 | 0 | 0 | opt | 1 | Candidate baseline mechanism; compare with alternatives, no automatic implementation obligation. |
| C24 | 0 | 0 | opt | 1 | Candidate baseline mechanism; compare with alternatives, no automatic implementation obligation. |
| C25 | 0 | 0 | opt | 1 | Candidate baseline mechanism; compare with alternatives, no automatic implementation obligation. |
| C26 | 0 | 0 | opt | 1 | Candidate baseline mechanism; compare with alternatives, no automatic implementation obligation. |
| C27 | 0 | 5 | opt | 6 | Candidate historical mechanism; policy-specific experiments, not mandated algorithms. |
| C28 | 0 | 5 | opt | 6 | Candidate historical mechanism; policy-specific experiments, not mandated algorithms. |
| C29 | 0 | 5 | opt | 6 | Candidate historical mechanism; policy-specific experiments, not mandated algorithms. |
| C30 | 0 | 2 | opt | 3 | Candidate partial simulation/reconstruction strategy; benchmark limitations. |
| C31 | 0 | 2 | opt | 3 | Candidate partial simulation/reconstruction strategy; benchmark limitations. |
| C32 | 0 | 5 | opt | 6 | Candidate historical mechanism; policy-specific experiments, not mandated algorithms. |
| C33 | 0 | 5 | opt | 6 | Candidate historical mechanism; policy-specific experiments, not mandated algorithms. |
| C34 | 0 | 5 | opt | 6 | Candidate historical mechanism; policy-specific experiments, not mandated algorithms. |
| C35 | 0 | 5 | opt | 6 | Candidate historical mechanism; policy-specific experiments, not mandated algorithms. |
| C36 | 0 | 5 | opt | 6 | Candidate historical mechanism; policy-specific experiments, not mandated algorithms. |
| C37 | 0 | 5 | opt | 6 | Candidate historical mechanism; policy-specific experiments, not mandated algorithms. |
| C38 | 0 | 5 | opt | 6 | Candidate historical mechanism; policy-specific experiments, not mandated algorithms. |
| C39 | 0 | 5 | opt | 6 | Candidate historical mechanism; policy-specific experiments, not mandated algorithms. |
| C40 | 0 | 5 | opt | 6 | Gameplay gating optional; computational safeguards independently required. |
| C41 | 0 | 4 | opt | 5 | Candidate topology/metric mechanism; early address contract does not commit to graph schema. |
| C42 | 0 | 4 | opt | 5 | Candidate topology/metric mechanism; early address contract does not commit to graph schema. |
| C43 | 0 | 3 | opt | 4 | Candidate Zone mechanism; test overlaps, boundaries and nonidentity paths. |
| C44 | 0 | 3 | opt | 4 | Candidate Zone mechanism; test overlaps, boundaries and nonidentity paths. |
| C45 | 0 | 3 | opt | 4 | Candidate Zone mechanism; test overlaps, boundaries and nonidentity paths. |
| C46 | 0 | 3 | opt | 4 | Candidate Zone mechanism; test overlaps, boundaries and nonidentity paths. |
| C47 | 0 | 3 | opt | 4 | Candidate Zone mechanism; test overlaps, boundaries and nonidentity paths. |
| C48 | 0 | 4 | opt | 5 | Candidate topology/metric mechanism; early address contract does not commit to graph schema. |
| C49 | 0 | 4 | opt | 5 | Candidate topology/metric mechanism; early address contract does not commit to graph schema. |
| C50 | 0 | 2 | opt | 3 | Candidate partial simulation/reconstruction strategy; benchmark limitations. |
| C51 | 0 | 2 | opt | 3 | Candidate partial simulation/reconstruction strategy; benchmark limitations. |
| C52 | 0 | 0 | — | 0 | Human-led experimental method, not engine functionality; ongoing. |

### Research questions traceability

| ID | C | S | I | V | Rationale / boundary |
|---|---:|---:|---|---:|---|
| Q01 | 0 | 0 | — | 0 | Review foundational premises; ongoing, not an engine feature. |
| Q02 | 0 | 0 | exp | 2 | Bound meaning/representation contract in Stage 0; full multiscale experiment in 2. |
| Q03 | 0 | 0 | exp | 2 | Bound meaning/representation contract in Stage 0; full multiscale experiment in 2. |
| Q04 | 0 | 0 | exp | 2 | Bound meaning/representation contract in Stage 0; full multiscale experiment in 2. |
| Q05 | 0 | 0 | exp | 2 | Bound meaning/representation contract in Stage 0; full multiscale experiment in 2. |
| Q06 | 0 | 0 | exp | 2 | Bound meaning/representation contract in Stage 0; full multiscale experiment in 2. |
| Q07 | 0 | 0 | exp | 1 | Bound baseline contract before coding; validate by integrated scenario; Q01/Q59/Q78 planning review at 0. |
| Q08 | 0 | 0 | exp | 1 | Bound baseline contract before coding; validate by integrated scenario; Q01/Q59/Q78 planning review at 0. |
| Q09 | 0 | 0 | exp | 1 | Bound baseline contract before coding; validate by integrated scenario; Q01/Q59/Q78 planning review at 0. |
| Q10 | 0 | 0 | exp | 1 | Bound baseline contract before coding; validate by integrated scenario; Q01/Q59/Q78 planning review at 0. |
| Q11 | 0 | 0 | exp | 1 | Bound baseline contract before coding; validate by integrated scenario; Q01/Q59/Q78 planning review at 0. |
| Q12 | 0 | 0 | exp | 2 | Bound meaning/representation contract in Stage 0; full multiscale experiment in 2. |
| Q13 | 0 | 0 | exp | 2 | Bound meaning/representation contract in Stage 0; full multiscale experiment in 2. |
| Q14 | 0 | 0 | exp | 1 | Bound baseline contract before coding; validate by integrated scenario; Q01/Q59/Q78 planning review at 0. |
| Q15 | 0 | 0 | exp | 2 | Bound meaning/representation contract in Stage 0; full multiscale experiment in 2. |
| Q16 | 0 | 0 | exp | 2 | Bound meaning/representation contract in Stage 0; full multiscale experiment in 2. |
| Q17 | 0 | 0 | exp | 1 | Bound baseline contract before coding; validate by integrated scenario; Q01/Q59/Q78 planning review at 0. |
| Q18 | 0 | 0 | exp | 1 | Bound baseline contract before coding; validate by integrated scenario; Q01/Q59/Q78 planning review at 0. |
| Q19 | 0 | 0 | exp | 1 | Bound baseline contract before coding; validate by integrated scenario; Q01/Q59/Q78 planning review at 0. |
| Q20 | 0 | 0 | exp | 1 | Bound baseline contract before coding; validate by integrated scenario; Q01/Q59/Q78 planning review at 0. |
| Q21 | 0 | 0 | exp | 1 | Bound baseline contract before coding; validate by integrated scenario; Q01/Q59/Q78 planning review at 0. |
| Q22 | 0 | 0 | exp | 1 | Bound baseline contract before coding; validate by integrated scenario; Q01/Q59/Q78 planning review at 0. |
| Q23 | 0 | 0 | exp | 1 | Bound baseline contract before coding; validate by integrated scenario; Q01/Q59/Q78 planning review at 0. |
| Q24 | 0 | 0 | exp | 1 | Bound baseline contract before coding; validate by integrated scenario; Q01/Q59/Q78 planning review at 0. |
| Q25 | 0 | 0 | exp | 2 | Bound meaning/representation contract in Stage 0; full multiscale experiment in 2. |
| Q26 | 0 | 0 | exp | 2 | Bound meaning/representation contract in Stage 0; full multiscale experiment in 2. |
| Q27 | 0 | 0 | exp | 7 | Separate definition and state in baseline; test runtime law mutation at 7. |
| Q28 | 0 | 0 | exp | 2 | Bound meaning/representation contract in Stage 0; full multiscale experiment in 2. |
| Q29 | 0 | 0 | exp | 1 | Bound baseline contract before coding; validate by integrated scenario; Q01/Q59/Q78 planning review at 0. |
| Q30 | 0 | 0 | exp | 1 | Bound baseline contract before coding; validate by integrated scenario; Q01/Q59/Q78 planning review at 0. |
| Q31 | 0 | 0 | exp | 1 | Bound baseline contract before coding; validate by integrated scenario; Q01/Q59/Q78 planning review at 0. |
| Q32 | 0 | 0 | exp | 2 | Bound meaning/representation contract in Stage 0; full multiscale experiment in 2. |
| Q33 | 0 | 0 | exp | 2 | Bound meaning/representation contract in Stage 0; full multiscale experiment in 2. |
| Q34 | 0 | 2 | exp | 3 | Deferred evolution and causal abstraction; test supported domain, not universal guarantee. |
| Q35 | 0 | 0 | exp | 2 | Bound meaning/representation contract in Stage 0; full multiscale experiment in 2. |
| Q36 | 0 | 0 | exp | 1 | Bound baseline contract before coding; validate by integrated scenario; Q01/Q59/Q78 planning review at 0. |
| Q37 | 0 | 0 | exp | 2 | Bound meaning/representation contract in Stage 0; full multiscale experiment in 2. |
| Q38 | 0 | 0 | exp | 1 | Bound baseline contract before coding; validate by integrated scenario; Q01/Q59/Q78 planning review at 0. |
| Q39 | 0 | 0 | exp | 1 | Bound baseline contract before coding; validate by integrated scenario; Q01/Q59/Q78 planning review at 0. |
| Q40 | 0 | 3 | exp | 4 | Zone/temporal divergence experiment; multiplayer reunion and path effects later. |
| Q41 | 0 | 5 | exp | 6 | Historical policy experiments; no universal merge/convergence claim. |
| Q42 | 0 | 2 | exp | 3 | Deferred evolution and causal abstraction; test supported domain, not universal guarantee. |
| Q43 | 0 | 5 | exp | 6 | Historical policy experiments; no universal merge/convergence claim. |
| Q44 | 0 | 5 | exp | 6 | Historical policy experiments; no universal merge/convergence claim. |
| Q45 | 0 | 5 | exp | 6 | Historical policy experiments; no universal merge/convergence claim. |
| Q46 | 0 | 2 | exp | 3 | Deferred evolution and causal abstraction; test supported domain, not universal guarantee. |
| Q47 | 0 | 5 | exp | 6 | Historical policy experiments; no universal merge/convergence claim. |
| Q48 | 0 | 5 | exp | 6 | Historical policy experiments; no universal merge/convergence claim. |
| Q49 | 0 | 5 | exp | 6 | Historical policy experiments; no universal merge/convergence claim. |
| Q50 | 0 | 5 | exp | 6 | Historical policy experiments; no universal merge/convergence claim. |
| Q51 | 0 | 0 | exp | 7 | Minimal conflicting claims in 1; historical cases in 6; generalized policy in 7. |
| Q52 | 0 | 5 | exp | 6 | Historical policy experiments; no universal merge/convergence claim. |
| Q53 | 0 | 5 | exp | 6 | Historical policy experiments; no universal merge/convergence claim. |
| Q54 | 0 | 5 | exp | 6 | Historical policy experiments; no universal merge/convergence claim. |
| Q55 | 0 | 0 | exp | 2 | Bound meaning/representation contract in Stage 0; full multiscale experiment in 2. |
| Q56 | 0 | 0 | exp | 2 | Bound meaning/representation contract in Stage 0; full multiscale experiment in 2. |
| Q57 | 0 | 0 | exp | 2 | Bound meaning/representation contract in Stage 0; full multiscale experiment in 2. |
| Q58 | 0 | 0 | exp | 5 | Topology/causal foresight in 0; baseline finite bounds, horizon experiment in 3, exotic validation in 5; Q77 remains open. |
| Q59 | 0 | 0 | — | 0 | Approve bounded Stage 1 specification; later stages revise it. |
| Q60 | 0 | 0 | exp | 5 | Topology/causal foresight in 0; baseline finite bounds, horizon experiment in 3, exotic validation in 5; Q77 remains open. |
| Q61 | 0 | 0 | exp | 2 | Bound meaning/representation contract in Stage 0; full multiscale experiment in 2. |
| Q62 | 0 | 3 | exp | 4 | Zone/temporal divergence experiment; multiplayer reunion and path effects later. |
| Q63 | 0 | 3 | exp | 4 | Zone/temporal divergence experiment; multiplayer reunion and path effects later. |
| Q64 | 0 | 3 | exp | 4 | Zone/temporal divergence experiment; multiplayer reunion and path effects later. |
| Q65 | 0 | 3 | exp | 4 | Zone/temporal divergence experiment; multiplayer reunion and path effects later. |
| Q66 | 0 | 3 | exp | 4 | Zone/temporal divergence experiment; multiplayer reunion and path effects later. |
| Q67 | 0 | 0 | exp | 4 | Bound zero-time feedback at baseline; test singular loops in 4/5 without presuming admissibility. |
| Q68 | 0 | 0 | exp | 5 | Topology/causal foresight in 0; baseline finite bounds, horizon experiment in 3, exotic validation in 5; Q77 remains open. |
| Q69 | 0 | 0 | exp | 5 | Topology/causal foresight in 0; baseline finite bounds, horizon experiment in 3, exotic validation in 5; Q77 remains open. |
| Q70 | 0 | 0 | exp | 5 | Topology/causal foresight in 0; baseline finite bounds, horizon experiment in 3, exotic validation in 5; Q77 remains open. |
| Q71 | 0 | 0 | exp | 2 | Bound meaning/representation contract in Stage 0; full multiscale experiment in 2. |
| Q72 | 0 | 0 | exp | 1 | Minimal canonical address independent of ECS in Stage 1; expand to subspaces in 5 and branches in 6. |
| Q73 | 0 | 5 | exp | 6 | Historical policy experiments; no universal merge/convergence claim. |
| Q74 | 0 | 0 | exp | 1 | Minimal transport interface in Stage 1; selective portal propagation in 5. |
| Q75 | 0 | 0 | exp | 2 | Bound meaning/representation contract in Stage 0; full multiscale experiment in 2. |
| Q76 | 0 | 2 | exp | 3 | Deferred evolution and causal abstraction; test supported domain, not universal guarantee. |
| Q77 | 0 | 0 | exp | 5 | Explicit blocker to universal horizon guarantee; Stage 3 validates fixed connectivity only; Stage 5 tests dynamic counterexample, resolution not presumed. |
| Q78 | 0 | 0 | — | 0 | Human review distinguishes framework gaps from missing domain knowledge throughout. |

Coverage: 52 C, 49 P, 78 Q, 156 R; 335 unique inventory IDs. Repeated Q39 closure-ledger mention is not a second question.


### Roadmap dependency review and stage gates

These are candidate whole-system gates for the roadmap, not a fully specified Stage 1 or a core API checklist. Stage 0 must settle bounded experimental contracts and acceptance oracles for the selected scope, not solve every future capability. The inherited regression suite is cumulative, although intentionally changed requirements may revise an earlier oracle with explicit research justification. Later stages are not approved merely because a first-validation column exists. The immediate field/core migration preserves the existing POC and does not claim to pass these research gates.

| Stage | Entry dependency | Proposed observable completion evidence | Deliberate non-goal |
|---|---|---|---|
| 0 | Existing research inventory and proposed roadmap | Every ID mapped; Stage 1 architecture, scenario oracle, resource envelope and assumptions reviewed; unresolved blocking decisions explicitly bounded | Solving all 78 research questions |
| 1 | POC scenario choices for location/time, state/definition, identity, field exchange, semantic authority, execution and errors bounded and reviewed | Whole-system evidence: two domain models interact via finite-speed influence; semantic feedback changes evolution; authored constraint and unsupported case have specified outcomes; identity survives backend representation replacement; execution remains bounded; new domain uses the experimental interfaces. Report B08 core portability separately. | Reusable runtime semantics inferred from a POC; actual multi-resolution hierarchy, catch-up, portals, time travel, arbitrary law mutation |
| 2 | Stage 1 regressions; shared scale and transfer semantics specified (Q04–Q06, Q32–Q37, Q55–Q57, Q61, Q71, Q75) | Two spatial levels coexist, context generates child, local change feeds parent, promote/demote round trip preserves established facts, two observers share truth, parameterized time progression works for selected models | Full 70-level performance, general player physical rescaling, durable deferred catch-up |
| 3 | Stage 2 transfer and continuity contract; defined error envelope for selected aggregate/catch-up models | Unloaded region catches up without per-tick replay; known off-screen source causes on-screen influence within expected arrival window; generated context and deviations survive reload; fixed-connectivity horizon bounded against declared evaluation interval | Guarantee against arbitrary unknown connectivity changes (Q77) |
| 4 | Stage 3 continuity; boundary admission/transfer, intrinsic-versus-embedded state, time model and conflict policies specified | Independent spatial/time transforms; nested and partial scalar overlap; entry/exit preserves intrinsic state modulo actual evolution; one matter and one field crossing; explicitly bounded feedback | Full metric-field relativity or general singular mappings |
| 5 | Stage 4 transformations; canonical address, traversal, topology invalidation and relevance contracts | Selective portal transport; remote observation including magnification requests appropriate detail; disconnected subspace; portal close has explicit occupancy policy; dynamic shortcut counterexample measured and limitations recorded | Universal discovery of omitted events, cross-history portal semantics before Stage 6 |
| 6 | Stage 5 topology; historical authority, branch identity, conflict and reconstruction policy approved | Whole-conglomerate branch creation; branch-local deviations; cross-branch traversal; two selected causal policies; one historical intervention and declared reconciliation outcome; merge experiment if approved | Guaranteed general merge, convergence, all temporal paradox models |
| 7 | State/definition separation inherited; permitted mutation and safe execution contracts specified | Runtime rule change; applicable state/context transition; conflicting definition resolved or rejected canonically; deliberately runaway model bounded by engine safeguards | Unrestricted untrusted Rust with guaranteed termination or physical completeness |

### Cross-stage obligations and sequencing corrections

The following obligations retain their whole-system research meaning. They constrain what an experiment must demonstrate, without assigning a universe, scheduler, topology or authority API to the minimal `usf-core` crate.

1. **Canonical fallback is not a Stage 7 invention.** P24, P33, R16.7–R16.8, R20.5–R20.7, Q38 and C24 imply a minimal domain-defined unsupported-case outcome and separate engine safety policy from Stage 1. Stage 7 generalizes mutable rule conflicts; Stage 6 applies historical policies. A fallback is not proof of causal consistency. An arbitrary native Rust callback cannot be forcibly bounded by a cooperative counter if it never yields; the admissible execution model must be specified or isolated, not promised.
2. **Identity precedes persistence.** P01, R03.5–R03.7, R09.5, Q23–Q24 and Q30 constrain Stage 1's public identity/state contract. Stage 2 tests replacement of representations and preservation of established facts; Stage 3 adds elapsed-time reconstruction and durable storage. A minimal in-memory replacement test in Stage 1 does not require full dematerialization. Persistence is not synonymous with serializing ECS entities.
3. **Causal ordering precedes causal coverage.** R02.3, R17.1–R17.4 and Q39 require Stage 1 to separate physical propagation, canonical time and computational ordering. Stage 3 introduces bounded coverage for selected models; Stage 5 challenges it with dynamically changing topology. Q77 remains unsolved; neither current aggregate coverage nor a finite-speed horizon implies discovery of every future shortcut.
4. **Topology precedes portals as a contract.** P38, P46, R25.1, R28.4–R28.5, Q57, Q72 and Q74 require a minimal canonical location/transport contract from Stage 1. It may have only one ordinary local space initially. The graph schema, coordinate charts and physical metric representation remain candidates (C41, C49). Stage 5 validates richer connectivity; Stage 6 adds branch-aware addresses. Bevy ECS and Transform are private machinery.
5. **Multiscale and partial simulation are coupled, not identical.** P20–P25, R15–R16, Q32–Q37 and Q46 suggest Stage 2 can test promotion/demotion with no elapsed time and bounded in-memory context, whereas Stage 3 must test evolution during absence. Stage 2's temporal scaling still requires models appropriate to elapsed duration. If a credible Stage 2 scenario cannot avoid deferred evolution, combine the two stages rather than inventing a misleading test.
6. **Zones depend on transfer but are not mere LOD.** P39–P43, R26 and Q61–Q67: a Stage 2 change in representation does not automatically alter physical embedding. Stage 4 introduces physical transformations and domain-specific crossing semantics. Basic bounds on feedback belong to Stage 1, not just Stage 4. A passive invertible coordinate mapping by itself does not create physical energy; intentional nonconservative laws are allowed.
7. **Branching and geometry are not symmetrical by assumption.** P45/R28.1–R28.3 distinguish subspaces from entire temporal conglomerates. Same-timeline links precede cross-history links; temporal branching and correction propagation are different issues (Q73). Stage 4's simple time-rate difference is not equivalent to historical mutation or full relativity.
8. **World existence and generation have staged obligations.** P08, P23, P48, R10, R15 and Q75: the baseline must establish reality without requiring a player, using simple generation; Stage 2 introduces shared scale context/default representation, Stage 3 adds aggregate/deferred evolution. The no-player human-scale default is a configurable Loo Cast premise, not proven optimal global coverage.
9. **Canonical truth and semantic authority must meet early.** P11–P14, P30–P31, R08, R09, R20, Q19/Q21/Q24/Q51: baseline tests need a defined distinction between established state and recomputable classification, and a simple precedence policy. General conflict policies, arbitrary granular histories and rule mutation are later extensions, not evidence that these entire requirements are satisfied in Stage 1.
10. **Methodology is not engine behaviour.** P36/P49, R24/R30, C52, Q59/Q78: human-led research and integrated experiments; no automated theory-discovery subsystem. The earlier first-POC all-foundations requirement and explicit full-scale blockers (R24.2/R24.4) need a deliberate scope revision for cumulative slices. Do not silently overwrite the historical record.

### Synthesis and tensions traceability

| Source | First discriminating experiment | Later pressure test / unresolved limitation |
|---|---|---|
| S1; T01/T02 | 1: retain established semantic facts and identity on backend replacement; 2: scale round trip | 3: statistical reconstruction; 4: actual embedding changes; 6: authorized historical revision |
| S2; T03/T04 | 1: local canonical address and domain transport contract; 2: representation vs characteristic scale | 4: Zone embedding; 5: portal paths, geometry, relevance |
| S3; T05/T09/T12 | 1: competing/complementary model contributions; 2: parent-child feedback | 3: causal coverage; 5: omitted topology-changing events; convergence not guaranteed |
| S4; T07/T08/T10 | 1: explicit fallback, conflicting facts and bounded execution | 4/5: amplification; 6/7: historical and rule conflict; physical failure distinct from software failure |
| T06/T11 | 6: global branch membership vs local correction, bounded merge scenario | General merge completion and correction extent remain unresolved; no guarantee of convergence |

### Proposed Stage 1 minimum integrated scenario catalogue

Use one finite ordinary spatial region, one shared history, fixed representational scale, a fixed computational cadence, and simplified authored rules. No particular graph, storage, field grid, ECS or scheduler schema is committed. A second domain should be added through the same experimental interfaces; it need not be an elaborate physical model. Use explicit expected values/tolerances after choosing the toy rules. These are whole-system scenario outlines, not executable tests or guarantees of the minimal core. The gravity POC currently traverses Scale 0 only; that behavior does not prove these broader scenarios.

| ID | Scenario and initial acceptance oracle | Anchors |
|---|---|---|
| B01 | Universe generation without observers: authored seed/context produces a small region, a persistent identified structure, field state and initial semantic classification. Advance without a player; state changes under rules. | P08/P16/P48; R03.1/R11.1/R09.1; Q24/Q75 |
| B02 | Field-mediated interaction: a source emits an influence, a second model responds only after the declared propagation interval; changing execution order must not create an earlier arrival. | P03/P04/P26; R02.1–R02.3/R17.1–R17.4; Q08/Q39 |
| B03 | Semantic feedback: quantitative change triggers a classification dependent on previous state; that classification changes the next evolution rule. Preserve authoritative semantic state across backend replacement. | P12–P14; R09.1–R09.5; Q21/Q23/Q24 |
| B04 | Responsibility: two complementary contributions compose; an alternate model for the same contribution is not counted twice. Change selected domain model without changing public reality identity. | R01.3/R04.1–R04.5/R06.3–R06.5; Q07/Q08/Q12 |
| B05 | Continuity: replace a computational representation of the same identified actor at the same scale/time; established facts unchanged, no duplicated influence or accidental destruction. | P01/P19; R03.5/R03.7/R13.3/R14.3; Q02/Q30 |
| B06 | Canonical precedence and fallback: an authored constraint wins under the chosen policy; out-of-domain input produces a specified representable anomaly or rejection. Deliberately conflicting claims produce a resolved/rejected outcome, not two simultaneous truths. | P11/P24/P30/P33; R08.2/R16.7/R20.1–R20.7; Q19/Q38/Q51 |
| B07 | Bounded evolution: cyclic influence or excessive requested work encounters a defined computation limit; engine remains usable and exposes failure independently of physical semantics. Use finite cooperative models initially unless stronger isolation is designed. | P07/P33/P43; R22.8; Q38/Q67 |
| B08 | **Whole-system/backend experiments:** exercise B01–B07 through experimental interfaces without passing Bevy entities/components/transforms; compare a reference backend with a Bevy adapter and add a second toy model through the same extension contracts. **Core and runtime-integration portability check:** a consumer without Bevy uses typed Fields and the backend-neutral runtime API; only addresses need `Ord`, values need no ordering or Bevy resource bounds, and concrete Bevy bounds remain in the POC adapter. Inspect dependencies and API as well as exercising the contracts. | P15/P46; R14.1/R24.3/R28.4–R28.5; Q31/Q74 |

B08 keeps its original ID, with two independently reported results. The Core and runtime-integration portability check includes the deliberately narrow runtime host interface: backend-neutral identity, observation snapshots, state field replacement, step and reset. It does not establish a general scheduler, backend equivalence, propagation, semantic authority, or whole-system behavior, and cannot close B01–B07.

### Stage 0 decisions for whole-system Stage 1 experiments

These decisions remain open for the integrated experiments. They do not block running the existing POC through the separate runtime integration API; they constrain whether that seam should grow or acquire broader semantics.

- Specify an address and time contract sufficient for one space/history without defining future topology prematurely (Q57/Q72/Q74).
- Define the minimum established state, semantic authority, and logical identity that survive backend replacement; pick a concrete storage model to experiment with, not an ontological commitment (Q02/Q09/Q19/Q21/Q23/Q24/Q30/Q33).
- Specify how domain models declare applicability, contributions, access and execution responsibilities; choose a concrete composition/conflict policy for the toy domains (Q07/Q08/Q12/Q31/Q36/Q39).
- Specify field influence transfer, physical ordering and time advancement at baseline; distinguish eventual richer temporal semantics (Q03/Q11/Q28/Q39).
- Specify fallback and execution safeguards, model admissibility, and a measured resource envelope for the selected scenario (Q38/Q67).
- Decide whether baseline scale interfaces require numeric scale context or only a bounded opaque context; specify what an ordinary observation change means for the first two stages without claiming to have solved general physical zoom (Q04/Q05/Q55/Q56/Q61/Q71/Q75).
- Ratify the revised POC boundary (P36/R24.2/R24.4/Q59): all baseline responsibilities integrated, exotic capabilities deferred with explicit foresight; no claim that the first slice proves the full architecture.

### B08 whole-system comparison — experiment design, 22 December 2026

This is a bounded evidence plan, not an architecture selection. It follows B08/P46/R28.5 and changeset items 1.3, 7.1–7.8, and 9.1–9.10. It does not declare Bevy foundational or require a general USF participant framework.

#### What the repository currently proves

- `crates/content/usf-poc/src/kernels/gravity.rs` is a pure Rust gravity Kernel over the backend-neutral `FieldRead` contract and source positions.
- `crates/content/usf-poc/src/fields/{mass.rs,gravity.rs}` keep PointMass Phenomena, the exact scalar mass Field, and the computed vector gravity Field separate.
- `crates/integrations/usf-bevy-host/src/` owns the generic Bevy host, including typed Phenomenon and Field storage plus scale traversal. POC-authored gravity evolution and orbital coordination remain in `crates/content/usf-poc`; the `usf-gravity-runtime-adapter` adapter registers them through that host.
- `crates/integrations/usf-runtime-workbench-api/examples/non_bevy_consumer.rs` is a current runnable consumer of the Core and runtime API without Bevy. It authors and samples a Field whose address is `Vec<f64>` and whose value is `Rc<Cell<f64>>`, constructs Core Phenomenon and Semantic-State values, then instantiates, steps, observes, and resets a runtime definition. Its dependency tree contains only `usf-runtime-workbench-api` and `usf-core`. This demonstrates actual use of the neutral contracts without `Ord`, `Send`, `Sync`, or Bevy bounds; it does not demonstrate a shared content extension contract across independent hosts.
- `crates/integrations/usf-gravity-runtime-adapter/examples/ecs_entity_gravity.rs` stores stable IDs and physical state on separate Bevy entities, discovers Mass Field contributors through an ECS relationship, and matches eight ticks of selected Phenomenon state plus three computed gravity Field samples per tick to a plain Rust reference. That example still proves one adapter mapping only; the separate `definition_backend_comparison.rs` below is the current same-definition host comparison.
- `crates/integrations/usf-gravity-runtime-adapter/examples/definition_backend_comparison.rs` sends the same `GravityDefinition` to a direct Rust reference loop and the Bevy `GravityPoc`. Over 240 ticks it compares every Phenomenon's identity/physical state, the orbital Semantic-State value, and two computed gravity Field probes. This closes the first bounded same-definition host comparison for the existing gravity content; it is not an independent physics implementation or a reusable host contract. `GravityPoc` still registers through Bevy-specific context, and the direct loop has its own manually authored stepping and sampling adapter.
- An independent scalar oscillator and the `OscillatorDefinition` comparison existed only in removed integration tests. They are historical probes, not current executable evidence. B08's neutral-boundary second-model gate remains open.

#### Candidate execution arrangements to compare

| Arrangement | What it tests | What it must not be mistaken for |
|---|---|---|
| Pure-Rust reference runner | A minimal direct executor for one selected Universe Definition, using the same domain algorithms and stable IDs but no Bevy types. | A fully independent physics implementation; numerical code should be shared so the comparison isolates host mapping. |
| Bevy typed-collection host | The existing resource-per-Phenomenon-type arrangement, with POC-defined schedule and system access. | Evidence that the host provides dynamic authored participant relations or general authority. |
| Bevy entity/relationship host | The example's separate entity/component state and authored Field membership, expanded to the same multi-tick oracle. | Evidence that one Entity equals one USF concept, that `ChildOf` supplies scale/domain semantics, or that Bevy Entity is public identity. |

A neutral content boundary is a candidate only if both hosts can consume the same authored initial state, Field/Kernel/model declarations, and transition requests without passing Bevy types. The experiment must report the adapter code needed to make that true; do not silently make a new runtime API trait the answer before the comparison.

#### Source-grounded Core/Bevy comparison — current evidence, not a decision

The current package and trait boundaries make the alternatives concrete:

| Placement | What the current repository evidence supports | Cost or unresolved requirement from the changeset |
|---|---|---|
| Backend-neutral Core contracts; Bevy owned by a separate host adapter | `usf-core` is Bevy-free and exposes Field identity/sampling (`FieldId`, `FieldInstance<R>`, `FieldRead`), Phenomenon identity/state (`PhenomenonId`, `Phenomenon<T>`), and Semantic-State identity/value (`SemanticStateId`, `SemanticState<T>`). The generic Bevy host is a separate `usf-bevy-host` package. The authored `usf-poc` package now depends only on Core; Bevy and runtime API integration live in `usf-gravity-runtime-adapter`. Stable USF IDs remain distinct from ECS handles. The runnable `usf-runtime-workbench-api` consumer example constructs and uses all three Core contracts with deliberately weakly bounded Rust types and has no Bevy dependency. | The `definition_backend_comparison` example runs the same POC `GravityDefinition` in a direct Rust loop and through the Bevy adapter. The general `UniverseDefinition::instantiate()` trait still chooses one `UniverseState`; there is no neutral executor extension contract or second content model running through both hosts. Typed identity/value contracts do not establish cross-domain association, behavior composition, or authority. |
| Bevy as a foundational Core substrate | Bevy Systems, typed queries/resources, and per-Phenomenon entities already provide useful POC execution and state-access mechanisms. The production POC keeps ECS entities private and preserves `PhenomenonId` as logical identity; the POC's Semantic State uses a separate typed Core identity/value contract, not Bevy Entity. | Putting Bevy in Core would not by itself define authored cross-domain relationships, behavior composition, authority, or the distinct meanings of Fields, Kernels, Classifiers, Phenomena, and Semantic State. P46/R28.5 still prohibit making `Entity`, `Transform`, or ECS topology public canonical ontology. A private/public split and non-Bevy path would still require explicit design, and the changeset asks for those distinctions to be enforceable rather than conventional. |
| Bevy privately beneath neutral public contracts | Preserves a Bevy-free vocabulary and could let a host use ECS internally. Existing private logical-ID-to-entity mapping is a small example of this technique. | That mapping is currently POC-local, not an execution adapter for a shared Definition. A second host and independent model require additional contracts and conversion code; the oscillator probe exposes separate host glue. It is not yet known whether the neutral layer would reduce or merely relocate duplication. |
| Separate host integrations without a shared execution contract | Matches today's concrete shape: authored `GravityPoc` builds a Bevy host; plain reference loops are experiments. This avoids claiming backend substitution that the API does not provide. | Does not satisfy the long-term replaceable-execution aim on its own. It may preserve the most flexibility if integration costs remain lower than a generic host contract, but that is not established by current examples. |

These are not mutually exclusive at every layer: backend-neutral Field, Phenomenon, and Semantic-State identity/value contracts can coexist with a Bevy-owned runtime adapter, while a future private Bevy substrate remains open. The key distinction is between (a) a Core consumer that can compile and use those contracts without Bevy, (b) a single Definition whose executable content is host-independent, and (c) two independent hosts that run that Definition. The runnable `usf-runtime-workbench-api` consumer example demonstrates (a) at the small-contract level. The `definition_backend_comparison` example demonstrates a bounded version of (b): the same POC `GravityDefinition` is interpreted by a direct Rust loop and by `usf-gravity-runtime-adapter`. No reusable runtime contract demonstrates (c) for arbitrary content. This evidence does not settle the foundational-ECS question by itself; the scoped placement decision below records the current conclusion. The next B08 step remains the second-model extension and continued inspection of adapter responsibilities, not inference from dependency graphs alone.

#### Interim Core/Bevy placement decision — 22 December 2026

Keep Bevy outside USF Core and in the runtime integration layer for the present architecture. Core's Field, Phenomenon, Kernel, Classifier, and Semantic-State contracts compile without ECS types or Bevy storage/thread-safety bounds. A no-Bevy consumer exercises those contracts, and the authored POC content now has a Core-only dependency. By contrast, the Bevy host supplies concrete scheduling, typed ECS storage, and relationships that the POC adapter uses without making `Entity` the logical identity. The same-definition gravity comparison shows that this adapter can run the existing content while preserving the compared state and Field samples; it does not show that Bevy concepts are required to express the content's semantics.

This is a placement decision for the current Core/POC boundary, not a claim that USF must remain backend-neutral forever. Making Bevy foundational now would add ECS/resource constraints without a demonstrated semantic contract that needs them, while moving it into Core would contradict the independently usable content boundary already exercised. Reconsider the placement if an independently authored multi-domain scenario demonstrates a shared ECS participant/integration contract that materially clarifies Fields, Phenomena, Semantic State, mechanism communication, or authority. B08's host-interchange and independent-model gates remain open, so this decision does not claim whole-system portability or close changeset 1.3.

#### Small acceptance run

1. **Done for the existing gravity content:** the same `GravityDefinition` runs for 240 ticks in the direct loop and Bevy host. Every tick compares identities, positions, velocities, the full orbital Semantic-State projection, and two computed gravity Field samples at a `1e-10` tolerance. Both state and Field errors were exactly zero. The initial relation selects only Mass A and B; a third live PointMass remains a non-source target. Both hosts use the same domain solver/coordinator, so the result isolates host mapping/storage/scheduling rather than independent physics.
2. **Partial:** the same third Phenomenon is excluded from Field membership while remaining live and advancing as a target. This checks selected-source consistency and identity retention. The example does not exercise runtime relation mutation or a failed update and therefore does not compare failure-atomicity.
3. **Partial:** `crates/integrations/usf-gravity-runtime-adapter/examples/second_model_backend_comparison.rs` runs an authored scalar oscillator state and evolution rule in a direct loop and through the typed Bevy host, without editing Universe implementation. It proves the existing typed host accepts a second Phenomenon state type. It does not yet use one shared neutral execution extension contract across the gravity and oscillator definitions; their host glue remains separate.
4. **Done at the narrow contract level:** `cargo run --locked -p usf-runtime-workbench-api --example non_bevy_consumer` exercises Core Field, Phenomenon, Semantic-State, and runtime API contracts; `cargo tree --locked -p usf-runtime-workbench-api` confirms that the package graph contains no Bevy. This remains separate from whole-system equivalence and does not prove that the same authored content can run through independent Bevy and non-Bevy hosts.

#### Evidence and decision criteria

Record, for each host, the public/content-facing contracts, adapter-only code, identity mapping, relation representation, state-access/evolution ordering, failed-transition behavior, model-authoring changes, and use of Bevy Systems, Queries, Relationships, Messages, Observers, and lifecycle APIs where each is relevant. Compare correctness and clarity rather than LOC alone. Treat ECS access conflicts as execution-safety evidence, not proof of semantic authority. Treat typed Rust composition as compile-time evidence, not proof of dynamically established runtime relations.

The current implementation uses backend-neutral Core with a separate Bevy runtime adapter, preserving stable Phenomenon identity independently of ECS handles and keeping public topology/representation meaning outside Bevy primitives. The same-definition gravity comparison and narrow no-Bevy consumer check support that placement for the current POC. The second-model extension through a shared neutral executor contract and the failed-transition comparison remain open. Changeset 1.3 remains Partial/open; B08 whole-system comparison is in progress, not complete.

### Repository evidence review — 20 December 2026 (historical checkpoint)

The implementation ownership described in this checkpoint predates the 21 December extraction documented in “Current implementation evidence” at the top of this map. Its runtime/graph placement claims are superseded; retain the entries below as historical behavior and research evidence only.

This review records the pre-migration implementation at `6719e14` and its workspace-test evidence for one narrow POC, not closure of the research IDs above. At that checkpoint `usf_core::runtime::Universe`, `SpatialScale`, domains and Bevy resource integration still resided in `usf-core`. Commits `656f03b` and `653085a` subsequently moved runtime and scale ownership into `usf-poc` and retained typed fields in the core; this does not establish broader USF runtime semantics.

- `crates/content/usf-poc/src/gravity.rs` now treats the gravity sources and integrated bodies as a collection. Empty, one-body and multi-body cases have explicit behavior; invalid settings, invalid records, duplicate POC IDs, non-finite samples and arithmetic overflow return errors. The model uses softened Newtonian acceleration and velocity-Verlet. All sources are sampled in the same update, so finite-speed causal propagation remains unimplemented (P03, P26, R02.3, R17.1–R17.2).
- The default scene still begins with Mass A and Mass B. The runtime adapter can add and remove other point-mass records; Mass A and Mass B are protected. New IDs are monotonic within a workbench session and are not reused after deletion. Scene edits update live `PointMasses` values and reset inputs; create/remove also keep the display hierarchy synchronized. Reset restores those inputs and clears motion. This is a local POC rule, not a general Phenomenon lifecycle or authority contract (P01, R03.5–R03.7, R10.4, R11.1, Q09, Q24, Q30).
- The runtime workbench still uses an explicit typed POC adapter. Its hierarchy is a display relation maintained alongside the active mass records; it does not define generative parentage. The shared runtime shell shows the adapter's current computed gravity sample, with selected scale, exact 3D location, and structured value, in its persistent Inspector; mass editing and the radar remain POC-specific. A changed viewpoint or scale requests a repaint so the inspector refreshes its snapshot. The Definition page shows active and draft gravity settings side by side and applies the draft by resetting the POC instance; it also displays this build's read-only composition provenance. There is still no general Definition snapshot or command contract, reflection registry, semantic-state model, or multi-field access contract, and runtime inspection is not live graph editing (R02.4, R09, R10, R14, R24.3).
- Runtime navigation reads the scale range from the active `Universe` definition without materializing a list. This API moved with the runtime into `usf-poc`; scale enumeration is not a minimal core guarantee. Field discovery and projections remain adapter-authored, so the existing behavior addresses only the scale-range drift risk; it does not establish a general runtime inspection contract (R05, R14.1–R14.2, R24.3).
- Compile-time Rust composition remains a POC-scoped experiment, not a settled USF abstraction. The graph binds initialization and ticking to the same named `FieldKey` type and passes `Vec<PointMass>` through a value connection into the field initializer. Configured Rust signatures select real authored adapter paths with different typed sockets; validation, editor display, ordering, and code generation share the resolver. Changing a configuration retains incompatible saved wires for repair. The POC keeps the `scene` configuration, while the workbench can switch the source node to a `provided` signature with a required `Vec<PointMass>` input and an additional `usize` output. This distinguishes build-time socket presence from a Rust `Option<T>` value, which remains a required typed input. The `egui-snarl` canvas now puts configuration selection and effective field-access rows on the nodes themselves; the rows show each port's declared type, domain, access mode, and shared field-binding ID. Value pins remain typed wires, and field bindings remain separate state relationships. A collapsible Rust preview calls the same generator as the POC build and is hidden behind validation errors when the graph is invalid; it displays a body fragment, not a complete module. The saved POC composition graph remains authoritative for this experiment and stores stable named ports, while node positions live in editor metadata keyed by node ID. The compile-time executable uses eframe 0.36 to match the canvas crate; the runtime workbench remains on 0.38.1. Unit granularity (function, source block, module/type), optional-input fallback policy, and broader build-time composition remain open (R02.4, R14, R24.3).
- The graph catalogue now uses `SpatialScale` as the address type for the POC adapter's scale-addressed field use. It is not a reusable USF core domain contract; typed initialization/update go through `FieldKey`, while graph and scale policy stay outside the core.
- `UniverseSeed` is recorded but does not affect the default state or evolution. The default masses are authored constants, so B01's seed-driven generation and classification scenario remains incomplete (P08, P16, R09.1, R11.1, Q24, Q75).
- The field has data at Scale 0 only. The configured Scale 0–35 range is traversed in reverse order, 35→0, as an explicit POC execution policy to preserve in migration. Scales 1–35 remain empty for this field; this does not establish universal emptiness or satisfy cross-scale transfer, aggregation, or parent-first generation requirements (R05, R10, R16, Q04–Q06, Q32–Q37, Q75).

The focused checks cover 3D field superposition, collection stepping, ID preservation, invalid input, overflow rejection, creation/removal/reset, field/hierarchy snapshot consistency, and runtime state-edit validation. These tests are evidence for the selected demo contract only. They do not validate semantic feedback (B03), complementary-model responsibility (B04), backend replacement continuity (B05), canonical conflict/fallback policy (B06), general computation limits (B07), or the whole-system/backend experiment in B08. Core remains Bevy-free and its Field API has passing portability tests; the runtime integration API has workspace compile/test evidence but does not establish the unresolved runtime semantics above. The N-body solver has no general workload cap and remains quadratic in body count. Graphical inspection was not performed because this environment has no X display.

### Verification and limitations

The mapping was checked programmatically for exact coverage of the original 335 unique P/R/C/Q IDs (49/156/52/78). Assignments are manually authored by semantic groups, with specific exceptions, rather than independently adjudicated 335 times; they need review, particularly entries spanning multiple stages. Stage counts show first validation targets only. Stage 7 appears small because most relevant contracts start earlier, not because mutable laws are simple. Tensions and synthesis proposals have separate cross-stage mapping above; historical closure notes are retained and used as context, not counted as new inventory IDs. This repository review does not cover the full five-year historical corpus. No research-map entry is declared solved by assignment or by the current POC. Stage 0 remains open. The revised `docs/USF-Stage-1-Proposal.md` retains the integrated scenario rationale and Rust-like flow as POC research, and now records the runtime integration seam separately from unresolved whole-system semantics. No research ID is closed by this scope clarification or by preserving the existing demo.

### Core/runtime boundary update — 20 December 2026 (superseded ownership snapshot)

The module-placement statements in this dated snapshot were superseded by the 21 December boundary pass above. Runtime host and exchange contracts now live in `usf-runtime-workbench-api`; graph tooling lives in `usf-rust-composition-graph`.

The user clarified that runtime tooling may mutate an instantiated Universe State, while only the comptime workbench mutates the Definition/graph. This superseded the earlier proposal that the Core contain no runtime concepts. At the time of this 20 December snapshot, the Core package defined opaque `PhenomenonId`, a minimal `Phenomenon` identity contract, `UniverseDefinition`/`UniverseState`, observation context and owned snapshots, plus field replacement and sequence-duplication state commands. The 21 December boundary pass moved the runtime host/exchange contracts to `usf-runtime-workbench-api`; at the time of that boundary pass, Core retained `PhenomenonId`/`Phenomenon` and content inventory. The historical runtime seam was backend-neutral, but was never a settled ontology, scheduler, storage model, semantic authority, or general definition mutation API.

`usf-poc` implements `GravityPoc` behind that seam. It keeps Bevy, scales, typed fields, gravity rules and POC hierarchy data locally; it projects Scale 0–35, `PointMasses`, hierarchy labels and samples from the computed gravitational field. Runtime field replacement validates record shape, IDs, numeric values and gravity computability, protects Mass A/B, and updates the live field and display hierarchy together. The authored reset scene remains separate from runtime edits; reset restores it. The generic runtime UI edits stored scalar/vector values and sequence records through Core commands; the POC allocates identity when a sequence item is duplicated. Its `main.rs` is the static POC selection seam. The comptime workbench consumes Core graph APIs and workbench-owned fixtures, with no POC dependency. Neither workbench UI nor POC content is a Core implementation detail.

The workspace passed `cargo check --workspace` and `cargo test --workspace` after this boundary change. These results validate compilation and the current adapter tests only. They do not validate alternate backends, state continuity across replacement, or any of the unresolved Stage 1 scenarios. UI behavior was not visually inspected in this headless environment.

### Runtime viewport and field-probe checkpoint — 21 December 2026 (pre-extraction ownership snapshot)

This checkpoint describes the UI/runtime behavior at that time. References below to probe transport, snapshot, and edit-command ownership in Core are superseded by the 21 December boundary pass: these host/exchange contracts now live in `usf-runtime-workbench-api`.

The runtime workbench's Universe page requests field samples through the Core observation contract and presents POC-computed gravity as vector and magnitude layers. The same viewport can show XY, XZ, YZ, or perspective 3D; camera/projection state and rendering stay workbench-owned, gravity evaluation stays POC-owned, and generic probe request/result transport stays in Core. The workbench owns an explicit probe-lattice configuration: a world-space volume or plane, center, extents, and bounded counts, defaulting to a 5×5×5 volume centered at the origin with half-extents 8. Probe locations are independent of camera, projection, viewport dimensions, and the separate single-point observation location. Lattice requests are demand-gated to visible computed-field views. Moving or resizing the viewport changes projection only; it does not change sample locations or computed values. Perspective mode draws a fixed world-space XYZ wire grid at the origin; orthographic modes draw coordinate-plane lines at world coordinate values with visible extent following the camera's world-space view. Masses can be selected and translated with an axis gizmo, with edits applied to the live State through a Core runtime command. Fields, Semantic State, and Phenomena now reuse world-canvas methods and keep their own source/selection controls; camera gestures change only each page's view state. Spatial methods are a statically compiled workbench catalog: each typed descriptor owns data-kind compatibility, defaults, settings UI, and rendering. This removes central per-method renderer and settings matches without claiming a public plugin-registration API. This is a concrete workbench interaction slice, not a Core field-visualization, camera, or editing API.

Probe locations carry field-defined dimensionality; the gravity POC requires three coordinates and returns a sample-local error for malformed probes or center locations. Explicit probe response correlation uses the pair `(field_id, probe_id)`, and individual sample failures do not invalidate the observation. The current POC exposes one computed field, so target-field selection is not part of this first contract. Probe IDs are a caller uniqueness precondition. Pixel measurements in the workbench (point radii, path strokes, selection and gizmo hit regions) are presentation affordances; vector endpoints, grid coordinates, trajectories, probe locations, and sampled values remain in world/source domains before projection. None of these choices resolves general scale/address semantics, observation semantics, state authority, editor command policy, or the open Stage 1 research scenarios (R05, R14, R24.3, Q04–Q06, Q55–Q61).

### Semantic orbit and trajectory checkpoint — 21 December 2026

The gravity POC now has a narrow, content-owned elliptic two-body representation. Its default equal-mass binary starts at x = ±1 with opposite y velocities ±0.5 for G = 1. The existing softened N-body integrator remains the active model until three consecutive valid elliptic states have been observed. At that tick boundary, elements are recomputed from the latest state and the POC changes to analytic Kepler propagation. The former zero-velocity radial fall remains a tested trajectory-only case.

When a third body is added, the POC ends the isolated pair model at that state-edit boundary, records its differential acceleration against pair mutual acceleration, and selects N-body immediately. The next update advances the full body collection. Because pair-mode entry is limited to exactly two bodies, this categorical handoff cannot flip-flop while the third body remains. If the N-body step fails, the current positions and velocities remain intact and that simulation tick does not advance. This is not a general multipair classifier or exact perturbed orbit solver. The workbench reports the active model, measured ratio, and reason.

The exact pair mode uses an unsoftened inverse-square field, and a sample exactly at a point source returns a local error. N-body mode continues to use the POC's existing softened law. Live edits to finite elliptic elements update the pair state around its barycenter and begin a new trajectory segment; invalid edits are rejected without changing the prior snapshot. Runtime scene edits do not rewrite the authored reset scene. The POC captures bounded history on simulation updates and returns history, future predictions, and ideal orbital geometry as three distinct generic trajectory kinds. Core carries only an owned observation DTO with phenomenon identity, time, world-space vector coordinates, segment, model label and kind; it does not calculate or persist paths.

The runtime workbench draws those path kinds in its existing 3D viewport and exposes orbital controls only while the POC reports active Kepler mode. This checkpoint does not close R09, Q21, Q23, Q24, or Q30 and does not settle a general Semantic State ontology, third-body arbitration among multiple pairs, precise perturbation tolerances, trajectory storage policy, or generalized field-law switching. It is POC evidence, not a reusable USF orbit abstraction.

**Historical ontology reminder from user review:** Phenomena, the concrete mass distribution/source state, the derived gravitational field, and semantic classifications are distinct layers. At the time of this orbit checkpoint, its snapshot still transported orbital semantic state through a `FieldSnapshot` projection. The 21 December field/Phenomenon implementation now projects Semantic State through its separate `semantic_states` channel, exposes PointMass properties through Phenomenon snapshots, and exposes mass/gravity through computed Field samples. The historical transport shape is retained here as evidence, not as the current ontology or projection. The wider ontology and Core ownership still need review.

### Proposed USF Core and POC changeset review — 22 December 2026

The current review is tracked in [`USF-Changeset-Checklist-Review.md`](USF-Changeset-Checklist-Review.md). It maps all 82 checked requirements in `USF-Proposed-Changeset.md`, records the uncheckboxed domain/integration principles, and separates the draft's A–D progressive POC scenarios from the living map's B01–B08 whole-system research scenarios. This is a working status assessment, not an approved architecture.

This review keeps three conclusions active:

1. **P46 and R28.5 constrain public ontology, not every internal dependency.** Bevy Entity/Transform and ECS relationships must not define public canonical identity, topology, position, or representation selection. Backend-neutral Core with Bevy in the POC adapter remains the provisional working direction based on source boundaries, the preserved identity model, and the runnable no-Bevy consumer. An internal Bevy substrate or mapping remains an option only if later B08 evidence shows meaningful benefit while the public contract/portability gates remain practical.
2. **B08 has two separate gates.** The same-definition gravity example compares a direct reference loop with the Bevy host, including orbital Semantic State and computed Field samples. It shares POC algorithms and includes hand-authored adapters; it does not cover rejected updates or a second model through one neutral execution extension. Separately, `non_bevy_consumer` currently runs Core/runtime contracts without Bevy, and its resolved dependency tree contains only `usf-runtime-workbench-api` and `usf-core`. This completes B08's narrow portability check, not whole-system backend interchange. Neither result alone settles the Core/Bevy boundary.
3. **The changeset is not a request for one Core abstraction per checklist row.** Existing evidence includes stable `PhenomenonId`, storage-independent Field sampling, concrete computed fields and gravity code, orbital classification, and a narrow backend-neutral runtime seam. Critical gaps concern authored cross-domain integration, duplicated quantitative/descriptive Phenomenon records, classifier/evolution responsibility, and explicit authority. These gaps must be consolidated through small integrated slices and justified contracts, not inventory expansion by default.

Use the changeset review as a repeatable checklist whenever source changes: revisit affected statuses, cite new implementation evidence, and re-check the relevant P/R/B map constraints. Do not mark a requirement met because a type or metadata entry shares its name, or treat a passing two-mass example as evidence for unrelated domain, scale, authority, or portability guarantees.

#### First production consolidation slice — Phenomenon source of truth

The POC now stores the live PointMass Phenomena once, in its existing POC runtime state. `GravityDefinition` no longer carries a second authored descriptive Phenomenon list, `GravityState` no longer keeps a parallel hierarchy collection, and `validate_and_replace` no longer rebuilds that collection after each accepted change. Observation derives the Universe grouping root and each PointMass snapshot (identity, type, label, parent and properties) from the current PointMass state. Runtime identity checks likewise consult the authoritative state only. The POC still protects Mass A/B and preserves monotonic IDs and candidate validation before publication.

This closes changeset item 2.2 for the current gravity POC and narrows a concrete continuity risk relevant to R03.5–R03.7, R10.4, R11.1, Q09/Q24/Q30, and B05. It does **not** make PointMass a generic USF storage rule, establish authored multi-membership, add arbitrary Phenomenon types, or settle Bevy's place in Core. Identity remains a stable public `PhenomenonId`; the POC's physical record still carries that ID, and the hierarchy shown by the workbench remains a derived grouping view.

Focused validation: `cargo +1.97.0 test --locked -p usf-poc` passed (44 unit tests and 7 integration tests), including a new regression that checks the hierarchy projection follows the live PointMass collection through creation and removal. The first run exposed missing imports in that regression; those were corrected before the passing run. Formatting was checked with `cargo +1.97.0 fmt --all -- --check` after applying rustfmt's four requested layout adjustments manually because rustfmt could not write to the repository. `git diff --check` also passed. This is scoped POC evidence, not proof of B05 continuity across backend replacement or B08 portability.

#### Second production consolidation slice — orbital responsibility boundary

The POC now has a public `OrbitalClassifier` whose state is limited to persistent three-tick recognition evidence. Its `observe` method returns a typed `ClassificationObservation` and optional `EllipticPairClassification`; it does not change Phenomenon state or select a numerical model. Candidate numerical advancement is in `orbital_evolution`, with separate N-body advancement, Kepler propagation, and element-to-state evaluation functions. `OrbitalCoordinator::prepare_step` returns the next masses and coordinator state as a candidate, without changing its current value; the POC system publishes both after preparation succeeds. `GravityState` continues to own trajectory history and builds history, prediction, and ideal-orbit geometry for observation.

This changes checklist 5.1 from **Missing** to **Partial**, and clarifies 4.6 as **Partial**. It reduces the classifier/evolution collision and adds an explicit candidate/commit boundary without claiming independent model selection, trajectory management, general Kernel evaluation/authority separation, or a reusable authority-transfer protocol. The classifier currently recognizes exactly one isolated elliptic pair; its public API is POC content-specific. The integration coordinator still determines model choice and packages Semantic State/time/segment changes into each candidate. The reviewed implementation preserves three-tick entry, third-body fallback after preparing a full N-body candidate, trajectory segment changes, and the existing runtime atomicity checks. Changeset items 5.2–5.7 and authority requirements remain open/partial as recorded in the checklist.

The review also sharpens an architectural limit: Bevy schedule ordering and a typed classifier result do not establish state-transition authority. No Core types were added. Any future general authority contract must earn its own slice from concrete competing or contributing mechanisms, with failure and handoff behavior made explicit.

#### Third production consolidation slice — semantic-state command boundary

Orbital parameter edits now use the runtime integration command `SetSemanticStateValue`, carrying a semantic-state definition ID, the subject Phenomenon identities from the snapshot, and the proposed semantic value. The POC verifies that those subjects still match the active orbital pair, validates the requested elliptic elements, prepares the linked physical and semantic transition, and publishes both together. `SetFieldValue` remains the Field channel; this POC rejects edits to its computed Fields. The semantic-state workbench builds the typed command from the semantic snapshot rather than disguising the state as a Field value.

This corrects a concrete cross-layer leak and better satisfies the changeset's separation among Phenomena, Fields, and Semantic State. It is an integration API change in `usf-runtime-workbench-api`, outside USF Core. The command's subject form is currently only a set of Phenomenon IDs, and POC validation only supports an active two-body orbital state. This does not settle the general association of Semantic State with relations, collections, or regions, nor establish general state authority. The corresponding test must reject stale or mismatched subjects and the old Field-command route without changing the prior snapshot.

#### Fourth production consolidation slice — derive inventory type names from Rust types

The POC definition inventory no longer spells its implementation, property, Field address, or Field value Rust types as independent strings. It derives those display names with `std::any::type_name::<T>()` from the concrete types used by the POC. This makes a Rust type refactor update the inspected inventory automatically and removes the manual type-name duplication called out in changeset item 9.9.

This remains descriptive inspection metadata: `type_name` is not a stable persistent identifier, does not prove that the declared dependency graph is what runtime code executes, and does not bind property names/descriptions or runtime projection to struct members. Item 9.9 therefore advances from **Missing** to **Partial**, not Met. The inventory still does not establish typed content composition or registration. No Core contract was added.

The inventory integrity regression now checks the reported PointMass, MassField, GravitationalField, GravityKernel, OrbitalClassifier, OrbitalSemanticState, and Vec3 property names against their concrete Rust types. This is a focused consistency check for the invariant being changed, not a general reflection system.

#### Fifth production consolidation slice — make the PointMass scale content-selected

The POC now declares `POINT_MASS_SCALE` as part of its gravity content and passes that scale when installing PointMass state. The Bevy host stores the selected scale with the live PointMass collection; reads and the evolution system use that recorded value instead of embedding an index-zero check in generic host code. The current gravity content still chooses Scale 0, and the exact two-body orbital law is selected only at that declared scale. A focused host regression installs PointMass state at Scale 2 and verifies that it is visible and evolves there.

This changes checklist 8.2 from Missing to **Met (POC host boundary)** and improves 8.3 to Partial. It does not define alternate or cross-scale Phenomenon representations, separate physical scale from execution order, or create a general mechanism applicability contract. Scale remains the POC's integer `SpatialScale`, and Scale 0 remains the authored gravity-scene choice. The change removes an infrastructure assumption without promoting a new Core abstraction.

#### Sixth production consolidation slice — exercise the narrow non-Bevy consumer path

`usf-runtime-workbench-api/non_bevy_consumer.rs` compiles as an independent integration-test target over the public `usf-core` and `usf-runtime-workbench-api` surfaces. It implements a computed `FieldRead` with a `Vec<f64>` address (no `Ord`) and an `Rc<Cell<f64>>` value (no `Send`, `Sync`, or `'static` requirement), then implements and uses `UniverseDefinition`/`UniverseState` through inventory, instantiate, step, observe, and reset. `cargo tree -p usf-runtime-workbench-api` confirms that the package depends only on `usf-core`; the Core and runtime API have no third-party dependency, with no Bevy dependency.

This is positive evidence for the narrow Core/runtime-integration portability portion of B08 and for keeping Bevy bounds in the POC adapter. It does not complete the entire portability claim: the consumer target is within the repository workspace, and it does not exercise every storage form or prove a replaceable production execution backend. The whole-system/reference-versus-Bevy B08 experiment remains **not done**, including the second authored toy model; B08 must continue to report these gates separately.

#### Seventh production consolidation slice — make POC host Phenomenon storage type-generic

At this historical slice, the POC Bevy host stored `PhenomenonState<T>` and exposed install, read, replacement, and evolution registration over any `T: Phenomenon + Send + Sync + 'static`. That generic host has since moved to `crates/integrations/usf-bevy-host`; gravity content explicitly selects `PointMass` and retains its own physical algorithms, validation, and identity policy. The existing scale field remains attached to each typed collection. A host regression installed two independently authored Phenomenon Rust types at different scales and verified their separate state updates.

This changes checklist 9.1 from Missing to **Met (POC host boundary)** and reinforces 8.2/8.3. It does not move a storage type or Bevy resource bound into Core. It also does not provide a general multi-membership or representation registry: each Rust Phenomenon type currently has one typed resource and one selected scale per Universe. Bevy's `Send + Sync + 'static` requirements still apply to this adapter; the non-Bevy consumer regression separately confirms they do not leak into `FieldRead` or `UniverseState` contracts.

#### Eighth production consolidation slice — decouple the gravity Kernel from Phenomenon storage

`GravityKernel` now accepts any `FieldRead` that samples the POC's typed scalar mass and an iterator of source positions. It no longer imports or requires `PointMass`; the POC's `GravitationalField` adapter constructs `MassField` from its current PointMass state and supplies positions to the Kernel. The Kernel deduplicates coincident positions, samples each unique source once, and continues to distinguish missing mass samples from failed reads. A regression now calls the Kernel with bare `Vec3` positions and a non-map computed Field, demonstrating the independent input boundary.

This changes checklist 3.9 from Partial to **Met (gravity POC Kernel)**. It does not make the entire gravity content source-agnostic: `MassField` remains one POC implementation over PointMass data, `Vec3` is the current 3D address, and `GravitationalField` is a POC-specific output. The slice narrows Kernel coupling without defining a general source-discovery or contribution framework in Core.

#### Ninth production consolidation slice — remove unused serialization dependency from Core

The `usf-core` package had a direct Serde dependency but no Serde use anywhere in its source. That dependency is removed from `crates/usf-core/Cargo.toml` and `Cargo.lock`. The Core still exposes descriptive definition inventory data, so changeset item 1.1 remains Partial; serialization and adapters are cleaner to keep outside the semantic contract package.

This is a dependency-boundary cleanup only. It adds no serialization format or behavior and does not change public types. Workspace packages that require Serde retain their own dependencies.

#### Tenth production consolidation slice — validate content-selected Phenomenon scales

The POC Bevy host now requires its spatial-scale traversal to be declared once before Phenomenon installation, and rejects any installed collection whose selected scale is outside that traversal. Previously, such a collection remained readable but its scale update system could never run, silently freezing the state. A focused regression covers this invalid definition.

This tightens the evidence for changeset item 8.2 at the POC host boundary. It does not establish a general scale-domain contract for mechanisms, nor make traversal and physical scale the same concept in Core. The one-time declaration is a local setup invariant for this host.

#### Eleventh consolidation evidence slice — compare the ECS adapter with a direct gravity reference

The removable ECS gravity example now computes the direct pure gravity step from its initial two-body state before running Bevy. After the ECS relationship selects the Field contributors and the Bevy system writes the resulting state back to entities, the example checks every included identity, position, and velocity against the direct result. The unconnected test Phenomenon remains outside the input relation and unchanged.

This raises the quality of the local Bevy adapter evidence for checklist 1.3 and 3.3: one entity/relationship mapping preserves the pure gravity algorithm's output exactly. It does not compare two independent execution backends, test authority or identity transfer, or validate another model. B08 whole-system comparison remains **not done**, and the spike does not justify moving Bevy into Core.

#### Twelfth consolidation evidence slice — state Field sampling outcomes precisely

Core's existing `FieldRead` documentation now makes the present/absent/failure contract explicit: `Some(value)` includes numeric zero, `None` means no value at the address, and `Err` means a sample could not be provided. A concrete error type may distinguish invalid requests, unavailable data, or other failures; Core does not impose a universal failure taxonomy.

This clarifies existing behavior without adding a type or changing the contract. Checklist 3.10 remains **Partial** because the runtime observation API serializes failed samples as strings and missing-scale policy is still local to the POC. The existing Core and POC sample regressions continue to cover the behavior; no new test was added for documentation alone.

#### Thirteenth consolidation slice — separate POC runtime adapter responsibilities

The 1,440-line `gravity_poc.rs` had mixed production runtime integration with its large regression module, command payload decoding, and snapshot projection. Runtime lifecycle and orchestration remain in `gravity_poc.rs`; the tests now live in `gravity_poc_tests.rs`, POC command decoding in `gravity_poc_commands.rs`, and snapshot projection in `gravity_poc_observation.rs`. These are internal POC integration boundaries; the gravity model, Fields, Kernel, orbital code, and Core contracts did not move.

This is a behavior-preserving organization pass to make the executable POC and its responsibilities easier to review. The POC unit and Field contract integration suites pass after extraction. It introduces no framework-level registry or new Core API.

#### Fourteenth consolidation slice — move descriptive inventory out of Core

The `usf-core` package no longer owns or exports `DefinitionInventory` and its string-based descriptive records. They now live in `usf-runtime-workbench-api::definition`, alongside the `UniverseDefinition` inspection method that returns them. The POC continues to author its concrete descriptions; this move does not make the inventory executable, bind its declared relationships to Rust behavior, or add a Core registry. Core now exposes only the identity and Field-reading contracts needed by those integration layers.

This changes checklist 1.1 to **Met (package boundary)**: simulation contracts are separated from composition, inspection, and runtime exchange packages. Items 1.2/1.5/1.6 and the cross-domain integration requirements remain partial or missing. The descriptive dependency graph remains hand-authored and non-enforcing, so this is not evidence that Kernel, Classifier, Field, or Phenomenon integration is solved. It strengthens the backend-neutral Core boundary in the direction required by P46/R28.5 while preserving B08's non-Bevy consumer path. The earlier 21 December inventory checkpoint remains a historical record of the then-current layout.

Focused validation: workspace `cargo check` passed; `cargo test --locked -p usf -p usf-runtime-workbench-api -p usf-poc` passed (7 Core unit, 4 runtime API unit, 1 non-Bevy consumer, 46 POC unit, and 7 POC integration tests); formatter and whitespace checks passed. The move changes only the public package path of inspection records and removes the Core-only DTO shape test that no longer protects a Core invariant.

#### Fifteenth consolidation slice — keep PointMass identity out of its editable properties

The runtime definition inventory had listed `phenomenon` as a PointMass property even though observations expose identity as `PhenomenonSnapshot.id` and creation rejects caller-supplied identity. The POC now declares only `mass`, `position`, and `velocity` as inspectable/editable PointMass properties. Identity is passed separately into the PointMass property decoder, so it is no longer synthesized into a record and decoded back out. The three public property IDs share one POC declaration across inventory, observation projection, and command parsing.

This makes changeset 2.1/2.4's identity/state distinction more concrete and removes one real inventory/runtime mismatch. It does not separate identity storage from the POC's Rust `PointMass` record, establish alternate representations, or make metadata self-validating. Item 9.9 remains **Partial**: PointMass property IDs cannot drift independently, while semantic-state IDs, descriptions, type conversions, and dependency references are still authored in multiple places. Existing inventory and malformed-command regressions cover the property set and identity rejection; no Core API was added.

Focused validation: the inventory declaration test, malformed actor-command test, and runtime property/create/remove/reset contract test passed after the change.

#### Sixteenth production consolidation slice — share Semantic State property IDs at the POC boundary

Orbital Semantic State keys were repeated between the descriptive inventory, runtime snapshot projection, and edit decoder. The POC now defines the top-level Semantic State IDs once for inventory/projection and the nested `OrbitalElements` IDs once for projection/edit decoding. The existing Semantic State observation regression now compares the inventory's top-level property list against the record actually emitted by the POC, while retaining the exact expected inventory shape in the definition integrity check.

This advances checklist item 9.9 without adding a Core contract or registry. It makes a concrete POC description agree with its top-level runtime projection and removes drift opportunities for the keys used by orbit editing. It does not declare the nested `OrbitalElements` schema in `DefinitionInventory`, bind descriptions or dependencies to Rust behavior, or generically derive typed conversion/projection code. The placement of those IDs beside POC orbital semantic behavior is an explicit content-level choice, not a general USF schema rule.

The focused validation is the existing inventory integrity check plus the Semantic State observation regression, whose invariant documentation now records the inventory/projection parity it protects.

#### Seventeenth production consolidation slice — report classifier evidence separately from Semantic State (historical before slice 18)

The runtime-API `ClassifierDefinition` previously named an `output_semantic_state_id`, and the POC inventory linked the `OrbitalClassifier` directly to `OrbitalSemanticState`. That did not match executable behavior: `OrbitalClassifier::observe` returns `ClassificationObservation`, while the POC `OrbitalCoordinator` interprets that evidence and prepares model transitions and Semantic State. The descriptor now reports the classifier's actual Rust result type. Semantic State remains independently declared, and the POC inventory no longer asserts a direct classifier-to-state production edge.

This corrects a concrete ontology and metadata mismatch for changeset items 5.1, 5.6, 6.1 and 9.9. It makes the current boundary clearer without adding a Core contract, a generic Classification type, or a new integration framework. The classification evidence still reaches only this POC coordinator; no general consumer relation or state-authority protocol is established. This follows the research map's P13/R09 distinction between classification evidence and persistent/authoritative Semantic State. The invariant documents now record both the actual classifier result and the content-owned interpretation step.

A full local re-read also corrected stale checklist evidence that had attributed Semantic State handling and N-body/Kepler handoff to the classifier. Those responsibilities belong to the POC coordinator. At this checkpoint, coordinator state and step errors still used shared closure captures; production ownership was subsequently changed in slice 18 below.


#### Eighteenth production consolidation slice — put transition state behind Bevy resource access

The POC no longer shares its orbital coordinator and step-failure channel between `GravityState` and the scheduled evolution closure through `Arc<Mutex<_>>`. They now live together in the POC-owned `GravityTransitionState` Bevy resource. The evolution system requests mutable ECS access to this resource and the typed Phenomenon state in one system signature. It prepares the whole physical and semantic candidate before assigning either; on preparation failure, both remain unchanged and the POC exposes the error through the same resource. Runtime semantic edits and state replacement read/commit the coordinator through typed resource access as well.

This is POC integration cleanup informed by the checklist's authority and Bevy-integration sections (1.3, 6.1, 7.1, 7.2, 7.5, 7.9, 9.7–9.8) and the living map's P13/R09 distinction between classification evidence and Semantic State. It uses Bevy's scheduling/resource access without claiming that a Bevy resource itself establishes USF authority, participant messaging, or semantic ontology. The helper is private to the POC runtime; no Core API, universal participant model, or communication framework was introduced. Checklist rows remain Partial/Missing as recorded.

The POC invariant document states the typed resource and candidate-publication behavior. The focused runtime regression verifies one scheduled system can mutate its selected Phenomenon collection and a typed integration resource together. Validation passed with Vapor Rust 1.97.0: all 47 POC unit tests and 7 Field-contract tests, workspace check, format check, and `git diff --check`.


#### Nineteenth consolidation evidence slice — compare the POC host with a plain Rust reference loop

A new regression advances the production Bevy-hosted POC and a plain Rust reference loop for eight ticks using the same initial gravity content, `OrbitalCoordinator`, and numerical implementations. After each tick it compares all PointMass Phenomenon identities and projected physical properties, the full projected Orbital Semantic State, and one computed 3D gravity sample. The sequence includes the coordinator's N-body to Kepler handoff. The existing ECS relationship example still provides the separate relation-selected contributor check.

This strengthens concrete Scenario A/B evidence and checklist 1.3, 4.6, 5.1, 7.7–7.8, and 10. Checklist 7.9 remains supported by the separate failed-step and rejected-command invariants, not by this successful-path comparison. It does not compare independently implemented backends: the reference intentionally reuses the content's coordinator and physics, and there is no shared `UniverseDefinition` consumed by two runtime hosts. No second authored model uses a common extension boundary. The result is a host-integration/projection regression, not B08 closure or evidence that Bevy belongs in Core.

The POC invariant document records that limit. Validation passed with Vapor Rust 1.97.0: the full POC suite has 48 unit tests and 7 Field-contract tests, workspace check passed, and formatter/whitespace checks passed.

#### Twentieth consolidation slice — give each POC Phenomenon its own private ECS entity

The POC previously stored every instance of a typed Phenomenon in one `Vec<T>` Bevy resource. It now stores each live instance as a POC-local ECS entity carrying a typed `PhenomenonInstance<T>` component. Stable `PhenomenonId` remains the logical identity; the Bevy `Entity` is private to the adapter. IDs are required to be unique within each installed typed domain; this does not yet define identity uniqueness across domains or multi-membership. Queries are projected into a deterministic ID-sorted snapshot for the existing content algorithms. Candidate replacement matches by `PhenomenonId`, updates the existing entity in place, spawns newly present IDs, and despawns removed IDs. The regression attaches an unrelated component before replacement and checks that it remains on the same entity after the PointMass value is replaced.

This gives each production POC Phenomenon an independently addressable ECS participant and provides a real place for separately authored components without making ECS identity public. It advances checklist 1.3 and 2.1/2.4 and makes 2.6's future composition physically possible, but 2.6 remains Partial and 2.7 remains Missing: no content-authored relation or second interaction is installed in production. It does not establish the three constituent domains, general hierarchy membership, multi-representation identity, or a shared participant contract. Core is unchanged.

The trade-off is explicit: complete state candidates require `T: Clone`, and resource-backed evolution requires `R: Clone` so the resource can be staged too. Both clone implementations must yield independent candidate state for atomic publication; Rust's `Clone` alone does not ensure this for shared interior-mutability implementations. The adapter clones each selected typed domain into an ID-sorted snapshot. Evolution systems retain typed Bevy `Query`/`ResMut` access, and scheduled evolution must preserve its identity set; creation/removal stays on the runtime command path. The adapter validates that set before publishing either the Phenomenon values or the staged integration resource. A focused regression checked that an invalid identity change commits neither. The existing outer scale traversal still takes exclusive `&mut World` access and serializes that host traversal. No performance claim is made; larger domains should trigger a measured review of this adapter. At this historical slice, the code lived under `crates/content/usf-poc/src/runtime/`; it has since moved to `crates/integrations/usf-bevy-host/src/`.

The POC invariant document records the identity/entity mapping and component preservation. At the initial entity-slice landing, Vapor Rust 1.97.0 validation passed with 49 POC unit tests and 7 Field-contract tests, workspace check, scoped formatting, and whitespace checks. The 22 December 2026 checklist checkpoint records the follow-up atomicity regression and refreshed full validation.

#### Twenty-first consolidation slice — make typed POC Phenomena authorable by external content

The host already stored arbitrary `T: Phenomenon`, but `DefinitionContext::install_phenomena` was crate-private and the resource-free evolution registrar existed only in unit-test builds. A separate consumer therefore could not exercise the generic boundary. Both existing typed operations are now public on the POC runtime: content can install one type at a selected scale and register its evolution rule. No Core contract changed, and Bevy entity handles remain private.

`tests/authored_phenomenon.rs` compiles as an independent integration-test crate with its own `Charge: Phenomenon`, installs it at scale 4, advances it, then reads the updated value through `Universe::phenomena`. This closes the concrete POC-host case for changeset 2.3 and supports 9.1 without editing `Universe`; it partially supports 9.2 by showing externally authored behavior registration. It is not a second physical model or whole-system B08 comparison, does not generalize Field/Kernel/Classifier/Semantic-State integration, and does not make the Bevy host backend-neutral. Gravity POC command/inspection support remains intentionally PointMass-specific.

The map implication is modest: R24.3 now has direct evidence that a new typed participant and behavior can use the host without framework-source edits. P46/R28.5 remain respected because the public identity is `PhenomenonId` and no ECS handles or transforms escape. B08 remains open: one external content type does not establish two independently hosted backends or a second model using neutral extension contracts. The POC invariant document names the acceptance behavior and its limits; refreshed full validation is recorded in the checklist checkpoint.

#### Twenty-second consolidation slice — give the mass Field only its relevant source data

`MassField` previously borrowed `&[PointMass]` and called `validate_bodies`, so a Field sample depended on unique Phenomenon IDs and finite velocity even though it only read source position and mass. It now owns a small POC `MassSource` record with those two values. Gravity content projects PointMass values into this representation before constructing the Field. The Field validates finite addresses and finite nonnegative contributions; zero is accepted. Positive body mass and identity validation remain with Phenomenon/physics logic. The computed gravity Field still samples the scalar mass Field through the unchanged storage-independent `FieldRead` Kernel boundary.

The focused regressions protect coincident-source summation, zero away from sources, rejection of non-finite positions and masses and negative masses, acceptance of zero contributions, overflow propagation, and the narrower input boundary with an invalid velocity on the originating PointMass excluded from the Field contribution. This advances changeset 1.4–1.5 and 3.5/3.7/3.9 without Core changes. It does not provide general contributor discovery, alternative source types beyond this projected record, multiple authored Field sources, dynamic dependencies, Field identity, or a Field hierarchy. Those claims remain Partial/Missing in the checklist. This is local evidence for R14.1/R24.3; B08 remains only a guardrail, and P46/R28.5 still favor keeping the choice in POC integration.

#### Twenty-third consolidation slice — keep PointMass assembly out of Field modules

`GravitationalField::new(&[PointMass], settings)` projected Phenomenon properties, constructed `MassField`, and invoked `GravityKernel` from inside the vector Field module. The constructor was removed. A POC integration module now owns PointMass-to-`MassSource` projection and passes the mass Field plus source positions to the typed Kernel; the same module assembles unsoftened observation samples. Field modules own sampling behavior, while POC integration owns the choice of which Phenomenon data feeds the Fields and Kernel.

This is a narrow structural improvement for changeset 1.4–1.5 and 3.5. It does not change Field or Kernel behavior, establish dynamic participant relations, or make the gravity output representation general. Existing POC tests continue to validate gravity and observation behavior; the separate Field-contract tests exercise the storage-independent Kernel input. Core remains unchanged. The change follows the living map's P46/R28.5 boundary: stable content identity stays outside Field implementation details, while no ECS handle becomes public. B08 and general Field contribution discovery remain open.

#### Twenty-fourth consolidation slice — distinguish invalid Field values from overflow

The gravity Kernel previously returned `NumericalOverflow` for any negative or non-finite scalar mass sample. That collapsed an invalid value supplied by a Field into an arithmetic failure. The Kernel now returns `InvalidMassSample` for that input while preserving `MissingMassSample` for `None`, the Field's own error for `Err`, and numerical overflow for arithmetic that actually overflows.

This gives the current gravity integration a concrete outcome distinction for changeset 3.10 and strengthens the executable meaning described under 4.1. It is still POC-specific: Core only standardizes the `Option`/`Result` shape, and runtime snapshots continue to stringify errors. The test uses an actual `FieldRead` implementation and covers negative and non-finite values. No Field, Phenomenon, or Core ontology changed.

#### Twenty-fifth consolidation slice — preserve typed causes through POC transitions

`orbital_evolution` previously converted `GravityError` and `OrbitError` to debug strings before `OrbitalCoordinator` could return a candidate. The coordinator and Bevy transition resource then stored only `String`, so callers could not distinguish a gravity failure from an orbital failure or an inconsistent coordinator state. The POC now carries a typed transition error (then named `OrbitalTransitionError`, now `PocTransitionError`) with those explicit causes through preparation and resource storage. Text conversion happens at the runtime snapshot and command-error boundary. Invalid orbital elements retain the existing `OrbitError::InvalidInput` meaning.

The existing transition regression now checks both a gravity-settings failure in trajectory mode and an orbital input failure in orbit mode, in addition to checking that a failed candidate leaves semantic state unchanged. This improves the outcome distinction relevant to changeset 3.10, the candidate/evaluation seam in 4.6, and the POC-local failed-transition behavior in 7.9. It does not create a shared Field outcome taxonomy, decide error serialization or recovery policy, or introduce a Core error framework. The classification and exact Field-observation text remain as previously documented. This follows R14.1 by keeping domain failure meanings in POC content; P46/R28.5 and B08 remain unchanged. Core contracts, identity, authority ownership, and scheduling were not changed.

#### Twenty-sixth consolidation evidence slice — exercise a second authored model through the POC host

`tests/authored_phenomenon.rs` now defines a one-dimensional oscillator Phenomenon outside the POC library and runs it through the same public typed install/evolution host boundary used by the earlier custom `Charge`. Twelve Bevy-host updates match a plain Rust reference loop using the same oscillator step function. This tests that generic POC Phenomenon storage and scheduled evolution are not tied to gravity-shaped records, and it improves changeset 9.1/9.2 evidence.

The boundary remains Bevy-specific; the reference loop is not a second production runtime, and both paths intentionally reuse the same authored scalar algorithm. There is still no single backend-neutral Definition consumed by independent hosts, no independent entity-host multi-tick comparison, and no neutral extension contract exercised by the oscillator. Therefore this does not close B08, change checklist 1.3, settle whether Bevy belongs in Core, or imply that Scenario C (gravity plus electrostatics) is underway. No Core or runtime API changed. The invariant is recorded in `crates/content/usf-poc/INVARIANTS.md`.

#### Twenty-seventh consolidation evidence slice — compare relationship-selected ECS gravity across ticks

The existing `ecs_entity_gravity` example previously compared one entity/relationship update with the direct solver. It now advances the same relationship-selected pair for eight ticks, compares stable IDs/mass/position/velocity against the plain Rust reference on every tick, confirms an unconnected Phenomenon remains unchanged, and compares samples of the computed gravity Field at three world-space positions after each tick. The entity representation stays private to this example; stable `PhenomenonId` is the comparison key. The run is successful under Vapor Rust 1.97.0.

This strengthens checklist 1.3, 3.3, and 9.6–9.7 with adapter-level evidence for the map's B08 steps 1–2. The reference and entity host reuse `step_masses` and the POC Field/Kernel implementation, so this isolates source selection and state mapping rather than validating an independently implemented physical law. It has no orbital classifier/coordinator, shared backend-neutral Definition, or failure-injection path; those acceptance gaps remain. The example's ECS Field entity selects a source snapshot and is not itself the production sampling Field. It does not settle Core/Bevy placement, semantic authority, or generalized contributor discovery. The run contract and limits are recorded in `crates/content/usf-poc/INVARIANTS.md`.

#### Twenty-eighth consolidation evidence slice — reject an invalid ECS gravity update atomically

The relationship-selected ECS example now runs one deterministic failure probe before its eight successful comparison ticks. It installs invalid gravity settings, runs the same scheduled system, checks the typed `GravityError::InvalidSettings` outcome, and compares a stable-ID-sorted snapshot of every entity's physical state before and after. The scheduled example system prepares the complete solver candidate before applying any entity writes, so the rejected update leaves both selected sources and the unrelated Phenomenon unchanged. It then restores valid settings and continues the existing multi-tick reference/Field comparison.

This adds a narrow failure-atomicity check to changeset 7.9 and B08 step 2. It strengthens the example's local error-path evidence, not the general authority model: there is no general coordinator, no arbitrary side-effect rollback, and no independent execution backend. The example still reuses POC gravity math and does not run a shared Definition, so B08 and checklist 1.3 remain open. No Core contract or production POC behavior changed. The invariant and scope limit are recorded in `crates/content/usf-poc/INVARIANTS.md`; checklist evidence is updated without promoting any open row. Validation passed with Vapor Rust 1.97.0: the example run, POC tests, workspace check, format check, and whitespace check.

#### Twenty-ninth consolidation slice — make scheduled Phenomenon evolution fixed-cardinality by type

The public POC evolution callback previously received `&mut Vec<T>`, although scheduled evolution is not allowed to create or remove Phenomena. A callback could resize that vector and reach a host assertion rather than being unable to express the lifecycle operation. Both public resource-free and private resource-backed evolution callbacks now receive `&mut [T]`. The host still builds a cloned `Vec<T>` candidate internally, then applies the callback and retains its identity uniqueness/set validation before publishing Phenomena or any associated resource. Runtime commands remain the lifecycle path.

This tightens the content-to-host integration boundary for checklist 2.4 and 9.1–9.2, and makes the existing POC failure behavior less reachable through ordinary safe Rust. It does not remove identity validation: content can still change an element's `PhenomenonId`, and invalid candidates remain rejected before publication. It does not establish a Core evolution contract, generic authority, or backend-neutral host, so the existing checklist statuses and B08 decision gate remain as they were. The invariant is documented in `crates/content/usf-poc/INVARIANTS.md`. Validation passed with Vapor Rust 1.97.0: full POC tests, workspace check, formatter check for the touched Rust module, and whitespace check.

#### Thirtieth consolidation evidence slice — share one authored oscillator definition value across two execution paths

The scalar oscillator integration test now defines an experiment-local `OscillatorDefinition` value containing a stable `PhenomenonId`, initial position and velocity, and timestep. The Bevy POC host and a plain Rust reference derive their initial state from that value and advance from the same value for twelve ticks; the test checks identity and state after every update. This makes the shared model input explicit instead of scattering initial state and timestep across test setup and a closure.

The evidence is deliberately narrow. Both paths use the same authored transition method; the test still separately installs/schedules the Bevy model and manually advances the plain reference. The definition is not the Core/runtime `UniverseDefinition`, cannot be passed to two production hosts through a neutral execution contract, and does not compare independent numerical implementations. It improves changeset 9.1/9.2 evidence and probes a small part of B08, but does not close B08, settle Bevy placement, or promote checklist 1.3. The detailed invariant is recorded in `crates/content/usf-poc/INVARIANTS.md`.

#### Thirty-first consolidation slice — share one PointMass-to-Mass-Field projection

Runtime Field observation rebuilt `MassSource` values from PointMass state inline, while gravity integration used a separate helper to perform the same projection. Both paths represented the same authored Mass Field but could diverge as the POC changed. `gravity_field_integration` now exposes one crate-local `mass_field_from_point_masses` helper, used for both gravity evaluation and runtime Mass Field samples. Field construction remains in the POC integration boundary; the Field owns its sampling behavior and still receives only position/mass contributions.

This removes a concrete duplication relevant to changeset 1.4 and 3.5 without adding Field identity, discovery, or a registry. It does not make the PointMass source relationship dynamic, add other contribution types, or change the Core `FieldRead` contract. Existing Field and observation regressions validate behavior; no new standalone test was added because this slice consolidates an already covered projection path rather than introducing a new runtime outcome. The checklist statuses remain Partial where general authored integration is absent. Validation is recorded at this checkpoint.

#### Thirty-second consolidation slice — separate trajectory observation projections from the main POC adapter

`GravityState::trajectory_snapshots` mixed three outputs in the main `UniverseState` implementation: recorded history, a bounded short prediction, and ideal Kepler geometry. The projection now lives in `gravity_poc_trajectory`, with one helper per trajectory kind. It receives the already-authoritative history frames, current PointMass snapshot, settings, and coordinator state; it only creates runtime API DTOs. `GravityState` still owns history and the coordinator still selects/evolves the active model.

This makes the inspection/integration boundary and the distinct trajectory representations easier to review for changeset 5.1 without moving classifier evidence, Semantic State, or physical state authority. Existing `stable_binary_enters_orbit_mode_and_exposes_distinct_world_space_paths` verifies the three kinds and provenance across model handoff; `failed_host_step_preserves_phenomena_semantics_time_and_history` protects history on rejected steps. No representation registry or generic trajectory framework was added. The checklist remains Partial because these responsibilities are not independently authored or composed. Full validation passed at this checkpoint.

#### Thirty-third consolidation slice — give logical Fields identity separate from their sampling representation

Core now provides `FieldId` and `FieldInstance<R>`. A Field instance owns a content-assigned logical ID and one representation implementing the existing storage-independent `FieldRead` contract. Sampling delegates through the wrapper; replacing a representation keeps the ID. The POC uses these wrappers for its scalar mass and computed vector gravity values, and the IDs on successful representations feed runtime Field samples. The descriptive inventory continues to report the concrete representation type separately.

This directly advances changeset 3.2 while preserving 3.1 and 3.9: identity does not depend on map storage, point-source records, or computed-vector implementation. The Core regression verifies two IDs over one representation type and a representation replacement retaining identity. The independent non-Bevy consumer exercises the public wrapper. This does not add a registry, hierarchy, contributor-discovery mechanism, or cross-domain relation model; those remain open. `FieldResource<K>` in the POC's typed host remains a separate storage/scheduling integration and is not the identity contract. Scenario A continues using the same mass and gravity behavior. Full Core/POC/workspace validation passed at this checkpoint.

#### Thirty-fourth consolidation slice — make Phenomenon identity explicit and separate from typed state

Core now models a logical Phenomenon as `Phenomenon<T>`, carrying a stable `PhenomenonId` beside content-defined state `T`. Identity is not implemented by a trait on the state type. State can be changed through `state_mut`, or replaced with another typed value through `replace_state`; both preserve the ID. The POC host installs, orders, evolves, and replaces these Core values while keeping private Bevy entity handles in its adapter. Gravity content now defines `PointMassState` as a Phenomenon state type in `phenomena.rs`; it has no identity field. The `gravity_poc_phenomenon_integration` module owns conversion between Core Phenomenon values and solver-facing `PointMass` snapshots, keeping that projection out of the physical solver and the observation adapter. Inventory now describes the actual authored state type.

This advances changeset 2.1, 2.3, and 2.4 without bringing Bevy into Core. It also improves 2.9's identity-preservation contract, but does not implement a true alternate representation transition. The POC enforces ID uniqueness within each typed Phenomenon domain and allows an ID to appear in more than one typed domain. It does not resolve those values as one shared actor, define cross-domain relationships, or provide an independent state representation. The host can preserve attached components on an existing ECS entity while replacing its typed state. Existing host and eight-tick gravity/orbit comparison checks still protect ID continuity and state behavior; the new Core regression directly checks typed state replacement under the same ID, and a host regression checks repeated identity across typed domains. The independent authored `Charge` and oscillator consumers now supply IDs separately from state, and the non-Bevy consumer uses the Core value directly. This is not a B08 decision: Core remains Bevy-free and no shared Definition executes through independent runtime backends. Scenario A physics is unchanged.

#### Thirty-fifth consolidation slice — give Semantic State a typed Core identity/value contract

Core now provides `SemanticStateId` and `SemanticState<T>`. The wrapper pairs a content-assigned logical instance identity with a content-defined typed value and preserves identity when that value is replaced, including replacement with a different Rust type. The orbital POC now stores its existing `OrbitalSemanticState` payload in this wrapper. Runtime snapshots expose the wrapper's instance ID separately from the authored definition ID; edit commands target the instance, and the POC rejects the definition ID when supplied as an instance ID. The runtime-workbench orbital projection also retains the instance ID as its source identity. This identity stays stable as the active N-body/Kepler regime changes. The existing typed state still contains its POC-specific orbital pair, elements, barycenter, and active model; classifier evidence, diagnostics, and provenance remain separate.

This gives changeset 6.1 a concrete first-class Core value contract and strengthens 6.9's identity continuity evidence without adding a universal participant abstraction, Bevy to Core, or a semantic relationship registry. The distinction between instance identity and definition identity also keeps authored type inventory separate from live state. The wrapper does not define subjects, derivation, invalidation, persistence, history, authority, or influence on Phenomena. The POC continues to decide how orbital semantic state is derived and how it affects physical evolution. A Core regression protects typed replacement under one ID; POC and workbench checks protect instance-targeted editing and reject the definition ID as an instance. The existing transition regression exercises the same identity across classification and regime changes, while the independent non-Bevy consumer compiles and reads the wrapper. The relevant research questions about semantic authority and persistence (Q21, Q23, Q24) remain open, so checklist 6.1 and the broader Semantic State requirements remain Partial. This is not a Bevy placement decision and does not advance Scenario C or D.

#### Thirty-sixth consolidation slice — discover gravity source locations from the mass Field

`MassField` now exposes the distinct positions that have contributions, preserving their first-occurrence order. Both softened and unsoftened POC gravity assembly pass those positions to `GravityKernel` from the exact Field instance the Kernel samples. The relation between PointMass Phenomena and the mass Field remains a POC projection over the active mass slice; no new Core trait, Field registry, ECS relationship, or general source protocol was introduced.

This adds concrete production evidence for changeset 3.3 and tightens 3.5: the Kernel's source addresses cannot silently come from a different Phenomenon projection than its sampled mass Field. The focused invariant test checks coincident contributions produce one discovered address. This does not discover arbitrary Field domains, select contributors through a general authored relationship, add independently authored source types, or settle Bevy/Core placement. Those requirements remain Partial/Missing as recorded in the checklist.

#### Thirty-seventh consolidation slice — use one authored gravity definition for inspection and runtime

The POC now exposes `GravityDefinition` as an authored Rust value containing gravity settings and initial PointMass Phenomena. `GravityPoc` owns that value; its `inventory()` and `instantiate()` paths use the same stored definition rather than constructing independent defaults. A public integration regression supplies a non-default definition and confirms the inventory still reports the PointMass content type, the instantiated POC begins with the authored Phenomenon identities, and a zero-gravity setting yields a zero sampled acceleration. The default `gravity_poc()` entry point remains available and constructs the default definition.

This gives one content configuration an inspectable and executable path, improving changeset items 1.6, 1.F5, and 9.9 without changing Core or introducing a registry/schema framework. The inventory intentionally describes content categories and implementations, not initial instance values; it remains a descriptive projection and does not validate typed wiring, property codecs, or all authored relationships. Kernel applicability/dependencies, Field contribution relationships, classifier lifecycle, Semantic-State authority, and the Bevy/Core choice are unchanged. The focused regression is documented in `crates/content/usf-poc/INVARIANTS.md`; checklist statuses remain Partial where general contracts are absent.

Final verification for this slice: Vapor Rust 1.97.0 `cargo test --locked --workspace --quiet` passed all 159 tests. Formatting was checked on the changed Rust files; package-wide formatter differences in untouched POC modules are noted in the checklist rather than swept into this change.


#### Current maintenance decision — remove the automated test suite and audit source size (22 December 2026)

At the user's direction, all automated Rust tests were removed from the current tree: 159 `#[test]` functions, associated `#[cfg(test)]` modules and helpers, four POC test source files, and the separately configured runtime API integration test. The UI's POC dev-dependency existed only for UI test fixtures and was removed. The ECS gravity example remains an executable example, not a Cargo test. Historical entries above report test results that were valid at their recorded checkpoints; they must not be read as current test coverage. The POC invariant document now retains behavioral invariants while stating that automated tests no longer exercise them. The initial cleanup did not change checklist status; the later evidence audit changed 9.1 from Met to Partial because its external content consumers were removed with the tests.

The pre-cleanup inventory explains the size report at that maintenance checkpoint. Then tracked Rust source was 18,917 lines across all packages, not Core. The test cleanup removed 6,368 Rust source lines, including four standalone POC test files and inline test-only code. Immediately after that cleanup, tracked Rust was 12,549 lines and total tracked content was 21,688 lines. Those figures describe that checkpoint; later architecture work has changed them. They are a source inventory, not evidence that the remaining code is high quality or that the architecture is complete.

The workspace should now be checked for compilation rather than test execution. Scenario A/B remain progressive architectural validation goals from the Proposed Changeset; deleting automated tests does not satisfy or invalidate those goals.

#### Thirty-eighth consolidation slice — make one Field-to-Phenomenon relation executable in gravity

The POC now owns `FieldPhenomenonRelations`, keyed by Core `FieldId` and `PhenomenonId`, with no Bevy entity handles in the relationship. `GravityDefinition` defaults the mass Field to the authored initial PointMass Phenomena and allows the membership set to be changed before instantiation. The runtime integration stores the same relation data in its transition resource; `SetFieldContributor` changes live Universe State, while reset restores the authored definition. Creating a PointMass adds it to the mass Field, and removing one clears its memberships.

The mass Field projection filters Phenomenon snapshots through this relation. Every live PointMass remains a state-evolution target, while only selected contributors source gravity. N-body velocity-Verlet, direct Field observations, Kernel source discovery, and prediction all use the selected set. The exact Kepler regime is accepted only when its two evolved Phenomena are exactly the two mass Field sources; changing membership resets orbital semantics before the next step so the next representation is N-body. This closes a concrete production inconsistency where Field data and orbital behavior previously assumed every PointMass always contributed.

This gives production evidence for checklist 1.7, 2.4/2.7, 3.3/3.6, 4.3/4.4, 7.4 and 9.6, while those broader rows remain Partial in the checklist review. The relation model covers one POC Field/Phenomenon pair only: it does not define Semantic-State, Kernel, Classifier, cross-domain, hierarchy, or multiple-membership contracts. Runtime API can change the relation, but the workbench does not yet expose or display contributor membership. No Core code changed. Workspace `cargo check --locked` and scoped Rust formatting/whitespace checks passed; no tests were added or run.

#### Thirty-ninth consolidation slice — separate orbital semantic data from its adapters

The POC orbital code now separates the typed `OrbitalSemanticState`, the `OrbitalCoordinator` that combines classifier evidence with candidate evolution, and the projection that exposes semantic values to the runtime inspection API. `OrbitalClassifier` continues to produce classification evidence, and `orbital_evolution` continues to calculate model candidates. This makes the Scenario B boundaries visible in the module structure without claiming that the current pieces are independently composable.

The mass relation remains content-authored, but the public `GravityDefinition` API now exposes only mass-Field membership edits plus read-only contributor inspection. Its internal relation collection uses stable USF IDs; this POC evaluates only `MASS_ID`, and non-mass relations cannot be configured as if they were already operational. This clarifies checklist items 1.7, 5.1, and 6.1 while leaving their broader requirements Partial. No Core contract changed. Workspace compilation, scoped formatting, and whitespace checks passed; no tests were added or run.

#### Fortieth consolidation slice — correct current checklist evidence after test removal

The current checklist review no longer presents removed test consumers or regressions as present-day evidence. Generic host capabilities are described from source and marked Partial where no surviving independent content consumer demonstrates them; the former B08 non-Bevy consumer and oscillator/reference probes are explicitly historical. The surviving executable ECS example is cited only for the relationship-selected gravity behavior it actually runs. Checklist statuses were revisited where removed evidence had been carrying a Met claim, including 9.1, which is now Partial. Historical research-map entries remain intact and are labeled as historical by the cleanup note.

This changes evidence accounting, not the USF Proposed Changeset or its requirements. No code or Core contract changed. No tests were added or run; the workspace compile and scoped source checks remain the current mechanical verification.

#### Forty-first consolidation slice — keep definition IDs beside executable POC types

The stable IDs for the mass Field, computed gravity Field, gravity Kernel, and orbital Classifier now live with their executable POC types. The runtime inventory reads those associated constants instead of repeating their string literals. Existing field construction and runtime snapshots continue through the definition-module aliases, which now point to the same type-owned IDs. This removes one concrete way for inventory identity to drift from the implementation named by that inventory.

The display names, descriptions, declared dependencies, and property codecs remain authored inventory data; this does not bind arbitrary Rust signatures to metadata or establish a general definition registry. It advances checklist 9.9 without changing Core or adding an abstraction above the concrete POC types. Workspace compilation, scoped formatting, and whitespace checks passed; no tests were added or run.

#### Forty-second consolidation slice — route orbital perturbation evidence through the gravity Field

`OrbitalCoordinator` previously duplicated the unsoftened point-source acceleration formula to estimate differential influence from bodies outside an active pair. It now forms the external mass Field and samples the computed gravity Field through `GravityKernel` at both pair positions. The coordinator still owns the pair reference acceleration, ratio, and decision to leave Kepler mode; gravity physics has one implementation path.

This improves checklist 3.5 and 4.4 in the existing Scenario B path, and reduces the chance that visible Field values and orbital handoff diagnostics disagree as gravity semantics evolve. It remains POC-specific: the pair's reference denominator and model-selection policy are still orbital responsibilities, and invalid external Field sampling produces infinite diagnostic influence. No Core contract or test was added. The workspace compile and scoped formatting/whitespace checks are the only mechanical verification for this slice.

#### Forty-third consolidation slice — keep executable dependency IDs with POC types

The computed gravity Field now declares its source Field IDs, the gravity Kernel declares its input/output Field IDs, and the orbital Classifier declares the Phenomenon type it can inspect. The runtime definition inventory projects those declarations. This builds on slice 41 by removing duplicated dependency identity strings from the inventory while leaving names, explanations, property schemas, and runtime behavior in their proper authored locations.

This makes current dependency declarations easier to trace for checklist 4.2 and reduces one class of drift for 9.9. The declarations remain descriptive string IDs: they do not prove that Rust function signatures and inventory agree, do not express state effects or applicability, and do not provide general Kernel/Classifier contracts. The Core is unchanged. No tests were added or run; workspace compilation and scoped format/whitespace checks are the sanity evidence for this slice.

#### Forty-fourth consolidation slice — enforce the gravity Kernel's concrete Field boundary

The POC gravity Kernel now takes a `FieldInstance<F>` implementing the mass-source contract and verifies that the Field identity is the authored mass Field ID. It returns a `FieldInstance<GravitationalField>` carrying the declared gravity Field identity. The inventory reads those input/output IDs from the concrete types, and the integration module no longer wraps a raw Kernel result with a separately chosen ID.

This gives checklist 4.2 and 1.F5 a small executable example of standardized integration with flexible Field representation: the input representation stays generic behind `MassSourceField`, while the logical input/output identities are checked and preserved. It remains POC-specific and handles one dependency/output pair; string IDs are not a general compile-time dependency type system, and the Kernel does not own authoritative Phenomenon state transitions. No Core contract or test was added. Compile, scoped format, and whitespace checks are the sanity verification.

#### Forty-fifth consolidation slice — base orbital invalidation on actual Field membership

The runtime previously decided that a Kepler pair had gained external gravitational influence by counting every PointMass Phenomenon, even though the authored mass Field relation can exclude a body. Phenomenon edits now stage a candidate relation alongside candidate state and coordinator state. Orbital continuity compares the actual current/next mass-Field source sets and pair values: changes to non-contributing Phenomena preserve an otherwise unchanged isolated pair; changes to pair state reset its semantic regime; new external mass sources prepare the existing N-body fallback and record differential influence from those sources. Create/remove and property-edit commands publish their candidate relationship with the physical/semantic changes.

This improves the production authority boundary and uses one relation consistently for gravity and orbital semantics (changeset 4.3, 7.9, and 9.6). It remains specific to PointMass and orbital gravity content; the authoring/runtime relation kind is still only Field-to-Phenomenon. No tests were added or run. Workspace compilation, scoped formatting, and whitespace checks are the mechanical sanity evidence.

#### Forty-sixth consolidation slice — keep non-source Phenomena live beside an exact orbit

The exact two-body regime was still treating “two Field sources” as “two Phenomena in the Universe.” That conflated the pair participating in the isolated gravitational model with other Phenomena that can be affected by its Field without contributing to it. The coordinator now identifies the active pair among all live Phenomena, while requiring the mass Field's complete source set to remain exactly that pair. Classifier evidence is taken from those source Phenomena, not from passive targets.

During Kepler evolution, the pair advances through its orbital model and every other Phenomenon remains present and advances under the pair's computed gravity Field. A newly contributing mass source still requires the prepared softened N-body candidate and triggers the regime handoff. Edits to non-contributors preserve an unchanged pair and its classifier evidence in both regimes. These behaviors make the POC's Field/Phenomenon participation and nonexclusive model authority more precise for changeset 2, 4.9, 5.2, 7.7–7.8, and Scenario B; they do not establish a general ownership protocol, arbitrary classifier subsets, or a many-body orbital model.

This remains POC gravity policy built on PointMass content and the existing Field-to-Phenomenon relation. The Core is unchanged. The source review found no concrete identity or authority mismatch in this boundary. P46/R28.5 remain respected because the participant links use stable USF IDs and no ECS identity becomes public.

The drift/kick integration shared by ordinary N-body targets and Kepler-mode passive targets now carries each drifted state with its initial acceleration as one candidate value. This removes a parallel-vector length failure that had been reported as invalid settings, and keeps the model-to-Field sampling seam in one POC implementation. It is an internal correctness improvement, not a new public participant contract.

#### Forty-seventh consolidation slice — distinguish Field membership from gravitational influence

The mass Field deliberately accepts zero-valued contributions and returns `Some(0)` at their addresses. Those Phenomena remain Fields members and simulation targets, but a zero value cannot perturb an isolated pair. Orbital eligibility, candidate classification, and semantic-continuity checks now count only positive-mass contributors as gravitational influencers; the Field relation and its samples remain unchanged. A third positive-mass contributor still leaves exact-pair mode and prepares the softened N-body candidate.

This tightens the changeset 3.10 absent/zero distinction alongside 4.3, 5.2, and Scenario B. It keeps Field membership semantics separate from the POC's physical influence criterion. The behavior remains specific to Newtonian gravity with nonnegative point masses; it does not define a universal notion of contribution or relevance. Core is unchanged.

#### Forty-eighth consolidation slice — separate scale values from POC traversal order

The POC host previously treated an inclusive integer `SpatialScale` range as both the authored scale domain and the update schedule, deriving each coarser neighbor by adding one. It now receives an explicit ordered list of POC spatial scale values and visits them in that order. `coarser_scale` is the preceding list entry, so gaps and non-monotonic numeric order do not change the declared traversal. Scale-specific POC systems receive explicit nonempty scale sets, and registration rejects applicability outside the declared traversal, matching Phenomenon installation.

This advances changeset 8.1 and clarifies 8.3 while keeping scheduling policy out of Core. It does not establish a general Scale concept, non-spatial scale, three domain hierarchies, or multiple consistent representations; those remain open checklist gaps. Gravity content still authors its 36 labels in descending integer order. Build and source review are the verification for this slice.

#### Forty-ninth consolidation slice — isolate runtime command adaptation from Universe state projection

`GravityState` previously implemented runtime observation, lifecycle and edit commands, state publication, stepping, and history ownership in one module, while its command submodule only decoded property payloads. Runtime command dispatch and candidate application now live in `gravity_poc_commands`, beside the POC-specific decoders. `UniverseState::apply` delegates at the runtime API boundary; gravity fields, orbital evolution, and the Core contracts remain independent of runtime DTOs. Observation projection remains in its own adapter module.

This sharpens checklist 1.1 and 1.5 and makes the runtime integration boundary easier to audit. It does not add a generic command bus or authority framework; POC-specific validation and publication remain with this content. The code review and workspace compilation are the verification for this structural slice.

Follow-up within this slice: typed PointMass property edits now update the validated POC candidate directly instead of projecting it through runtime observation properties and decoding it again. The command adapter owns its compact property parsing helpers, so simulation changes no longer depend on the inspection projection's representation.

#### Fiftieth consolidation slice — make authored gravity relations refer to defined Phenomena

`GravityDefinition` now owns its initial settings and Phenomenon collection behind read accessors. Construction rejects duplicate PointMass Phenomenon IDs, and both the builder and direct definition mutation reject mass-Field contributor IDs that do not name an initial Phenomenon. Runtime-created Phenomena still establish their relation through the live command path, which already validates against current instances. This removes a silent case where a definition could contain a contributor link that every consumer ignored because the target did not exist.

This tightens changeset 2.1, 1.7, and 1.F5 for the existing gravity content without moving relation policy into Core or defining a universal relationship model. `GravityDefinitionError` makes authoring-time failures explicit; the typed definition keeps its identity/relation invariant after construction. The relation remains one Field-to-Phenomenon kind, and runtime API construction remains specific to PointMass. Workspace compilation, scoped formatting, and whitespace review are the verification for this slice.

#### Fifty-first consolidation slice — run one gravity definition through direct and Bevy hosts

`examples/definition_backend_comparison.rs` supplies one authored `GravityDefinition` to a direct Rust reference loop and the existing Bevy-backed `GravityPoc`. The definition contains the initial two-body pair plus a third PointMass excluded from the mass Field; that third Phenomenon remains an evolved target. Both paths use the same gravity Kernel, Field implementation, and orbital coordinator, while independently mapping the definition and maintaining runtime state.

The executable checks every tick across the N-body-to-Kepler transition for Phenomenon identities/physical values, the complete orbital Semantic-State projection, and two computed gravity Field samples at a `1e-10` tolerance. All observed errors were exactly zero over 240 ticks. This is direct evidence that this concrete authored gravity content can be interpreted by two host arrangements without exposing Bevy identity. It intentionally shares domain algorithms, so it isolates host mapping, storage, and scheduling rather than validating an independent physics implementation.

This advances changeset 1.3, 9.2, 9.10, and the existing Scenario A/B evidence. It does not create a reusable execution-host contract: the reference adapter is manually authored and lives in the Bevy-enabled `usf-poc` package. It does not compare failed transitions or provide a separate no-Bevy consumer. The B08 second-model/neutral-contract and portability gates remain open, and no Core/Bevy architecture decision follows from this one content model. Vapor Rust 1.97.0 execution and `cargo check --locked --workspace` passed; scoped source formatting and whitespace were checked, and no tests were added or run.


#### Fifty-second consolidation slice — exercise another authored state type on the typed host

`examples/second_model_backend_comparison.rs` adds a compact scalar oscillator definition with its own Phenomenon state and content-authored evolution method. The method is called directly by a plain Rust reference loop and registered as a Bevy system through the existing public `DefinitionContext::install_phenomena<T>` and `add_phenomenon_system<T>` surface. The state and stable Phenomenon identity match after every one of 240 updates.

This gives current executable evidence for the POC typed host accepting an authored state type other than PointMass (changeset 2.3 and 9.1), and is a useful B08 extension pressure probe. The oscillator is confined to the example and does not expand shipped POC content. It does not share a neutral execution extension contract with `GravityDefinition`: its direct loop and Bevy registration are separately authored, as are the gravity adapters. Both examples compile within the Bevy-enabled `usf-poc` package, so they do not restore a separate non-Bevy consumer or establish a reusable backend interface. No Core code changed and no architecture decision was made. Vapor Rust 1.97.0 `cargo run --locked -p usf-poc --example second_model_backend_comparison` passed; scoped formatting and whitespace checks passed, and no tests were added or run.

#### Fifty-third consolidation slice — share the authored Field membership projection

The B08 comparison exposed duplicated PointMass-to-mass-Field source selection in production observation/evolution, trajectory prediction, and its direct reference adapter. A subsequent source audit found one more copy in the graph-registered evolution path. That projection now lives once in the public POC integration module `gravity_field_integration::mass_field_sources`. Graph-registered evolution, runtime observation and evolution, trajectory prediction, and the direct reference adapter all consume the same stable-ID Field relation and select the same Field sources; non-members remain valid evolved targets.

This improves changeset 1.4, 1.5, and 3.5 by making one concrete Field/Phenomenon integration behavior explicit and reusable inside this content package. It also makes the B08 host comparison isolate storage/scheduling more cleanly by removing a separately handwritten reference relation filter. This remains a PointMass-specific POC integration function, not a Core relation contract or generic host interface. The oscillator's host glue remains separate. Workspace compilation, scoped formatting, and whitespace checks passed after this follow-up; no tests were added or run. The two comparison examples were run successfully after the earlier consolidation, before the final graph-registration call-site change.

#### Fifty-fourth consolidation slice — separate the generic Bevy host from gravity content

The generic Bevy `Universe`, `DefinitionContext`, scale traversal, typed Phenomenon storage, and Field storage have moved from the POC package into `usf-bevy-host`. This package depends on Core and Bevy, while `usf-poc` depends on the host and keeps gravity definitions, Phenomenon/Field content, Kernel and classifier algorithms, and the graph-generated registration. The host now exposes the resource and Phenomenon publication operations that the POC actually uses. The POC no longer declares a `runtime` module. This separates execution backend ownership from the content that uses it without promoting Bevy into Core or adding a universal participant registry.

This is concrete progress on changeset 1.1, 1.3, 9.1, and 9.10. It makes the Bevy-adapter option more explicit and independently packageable, but it does not decide whether Bevy is foundational to USF; no separate non-Bevy consumer uses the same content extension surface, and the direct reference paths still share authored model algorithms. Compiling all workspace examples surfaced a stale ECS comparison call that had not adapted to the Kernel's typed `FieldInstance` input and `FieldRead` result. That example now constructs the stable mass Field identity and handles the explicit sample result. Vapor Rust 1.97.0 `cargo check --locked --workspace --examples`, scoped formatting/whitespace checks, and all three POC example runs passed. The gravity backend comparison retained zero observed state/Field error over 240 ticks; the oscillator comparison matched for 240 ticks. No tests were added or run.

#### Fifty-fifth consolidation slice — give Kernels a typed Core behavior contract

The Core now defines `Kernel<Inputs>` as typed evaluation from content-authored inputs to an associated output or error. The contract does not schedule execution, register participants, or publish the candidate output into Universe state. The POC `GravityKernel` implements it with explicit inputs containing the mass Field and settings, and a typed computed gravity Field output. The exact two-body path uses its own explicit input type while retaining the same content Kernel implementation and output Field contract.

This gives checklist 4.1 and 4.2 a real behavior contract and makes one concrete dependency/result path inspectable in Rust, without adding a universal Kernel registry or granting a Kernel state-transition authority. Dependency Field IDs are still checked at runtime and separately projected into inventory metadata; the type signature does not yet bind IDs, express dynamic applicability, or coordinate overlapping Kernels. It also does not define Classifier behavior, which remains a separate mechanism requiring its own evidence. Core stays backend-neutral. Workspace/example compilation and the gravity comparison executable are the behavior evidence; no tests were added or run.

#### Fifty-sixth consolidation slice — give Classifiers a distinct stateful behavior contract

Core now defines `Classifier<Inputs>` separately from `Kernel<Inputs>`. A classifier receives a content-defined subset and may retain recognition evidence across calls; the output type can express classification, uncertainty, or rejection semantics, though the current `ClassificationObservation` does not expose a distinct uncertainty representation. The contract does not choose a numerical model or publish Semantic State. `OrbitalClassifier` implements it with explicit `OrbitalClassificationInputs`, retains three-tick entry evidence keyed to the candidate pair, and returns `ClassificationObservation`; the POC coordinator still owns model selection and candidate state transition.

This advances changeset 5.1, 5.2, 5.4, and 5.6 while preserving the requested separation between classification and evolution. The classifier input is still PointMass-specific, source-subset selection remains POC-owned, and invalidation is an inherent POC operation rather than a Core lifecycle contract. No generic participant registry or SemState coupling was introduced. Workspace/example compilation and the gravity comparison executable are the behavior evidence; no tests were added or run.

#### Fifty-seventh consolidation slice — make Semantic State subject explicit

Core `SemanticState<T, Subject>` now carries a stable instance ID, an independently typed content-defined subject, and a typed value. Core does not define a universal subject enum or require subjects to be Phenomena; content can represent a Phenomenon, relation, collection, region, or another scope. Replacing the subject or value preserves the state instance ID.

The orbital POC uses `OrbitalSemanticSubject` to distinguish Universe-scoped trajectory mode from a pair-scoped recognized orbit. The transition updates the subject and value together inside the existing prepared coordinator candidate; runtime inspection projects the subject IDs separately from the semantic value. This advances changeset 1.5, 6.1, and 6.2 without putting POC subject categories in Core. Collection/region associations, general association validity, hierarchy, derivation, invalidation, and authority remain open. `cargo check --locked --workspace --examples` and the executable POC comparisons are the behavior evidence; no tests were added or run.

#### Fifty-eighth consolidation slice — keep Field-domain discovery optional

The POC's gravity algorithm needs to discover where its source mass is contributed. `FieldPhenomenonRelations` selects logical Phenomena for the mass Field; the constructed `MassField` exposes its distinct contributed addresses through `MassSourceField`; `GravityKernel` samples those addresses on that same Field representation. The source relation and the Field's sampling/domain behavior are separate and meet at the POC integration boundary.

This is concrete support for changeset 3.3 and 3.5, but it does not justify adding address enumeration to every Core Field. An analytical or continuous Field can have an unbounded domain, and a consumer may know the relevant query region without asking the Field to enumerate it. Keep Core `FieldRead` focused on sampling and leave domain/contribution discovery as an optional, content-defined capability until another authored participant combination demonstrates shared semantics. The checklist remains Partial because the current contract is specific to point-source mass and has no general discovery protocol. This decision preserves storage independence without prescribing a universal Field topology.

#### Fifty-ninth consolidation slice — allow stateful Kernels without granting authority

Core `Kernel<Inputs>::evaluate` now takes `&mut self`, matching the existing stateful shape of `Classifier<Inputs>`. A content-defined Kernel can retain mechanism-local state through ordinary Rust mutation; it need not add interior mutability solely because it implements the Core contract. The gravity Kernel remains stateless and implements both softened and unsoftened typed evaluations.

This directly supports the changeset's foundational allowance for stateful mechanisms (1.F4) without defining a common participant registry or ECS representation. Kernel evaluation still returns a candidate output or content-defined error and does not publish Universe state; input assembly, scheduling, and authority remain outside Core. Workspace/example compilation and the reference comparison executables are the behavior evidence; no tests were added or run.

#### Sixtieth consolidation slice — retain Field provenance through orbital classification

The classifier previously received the two PointMass contributors of the mass Field but not the Field's logical identity. That made the POC's Field-to-Classifier relation implicit at the integration boundary and left the recognized Semantic State associated only with the Phenomenon pair. `OrbitalClassificationInputs` now includes the source `FieldId`, and classifier entry evidence is keyed by both that Field and the candidate pair. A successful result carries the same Field identity into the typed Semantic State subject. Kepler continuation and element edits require the active Field/pair relation; changing Field identity therefore prepares the existing N-body fallback rather than silently continuing a model under a different source domain. Runtime projection exposes the Field identity in the semantic value while keeping the pair as the Phenomenon subject.

This gives one concrete authored integration path across Field, Classifier, Phenomena, and Semantic State (changeset 1.7, 4.4, 5.3, and 6.2) with an observable transition rule. It does not create a general relation type, flexible runtime classifier wiring, or Core authority mechanism; the gravity content still supplies the one mass Field and the classifier still consumes PointMass values. No automated tests were added or run. Workspace/example compilation, scoped formatting, and the existing executable comparisons are the verification evidence.

#### Sixty-first consolidation slice — validate the complete Phenomenon candidate before publication

The scheduled gravity transition already prepared physical and semantic candidates before writing them, but it assumed that the returned PointMass collection preserved the live Phenomenon identity set and used `expect` while mapping values back to entities. Publication now compares the complete candidate and live identity sets, prepares all typed state updates, and publishes only after both checks succeed. A mismatch records `CandidatePhenomenonSetChanged`; the current physical state and `OrbitalCoordinator` remain installed. This makes the gravity POC's single-writer candidate/commit boundary explicit for an invalid identity transition (changeset 7.1, 7.2, and 7.9).

The rule remains local to the POC's PointMass adapter. It does not define competing-mechanism resolution, multi-kernel contribution, general participant messaging, or Core authority. No automated tests were added or run. Workspace/example compilation, scoped formatting, whitespace checks, and executable comparison runs are the evidence for this slice.

#### Sixty-second consolidation slice — declare the classifier's Field dependency once

After the Field provenance slice, runtime classifier input included the mass Field ID, but `DefinitionInventory` still advertised an empty Field dependency list. `OrbitalClassifier::INPUT_FIELD_IDS` now declares the same mass Field domain alongside its existing Phenomenon input type IDs, and the inventory reads both from the concrete classifier type. The inspection surface no longer says the classifier is Field-independent while the runtime input says otherwise.

This corrects a concrete Rust/metadata mismatch and improves checklist 5.3 and 9.9. The string inventory remains descriptive and does not compile-time bind IDs to implementations; dynamic dependency selection is still unavailable. No automated tests were added or run. Workspace/example compilation and the executable comparisons are the verification evidence.

#### Sixty-third consolidation slice — exercise backend-neutral Core/runtime contracts from a no-Bevy consumer

The new `crates/integrations/usf-runtime-workbench-api/examples/non_bevy_consumer.rs` is a runnable consumer rather than an automated test. It defines a computed Field with `Vec<f64>` addresses and `Rc<Cell<f64>>` values, so the example demonstrates that `FieldRead` does not require `Ord`, `Send`, or `Sync`. It also constructs Core Phenomenon and Semantic-State values and implements a small `UniverseDefinition`/`UniverseState` using only `usf-runtime-workbench-api`. The example runs successfully, and `cargo tree --locked -p usf-runtime-workbench-api` shows only `usf-runtime-workbench-api` and `usf-core`.

This is concrete evidence for changeset 1.2 and 1.3's investigation of backend-neutral Core concepts, and 9.10's request to keep execution infrastructure replaceable where meaningful. It closes the narrow B08 Core/runtime-integration portability check for these contracts. It does not show that POC content can execute through a shared non-Bevy/Bevy host extension surface, decide whether Bevy should be foundational, or establish whole-system backend equivalence; at this checkpoint the POC package still contained Bevy integration. Those broader requirements remain open. No tests were added or run.

#### Sixty-fourth consolidation slice — separate authored POC content from runtime integration

The audit found that `usf-poc` combined the gravity content with Bevy registration, generated graph glue, runtime commands, observation DTO projection, and a dependency on `usf-runtime-workbench-api`. The POC library has now been reduced to authored simulation content: `GravityDefinition`, PointMass Phenomena, mass and gravitational Fields, the gravity Kernel, orbital Classifier and Semantic State, and the domain evolution logic. Its manifest now depends only on `usf-core`. `usf-gravity-runtime-adapter` owns the Bevy host binding, composition registration, workbench command/snapshot mapping, and inventory projection. The runtime-workbench binary selects this adapter; the generic UI library remains independent of POC content.

This directly advances changeset 1.1, 1.2, 1.5, 2.4, and 9.1/9.10 by separating the POC's content implementation from the application/runtime integration boundary without adding anything to Core. `cargo tree -p usf-poc` shows only `usf-core`; the adapter depends on POC, Core, runtime API, Bevy, and the composition-graph tool at build time. The same-definition gravity comparison, second-model oscillator comparison, and ECS relationship example still compile and run from their new adapter package. This does not yet provide one backend-neutral execution extension contract for independent content models, define general participant authority, or satisfy the broader Field/Phenomenon/Semantic-State hierarchy requirements. No tests were added or run.

#### Sixty-fifth consolidation slice — run authored Fields and a Kernel without the runtime adapter

`usf-poc/examples/content_field_gravity.rs` now builds the default `GravityDefinition`, resolves Mass Field contributors through its authored relationship, constructs and samples the Mass Field, evaluates the Gravity Kernel into a computed Gravity Field, samples that result at a world-space point, and advances the content's Phenomena by one gravity step. The example uses only `usf-poc` and Core contracts; it does not depend on the Bevy runtime adapter or workbench projection. The run reports two source Phenomena, a zero Mass Field sample at the probe, a finite nonzero Gravity Field vector, and updated position/velocity values for both Phenomena.

This advances changeset 1.2, 1.5, 3.1, 3.10, 4.1, and Scenario A by making a small authored-content path inspectable and executable at the POC boundary. `MassField::sample` canonicalizes scalar signed zero while preserving the distinction between an available zero contribution (`Some(0.0)`) and an absent sample (`None`). This example is not a general composition mechanism, does not make the Field or Kernel inventory generic, and does not establish authority or multi-domain interactions. Those checklist requirements remain open. No tests were added or run. Vapor Rust 1.97.0 ran the example successfully; scoped formatting and whitespace checks passed.

#### Sixty-sixth architecture review — record the current constituent-domain asymmetry

A checklist-driven review of scale and Semantic State found that the current packages do not yet treat Fields, Phenomena, and Semantic State as three peer constituent domains. `usf-bevy-host` stores typed Phenomena on ECS entities and associates each installed Rust state type with one `SpatialScale`; its explicit traversal list determines coarser-to-finer order independently of numeric labels. The generic host does not assume Scale 0. `usf-gravity-runtime-adapter` chooses Scale 0 for its PointMass Phenomena. The Bevy host's ordered `Field<K>` is instead a resource keyed by address, with no logical Field identity or scale association. The POC's computed mass/gravity Fields are derived from the selected Phenomenon membership for observation/evolution. Orbital Semantic State is a typed Core instance held within the gravity transition coordinator's resource, not a separately hosted, scale-associated participant.

This means the existing work satisfies useful pieces of changeset 8.1–8.2 (traversal order is separate from labels; the generic host has no Scale 0 assumption), but does not yet establish separate Field, Phenomenon, and Semantic-State scale hierarchies (8.3), cross-domain hierarchy relationships (8.4), or a peer runtime treatment for Semantic State and Fields (1.9, 6.1–6.2). The evidence points to an integration/content architecture gap, not a missing primitive scale type in Core. A common Core participant abstraction is not justified by this audit alone; next design work should use actual POC pressure to establish identities, scale membership, and relationships for Fields and Semantic State in the host while retaining distinct domain meanings.

The same review found that Core `FieldRead` already defines present values (including zero), absent samples, and implementation errors as distinct outcomes. The mass POC defines a total point-measure sample on every finite address, so an address without a source yields present zero. Error types remain content-defined and can distinguish unavailable data from invalid requests; Core does not force those error categories into a shared enum. The new standalone POC example exercises this path. This interpretation addresses changeset 3.10 at the contract level while leaving specific POC unavailable/error cases to authored types.

No code or tests were added in this review. Evidence is the current Core, Bevy host, and POC structure plus the successful standalone POC example and workspace example compilation recorded in the preceding slice.

#### Sixty-seventh consolidation slice — host scale-associated Field instances and keep edits coherent

The Bevy host can now install and retrieve a typed `FieldInstance` at an explicit configured `SpatialScale`, with the host enforcing one representation per `(FieldId, scale)` while Core identity and sampling contracts remain backend-neutral. The Gravity POC installs its Mass and Gravity Fields across its configured scale traversal: PointMass contributions are present at Scale 0, and the other currently empty scales receive valid empty-source Field representations. The runtime samples these hosted Mass and Gravity Fields for observation. After simulation advancement and accepted Phenomenon or orbital-state edits, the POC rebuilds the hosted representations from current Phenomena, the authored contributor relation, and the active gravity model. Contributor edits now synchronize Field representations before recording the edit and restore the prior relation if synchronization rejects the replacement.

This is concrete progress on changeset 1.8–1.9, 3.1–3.3, 3.6–3.9, and 8.3: Fields now have logical identity and scale-associated runtime representations, with contribution discovery driven by the existing authored POC relation. The implementation is deliberately host/content-local and does not add scale or ECS dependencies to Core. Empty-scale Fields are valid empty-source definitions in this POC, not evidence of meaningful multiscale representation. The three constituent domains still do not have peer hierarchies or authored cross-domain relationships; Semantic State remains held by the orbital coordinator; Field-to-Phenomenon relations remain POC-specific. Field synchronization is also a POC adapter step after state changes, not yet an enforceable shared authority or interaction contract. No tests were added or run.

One workbench projection gap remains explicit: `UniverseSnapshot.fields` is still empty for this POC, so the active Field ID/scale inventory is not yet listed as runtime inspection data. Field values are available through the existing computed-sample projection, now sourced from the hosted instances. This slice does not claim that the Fields page can enumerate hosted Field participants.

#### Sixty-eighth consolidation slice — host Semantic State independently from transition coordination

Orbital Semantic State is now installed in the Bevy runtime as a separately identified, typed participant associated with the POC's explicitly selected `POINT_MASS_SCALE`. Its storage no longer lives inside `OrbitalCoordinator`: the coordinator retains classifier evidence, transition provenance, and the active-model decision, while the semantic value and subject are hosted independently. The coordinated POC system prepares Phenomenon, Semantic State, and transition-resource candidates, validates the Phenomenon identity set and Semantic State identity, then publishes them together. Runtime edits and observation now read or replace the hosted Semantic State directly. A Field synchronization failure restores the previously accepted Phenomenon values, Semantic State, and transition data.

This is concrete movement on changeset 1.9, 6.1, 6.3, and 7.1–7.2, and partially on the peer-domain consideration in 1.9: Semantic State is no longer diagnostic data embedded in a coordinator, and its runtime instance has explicit identity and scale. The Core contract remains backend-neutral; Bevy hosting is an integration decision, and the POC still defines the actual orbital type and subject. This does not establish a general Semantic State enumeration/removal/lifecycle API, its own hierarchy or authored relationships, general authority transfer, or a reusable multi-domain integration protocol. POC `GravityState` still has content-specific knowledge of the orbital state ID and scale. The standalone host helper stages only the currently pressured Phenomenon/resource/Semantic-State combination and should not be read as a universal interaction mechanism. No tests were added or run. Vapor Rust 1.97.0 `cargo check --locked --workspace --examples` passed, and `definition_backend_comparison` ran 240 ticks with zero state and Field error.

#### Sixty-ninth consolidation slice — isolate runtime Field integration from GravityState

The Gravity POC's Field source selection, typed Mass/Gravity Field construction, compatibility preflight, and hosted Field publication now live in `gravity_poc_field_integration.rs`. `GravityState` retains the accepted state and coordinates the call, but no longer owns those Field-construction details. Positive-mass source selection used for orbital classification/handoff is colocated with the same Field-membership integration boundary; general Field construction remains in `usf-poc` content. This keeps the unique Field algorithms, POC relationship data, Bevy hosting, and runtime state coordinator in distinct modules without adding another Core contract or a universal relation framework.

This is a structural improvement to changeset 1.4–1.5 and 3.3, not a new simulation capability. The exact same authored mass-membership path still feeds Field sampling and orbital source selection. No tests were added or run. Vapor Rust 1.97.0 `cargo check --locked --workspace --examples` passed, and `definition_backend_comparison` again ran 240 ticks with zero state and Field error.

#### Seventieth consolidation slice — separate host Phenomenon identity from typed state

The Bevy host now stores stable `PhenomenonId` and content-defined `PhenomenonState<T>` as separate ECS components on each typed manifestation. The Core contract states that reusing one ID across typed or scale-specific manifestations denotes one logical Phenomenon; Bevy entity handles remain private storage. `Phenomenon::into_parts` lets storage adapters move identity and typed state apart without cloning the payload. Candidate evolution reconstructs typed Core Phenomenon values from those components, validates the unchanged ID set, and publishes typed state without replacing the identity component. The host still enforces ID uniqueness within each typed domain, while content may use one ID to link manifestations in different domains/scales.

This is concrete movement on changeset 2.1, 2.4, and 2.9 and supports the representation-independence intent in Living Research Map P01/R03. It keeps stable identity in Core and avoids making ECS entities public ontology. It does not create an alternate-representation transition, a general relationship graph, cross-representation consistency/authority, or a Phenomenon hierarchy. Repeated identity across types/scales currently has no explicit composition-time link or validation; that remains a real gap, not an implied guarantee. No tests were added or run. Vapor Rust 1.97.0 `cargo check --locked --workspace --examples` passed, and `definition_backend_comparison` ran 240 ticks with zero state and Field error.

#### Seventy-first consolidation slice — attach scale to each Phenomenon manifestation

The host previously stored one `PhenomenonDomain<T>` resource, which forced every manifestation of a given Rust state type to use one scale. Scale is now stored with each private `PhenomenonIdentity`; typed state and logical identity remain separate. A multi-scale registration resource records which typed collections exist, including empty collections, while allowing one authored state type to be installed at several scales. Identity uniqueness is scoped to a typed collection at a scale; repeated IDs across types or scales continue to identify one logical Phenomenon. State replacement and scheduled evolution are explicitly scale-scoped, so advancing one scale cannot publish over another scale's typed state. The POC now supplies the scale when registering its Phenomenon/Field/Semantic-State integration. The executable oscillator example runs the same state type at two scales under separate scale-specific evolution and compares both to direct authored evolution over 240 ticks.

This removes a host restriction relevant to changeset 2.4 and 8.4 without placing Scale in Core or claiming that scale labels are a hierarchy. It makes multi-scale typed manifestations representable; it does not define whether two manifestations are equivalent, how one is derived from another, how they stay consistent, or which one has authority. The oscillator example uses different IDs at the two scales, so it demonstrates independently hosted scale populations rather than alternate representations of one actor. The Gravity POC still has a single PointMass representation at Scale 0, so no broader multi-scale simulation behavior is claimed. The change improves per-manifestation identity/scale ownership but does not close 2.8, 8.5–8.8, or the multiple-membership/domain-relation requirements. Vapor Rust 1.97.0 `cargo check --locked --workspace --examples` and the existing 240-tick gravity and two-scale oscillator examples passed; no tests were added or run. A focused read-only review caught and corrected an over-restrictive cross-type uniqueness check before commit; identity reuse across typed manifestations remains supported.

#### Seventy-second consolidation slice — expose hosted Field identity separately from samples

The runtime observation previously returned no Field inventory even though the Gravity POC hosted Mass and gravitational Field instances at every configured scale. `UniverseSnapshot.fields` now reports the Mass and Gravity Field instances actually installed at the observation's selected scale, with their logical IDs, scale labels, value/address types, and analytical representation descriptions. Field samples remain in `computed_field_samples`; an analytical Field is not mislabeled as a finite stored collection merely because a workbench needs an inventory row. The runtime view now names these as Field representations and explains that representations without enumerable entries are sampled through the computed-field path.

This closes a concrete host-to-observation seam relevant to changeset 1.5 and 3.2 and makes the ID/representation distinction visible outside the Core contract. It does not create generic heterogeneous Field introspection, expose typed Field behavior through the runtime API, or make Field-to-Phenomenon membership generally discoverable; the POC projection names its two authored Field types. The runtime API remains outside Core. Vapor Rust 1.97.0 `cargo check --locked --workspace --examples` passed. No tests were added or run.

#### Seventy-third consolidation slice — expose and edit authored Field membership

The Gravity POC's content-authored Mass Field-to-Phenomenon membership was already runtime-editable through `SetFieldContributor`, but runtime observation hid the relation and the workbench could not use that command. `UniverseSnapshot` now carries a separate `FieldPhenomenonMembershipSnapshot` keyed by logical Field ID, with Phenomenon member IDs and the Phenomenon type IDs accepted by this content-owned edit path. The POC projects its Mass Field relation and identifies PointMass as the editable input type; the computed Gravity Field exposes no direct Phenomenon membership. The Fields page displays that relation once as logical Field membership, separately from scale-specific Field representations, offers removal per member, and offers adding the currently selected Phenomenon only when its authored type is eligible. Requests continue through the existing content command, so the POC remains responsible for validating and applying the change and rebuilding dependent Field representations and orbital semantics.

This improves changeset 1.7, 3.3–3.4, and 9.6 with one concrete inter-domain relation that can now be inspected and changed in the running POC. It does not generalize relationships into Core, make membership scale-local, add other relationship kinds, or provide graph-wide multi-selection actions. The runtime snapshot's eligibility list is an application integration capability, not a Core ontology. No tests were added or run. Vapor Rust 1.97.0 `cargo check --locked --workspace --examples`, the standalone `usf-runtime-workbench-ui` check, and `definition_backend_comparison` passed; the latter compared the Bevy host against the authored reference for 240 ticks with zero state and Field error.

#### Seventy-fourth consolidation slice — simulate PointMass as its Core Phenomenon

The POC definition already authored `Phenomenon<PointMassState>`, but gravity and orbital algorithms then copied its ID, mass, position, and velocity into a second `PointMass` struct. That meant the principal actor in the POC was a Phenomenon at the runtime boundary but a parallel record throughout the domain algorithms. `PointMass` is now a type alias for the authored `PointMassPhenomenon`; gravity stepping, orbital classification/evolution, and the backend examples pass that same identity-bearing Core value. Candidate updates modify only its typed state, and the Bevy integration still projects the typed state's mass and position into the separate `MassSource` Field input. Field-to-Phenomenon membership remains its own relation keyed by logical IDs.

This directly improves changeset 2.1, 2.4, 2.9, 4.9, and 9.1–9.2 and removes a parallel ID-bearing data representation from the POC gravity/orbit path. It does not make the Core Phenomenon identity a storage handle, merge Field contributions into actor state, or establish general authority and relationship contracts. The remaining `PointMass` name is an alias only; it has no separate data layout. No tests were added or run. Vapor Rust 1.97.0 `cargo check --locked --workspace --examples`, `content_field_gravity`, `ecs_entity_gravity`, and `definition_backend_comparison` passed; the reference/Bevy run again matched state and Field samples exactly for 240 ticks.

#### Seventy-fifth consolidation slice — make orbital element properties POC-authored

The six editable scalar property IDs, their canonical ordering, and conversion to/from `OrbitalElements` now live beside that POC value in `usf-poc`. Runtime semantic-state projection maps the POC declaration to inspection scalars; edit decoding uses the same order and IDs when rebuilding the typed value; and the runtime inventory description lists the declared nested scalar fields. The runtime adapter no longer owns a parallel set of orbital property constants or a second struct-field mapping.

This improves changeset 9.9 and supports 1.5, 6.1, and 6.4 by making the existing semantic editor's concrete schema traceable to the POC-authored value. It is intentionally limited to `OrbitalElements`; it does not add Core reflection, a property registry, or a general metadata-binding contract. The inventory still describes the nested fields in text rather than a recursively structured schema, and remains descriptive. No tests were added or run. Vapor Rust 1.97.0 `cargo check --locked --workspace --examples`, the 240-tick `definition_backend_comparison` executable, and the standalone runtime-workbench compile passed.

#### Seventy-sixth consolidation slice — give the two gravity laws distinct Kernel identities

The softened gravity evaluator remains `GravityKernel`; the unsoftened inverse-square evaluator is now a separate `UnsoftenedGravityKernel` with its own POC definition ID and typed `Kernel<UnsoftenedGravityFieldInputs>` implementation. Both consume the same storage-independent mass Field boundary and produce a `FieldInstance<GravitationalField>` under the same logical output ID. Their common source-position sampling and Field construction stays in one private helper. The runtime inventory describes both implementations and their shared input/output Field IDs. The POC's orbital coordinator still selects between them by regime, so this does not add a generic Kernel composition, arbitration, or substitution mechanism.

This advances changeset 4.5, 4.7, and 4.8 by turning two alternative gravity laws into independent, inspectable POC Kernel implementations while preserving their shared data boundary. It adds no Core dependency or execution framework. No tests were added or run. Vapor Rust 1.97.0 `cargo check --locked --workspace --examples`, standalone runtime-workbench compilation, and the 240-tick same-definition reference/Bevy comparison passed with zero state and Field error.

#### Seventy-seventh evidence update — reconcile current B08 portability and source-size records

The current tree still contains `crates/integrations/usf-runtime-workbench-api/examples/non_bevy_consumer.rs`; it is a runnable example, not a Cargo test. Running it succeeds and reports Core Phenomenon, Semantic-State, Field, and runtime API use. `cargo tree --locked -p usf-runtime-workbench-api` resolves only `usf-runtime-workbench-api` and `usf-core`, confirming no Bevy dependency. The current checklist now records B08's narrow consumer portability check as done while retaining the open whole-system gate: one shared content extension contract used by independent hosts, the second authored model, and failed-transition comparison.

A fresh tracked-file count at this commit is 14,882 Rust lines and 24,421 total tracked text lines (5,295 Markdown; 3,967 Cargo.lock). This updates the earlier cleanup checkpoint inventory and confirms that the roughly 20,000 figure referred to Rust across packages rather than Core. Runtime UI remains the largest Rust package at 6,025 lines; Core is 240 lines. These counts are descriptive, not quality targets. The checklist and map now use the same current totals. No tests were run.

#### Seventy-eighth consolidation slice — author orbital evidence persistence in the POC definition

The hardcoded three-observation entry threshold is now a nonzero typed `OrbitalClassifierDefinition` held by `GravityDefinition`. The classifier retains that authored threshold and continues to own only its transient evidence keyed to the current source Field and Phenomenon pair. The Bevy POC runtime and the direct reference path both initialize their coordinator from the same definition value; neither host chooses its own default. Invalid observations clear accumulated evidence, and changing the Field/pair starts a new evidence run. The invariant is written down in `crates/content/usf-poc/INVARIANTS.md`.

This advances changeset 5.4 and 9.9, with a small 1.6 improvement: classification persistence is now a POC-authored, modifiable definition value rather than an implementation constant duplicated or hidden in host wiring. It does not separate model selection from the coordinator, add exit hysteresis, make classifier dependencies dynamic, or introduce a Core policy/configuration framework. No tests were added or run. With Vapor Rust 1.97.0, `cargo check --locked --workspace --examples` succeeded, and the 240-tick `definition_backend_comparison` executable still produced exact state and Field agreement, entering Kepler mode on tick 3 under the default threshold.

#### Seventy-ninth consolidation slice — make orbital regime selection an explicit POC decision

The source and classification criteria that choose between the existing N-body and Kepler regimes now live in `orbital_model_selection`. It turns orbital classification observations into typed entry decisions and checks active Field identity, pair presence, and complete positive-mass source membership before either continuing Kepler evolution or returning to N-body. `OrbitalCoordinator` consumes those decisions, prepares the selected evolution candidate, updates the POC Semantic State/coordinator candidate, and leaves publication to its caller. The same selection boundary validates live orbital-element edits, so edit applicability and step applicability use the same current Field/pair conditions.

This advances changeset 4.6 and 5.1, 5.6, and 5.7 by separating the POC's selection rules from classifier evidence, numerical evolution, and final state publication. It remains content-specific to the two current gravity regimes; it adds no Core selector contract, model registry, general authority transfer, or new scenario domain. No tests were added or run. With Vapor Rust 1.97.0, `cargo check --locked --workspace --examples` succeeded, and `definition_backend_comparison` retained zero state and Field divergence for all 240 ticks with the Kepler transition on tick 3.

#### Eightieth consolidation slice — make orbital classification evidence coherent by construction

`ClassificationObservation` no longer combines an optional candidate, a separate readiness flag, and a raw evidence count. It is a `NoCandidate` outcome with a reason or a `Candidate` outcome containing the classification and `ClassificationEvidence`. Evidence carries nonzero observed and required counts, and confirmation is derived by comparing them. This means callers cannot represent “ready without a candidate,” “candidate with zero evidence,” or disagreeing readiness and count values. The POC selector now makes its entry decision directly from the typed candidate/evidence variant. The authored threshold and runtime/reference behavior are unchanged.

This improves changeset 5.4 and 5.6 by strengthening the content-defined classifier result at the actual POC boundary; it adds no Core classification schema or generalized evidence framework. The invariant is recorded in `crates/content/usf-poc/INVARIANTS.md`. No tests were added or run. With Vapor Rust 1.97.0, `cargo check --locked --workspace --examples` succeeded and `definition_backend_comparison` retained zero state and Field divergence for all 240 ticks, entering Kepler mode on tick 3.

#### Eighty-first cleanup slice — remove a test-only setup API and clarify the invariant document

`radial_fall_masses()` was a public helper whose documentation said it existed for classification/fallback tests. There are no remaining callers or content scenarios that use it, so it has been removed from the POC surface. `INVARIANTS.md` now states its purpose directly and no longer repeats a separate historical verification-status section; cleanup history remains in this map.

This is a narrow changeset 1.6 cleanup: remove an API with no current behavioral or contractual role, without changing the authored two-mass scene or simulation behavior. No tests were added or run. With Vapor Rust 1.97.0, the workspace/examples check and 240-tick definition/backend comparison succeeded with exact state and Field agreement.

#### Eighty-second consolidation slice — stage and preflight complete POC transitions

Scheduled gravity evolution now stages its PointMass Phenomena, orbital Semantic State, and coordinator candidate without replacing live values. Runtime edits and scheduled steps then use one `publish_transition` path: it validates candidate PointMass state and the installed Semantic-State identity, constructs all replacement Mass and Gravity Field instances from candidate state and authored membership, and preflights their compatibility with the hosted Field representations. After that synchronous preflight, one host call publishes Phenomena, Semantic State, coordinator/membership data, and Fields. The previous command- and step-specific rollback snapshots are removed. A failed stage or preflight leaves these authoritative values unchanged; step errors remain available to runtime status reporting.

This sharpens the concrete authority and failure boundary for changeset 7.1, 7.2, 7.9, and 9.2 while keeping it in `usf-gravity-runtime-adapter`; it adds no Core contract, universal authority mechanism, or new scenario domain. The guarantee depends on the current synchronous host call and its preflighted replace operations, so it does not claim atomicity across arbitrary Bevy observers, concurrent systems, or other backends. `crates/content/usf-poc/INVARIANTS.md` records this scope. With Vapor Rust 1.97.0, scoped formatting, `cargo check --locked --workspace --examples`, and the 240-tick `definition_backend_comparison` executable are the mechanical and behavioral evidence; the comparison retained zero state and Field divergence. No tests were added or run.

#### Eighty-third architecture clarification — keep one accepted orbital regime authority

A checklist review found that `ActiveModel` is read by evolution and described as part of the orbital classification. Moving it to `OrbitalCoordinator` would either create a second current-regime value beside Semantic State or make Semantic State a passive report, while the changeset explicitly allows Semantic State to influence quantitative state. The POC boundary is clarified instead: the classifier emits candidate evidence, `orbital_model_selection` decides transitions, the coordinator prepares them, and `OrbitalSemanticState` stores the one accepted model used by evolution. Classifier evidence, coordinator diagnostics, and trajectory provenance remain separate. The inventory and type/module documentation now state these roles, and the checklist marks 6.10 met for this concrete POC case while retaining 5.1 as partial because the broader mechanisms are not independently composable.

This is a checklist-grounded clarification for changeset 5.1 and 6.10, with no change to simulation behavior, Core contracts, or authority granularity. It is not a universal rule that every model choice belongs in Semantic State; if a future classification may validly persist under multiple evolution regimes, that distinction will need a separate explicit design with one current-regime authority. Scoped formatting, `cargo check --locked --workspace --examples`, and the 240-tick `definition_backend_comparison` executable are the evidence. No tests were added or run.

#### Eighty-fourth consolidation slice — require an installable initial Gravity Definition

`GravityDefinition::new` previously rejected duplicate identities but allowed invalid settings and PointMass values; `with_settings` could introduce invalid settings without an error. Runtime initialization then silently skipped either Field when initial Mass or Gravity Field construction failed, leaving a partially installed Universe. Definition creation and its settings/contributor builders now validate the complete candidate first: settings, unique and physically valid Phenomena, authored source membership, both initial Field constructions, and Gravity Field samples at every initial target location. This catches overflow when individually finite coincident mass contributions sum to a non-finite value and when initial acceleration cannot be represented. Invalid replacements leave the existing definition unchanged. Runtime field installation now treats successful construction as a validated-definition invariant instead of silently omitting a Field. Later positions may still produce numerical sample errors and remain subject to transition failure handling.

This makes the POC's concrete definition-to-runtime integration enforceable for changeset 1.F5 and Scenario A, tightens invalid/unavailable distinctions under 3.10, and prevents partial initialization under 7.9. Validation remains specific to `GravityDefinition` and PointMass gravity; no Core validation framework or generic lifecycle was added. The public `with_settings` builder is now fallible, and current consumers compile against that explicit failure path. This validates installation and initial target samples, not all future samples or trajectories. With Vapor Rust 1.97.0, scoped formatting, `cargo check --locked --workspace --examples`, `content_field_gravity`, and `definition_backend_comparison` are the available evidence. No tests were added or run.

#### Eighty-fifth consolidation slice — reject incoherent orbital Semantic State

The accepted orbital regime is stored in POC Semantic State and is consumed by evolution. That made coherence between the value and its subject part of the POC's actual validity boundary: trajectory mode must describe the Universe and carry no orbital elements; Kepler mode must describe a pair and carry valid elliptic elements. Barycenter position and velocity must be finite in either regime. Candidate preparation now rejects incoherent input before evolution and rejects incoherent candidate state before final transition publication. Thus invalid values introduced through the POC's currently public state access cannot enter evolution or be published as an accepted regime.

This sharpens changeset 6.8 and the concrete failed-transition boundary in 7.9, while preserving the single accepted-regime authority documented in slice 83. It remains a gravity/orbital POC validity rule: it does not add a Core validity lifecycle, restrict public Semantic-State mutation at compile time, or define how arbitrary Semantic State should invalidate. Nor does the check establish the full correctness of orbit classification or evolution. The invariant is recorded in `crates/content/usf-poc/INVARIANTS.md`. With Vapor Rust 1.97.0, scoped formatting, `cargo check --locked --workspace --examples`, and the 240-tick `definition_backend_comparison` executable are the mechanical and behavioral evidence. No tests were added or run.

#### Eighty-sixth consolidation slice — project distinct Phenomenon types into one Field

The POC now defines an `AnchoredMassState` Phenomenon with only mass and fixed position, distinct from the moving `PointMassState` with velocity. A POC integration function projects anchored Phenomena selected by the authored Field-to-Phenomenon relation into the same `MassSource` value used by the mass Field. The new `heterogeneous_mass_field` executable combines those anchored contributions with a moving PointMass source, constructs one scalar mass Field, evaluates the existing gravity Kernel, and advances a separate PointMass target through that computed vector Field. The runtime definition inventory includes the second type and its properties. The default `GravityDefinition`, app scene, and runtime editing path are unchanged and still compose PointMass only.

This gives concrete Scenario A evidence for changeset 2.3, 3.4–3.5, and 9.2, and shows that the gravity Kernel consumes a Field without depending on the contributing Phenomenon state type. It remains a POC example, not heterogeneous production `GravityDefinition` composition, multi-type Bevy system registration, or proof of a shared neutral execution extension contract; those limitations are retained in the checklist. No Core contract or test was added. With Vapor Rust 1.97.0, scoped formatting and `cargo check --locked --workspace --examples` succeeded, and `cargo run --locked -p usf-gravity-runtime-adapter --example heterogeneous_mass_field` advanced a target for 240 ticks through the mixed-source Field.

#### Eighty-seventh consolidation slice — compose heterogeneous Phenomena in the production Gravity Definition

The production POC now allows `GravityDefinition` to author separate `PointMassState` and `AnchoredMassState` collections. Definition validation enforces unique logical IDs across both collections, validates anchored mass/position state, and validates the initial Mass and Gravity Fields from the same Field-to-Phenomenon membership relation. The runtime installs both typed collections separately. Its Bevy adapter gives PointMass evolution a read-only, same-scale view of AnchoredMass Phenomena; this avoids storing a second authoritative anchor snapshot in a transition resource. Both types project into the POC's shared `MassSource` Field input, but only PointMass targets evolve. The N-body source rebuild preserves source-only values, anchored contributors force the softened trajectory path instead of isolated-pair Kepler evolution, and live Field contributor edits and observations recognize both types. The `heterogeneous_mass_field` executable now instantiates this production definition/runtime path for 240 ticks; the default two-mass definition remains unchanged.

This advances changeset 2.3, 3.4–3.5, 4.9, 7.1, and 9.2 with production Scenario A integration while keeping all new policy in the POC or Bevy backend adapter. It does not add Core contracts, generalize arbitrary cross-type interaction beyond the concrete typed host operation, allow anchored-state editing, or claim a neutral execution extension contract. No tests were added or run. With Vapor Rust 1.97.0, scoped formatting, `cargo check --locked --workspace --examples`, and the 240-tick production example are the mechanical and behavioral evidence.

#### Eighty-eighth consolidation slice — expose enumerable Mass Field source samples

The continuous analytical Mass Field already exposed distinct source positions to the gravity Kernel, but runtime inspection returned no scalar Field entries. `GravityState::observe` now samples the Mass Field at those representation-provided positions and returns them as enumerable address/value entries. The entry contract now says these are sampleable inspection hints, not stored values or an exhaustive Field domain. The workbench can therefore select and visualize actual scalar Field values while the computed gravity Field remains sampled through explicit probes.

This advances changeset 3.3 and 9.2 through the existing optional POC discovery boundary (`MassSourceField`); it adds no enumeration requirement to Core and does not imply a finite grid or complete sampling of continuous space. No tests were added or run. With Vapor Rust 1.97.0, scoped formatting, `cargo check --locked --workspace --examples`, and the 240-tick heterogeneous production example succeeded.

#### Eighty-ninth consolidation slice — edit anchored Phenomenon state through staged runtime publication

The runtime command path now recognizes both PointMass and AnchoredMass properties. Anchored mass and position edits produce a candidate anchored collection; the POC validates its values and identity set, recalculates the mass/Gravity Fields from candidate state, checks hosted Field compatibility, and publishes the anchored state alongside the accepted Semantic State and coordinator data. Automatic evolution still mutates only PointMass targets. A shared POC projection converts selected anchored contributors to zero-velocity PointMass source values only for the existing orbital integration; `MassSource` remains the gravity Kernel's actual Field input. Changes to effective positive-mass sources invalidate or fall back from orbital mode through the same transition logic. The heterogeneous executable now changes one anchor's mass at runtime and displays the updated source-address samples.

This advances changeset 2.5, 2.7, 7.1, 7.9, and 9.2 by making both authored Phenomenon types meaningfully mutable in the running Universe while preserving source/target and authority distinctions. It does not add anchored Phenomenon lifecycle creation/removal, automatic anchor motion, or a Core property-editing contract. No tests were added or run. With Vapor Rust 1.97.0, scoped formatting, `cargo check --locked --workspace --examples`, and the 240-tick heterogeneous production example—including the mid-run anchor edit and rebuilt Field samples—succeeded.

#### Ninetieth consolidation slice — preserve Phenomenon identity across a typed representation change

The runtime command protocol now has a content-validated request to replace one Phenomenon's typed representation while retaining its logical ID. The Gravity POC implements PointMass→AnchoredMass by preserving mass and position, and AnchoredMass→PointMass by preserving mass and position and initializing velocity to zero. Both transitions use `Phenomenon::replace_state`, retain authored Field membership, reject identity collisions, and rebuild Fields through the normal staged publication path. The POC snapshot exposes supported target types; the Phenomena inspector renders those actions without hardcoding POC types, and its selection remains keyed by Phenomenon ID. The executable converts an anchored source to a moving PointMass mid-run and prints the retained ID and new type.

This advances changeset 2.1, 2.9, 7.8, and 9.2 with one concrete runtime representation transition. Migration rules are explicitly gravity-POC content policy; Core does not define compatible state transfer, simultaneous manifestation authority, or a generic representation editor. No tests were added or run. With Vapor Rust 1.97.0, scoped formatting, `cargo check --locked --workspace --examples`, and the 240-tick heterogeneous example through both transitions succeeded.

#### Ninety-first consolidation slice — give both mass Phenomenon types a runtime lifecycle

The production Gravity POC runtime command now creates and removes both `PointMass` and `AnchoredMass` values. Creation parses each type's own required typed properties, allocates identity in one shared high-water sequence, and adds the new ID to the authored Mass Field contributor relation. Removal resolves the ID across both typed collections, refuses permanent Mass A/B identities regardless of their current representation, removes the logical contributor relation, and stages the candidate Phenomena, Semantic State, and rebuilt Fields through the existing publication boundary. The runtime inspector's existing duplicate/remove actions therefore work for either known mass type. `heterogeneous_mass_field` now creates an AnchoredMass at tick 96, observes its source position and scalar value in the Mass Field, removes it at tick 108, then observes the source absent at tick 120.

This advances changeset 2.3, 2.7, 3.4, and 9.2 within the existing gravity content; it does not add arbitrary type registration, an extensible lifecycle framework, or a Core contract. The two POC types still have distinct property schemas and only PointMass values evolve automatically. With Vapor Rust 1.97.0, scoped formatting, `cargo check --locked --workspace --examples`, and the 240-tick heterogeneous executable succeeded. No tests were added or run.

#### Ninety-second consolidation slice — make runtime workbench package ownership literal

The runtime workbench is now one `usf-runtime-workbench` package containing the executable and its UI, runtime exchange protocol, and POC-to-host integration as focused internal modules (`ui`, `runtime_api`, and `poc_runtime`). The former standalone `usf-runtime-workbench-ui`, `usf-runtime-workbench-api`, and `usf-gravity-runtime-adapter` packages no longer exist. Their code moved into the app that owns the actual workflow; the runtime protocol therefore no longer claims a separate reusable library boundary. `usf-definition-workbench` replaces the ambiguous `usf-comptime-workbench` package name. The Rust composition graph and generic Bevy host remain separate packages because their responsibilities are distinct from the runtime app itself.

This changes package and module ownership, not the USF ontology: `usf-core` and `usf-poc` remain separate, and the runtime UI remains outside both. It also invalidates the earlier narrow B08 evidence that relied on a standalone runtime API package with a Bevy-free dependency tree. The renamed `runtime_protocol_example` still exercises the protocol types as an app example, but it runs within a package whose dependency set includes Bevy. A genuinely independent Bevy-free consumer check is open again; the earlier runnable evidence remains historically accurate for its dated package layout but no longer describes the current code. This consolidation does not decide whether Bevy should become foundational to Core or whether a smaller independently useful Definition/State contract belongs there.

With the installed Rust 1.97.0 toolchain, `cargo check --workspace --examples` succeeds after the move. No tests were added or run. The current package manifests and README use matching app package names, and the app-specific protocol invariants now describe its actual scope.

#### Ninety-third consolidation slice — make runtime inspection consume authored definitions

`UniverseDefinition::inventory()` now reaches the runtime workbench app shell as immutable definition data; it is no longer stored in the mutable run session or copied on every frame. Field and Phenomenon pages use the matching authored definition to display property names, Rust types, and descriptions. The Semantic State page now inspects the observed semantic value as its authored record, shows declared properties and subjects, and submits generic `SetSemanticStateValue` edits; it no longer converts orbital records into a page-specific orbital-elements editor. The POC still validates and applies those edits.

The spatial provider now projects any observed 3D vector property into a point representation, or a selected vector property anchored at another selected vector property, without filtering on the `point-mass` type. Layer controls offer the observed vector properties; the same options work across Phenomenon types. Phenomenon properties no longer use a fake Scale 0 Field address, and the Universe inspector no longer describes every selected actor as a mass. The duplicate unused `Dataset::Phenomena` projection was removed, and Phenomena and Semantic State pages now share the common default view-layer set. Semantic-state observations expose the top-level property IDs their content edit path accepts, so the generic page gives controls only to values the content can update and keeps diagnostic values read-only.

This changes no Core contract or orbital algorithm, but it does tighten the POC-to-workbench command adapter: a complete semantic record can be submitted while only the `elements` property is mutable; edits to the other observed properties are rejected. The static initial view still names the default POC's `position`, `velocity`, and gravity Field choices, so full definition-driven view defaults remain open. The exact runtime-workbench organization and visual flow have not been manually reviewed in a launched window. Current Rust source totals 15,579 lines: runtime UI 6,184; POC content 2,417; runtime POC adapter 1,700; Core 342. With Vapor Rust 1.97.0, formatting of the files changed in this slice and `cargo check --locked --workspace --examples` pass; `definition_backend_comparison` reports zero state and Field error through 240 ticks. No tests were added or run.

#### Ninety-fourth consolidation slice — remove the orbital schema decoder from the viewport

The Universe viewport no longer decodes the POC's `orbital-semantics` record into a workbench-only `OrbitalSemantics` DTO. Its model label, barycenter marker, and relative-state diagnostic were decoration over data already exposed by the generic Semantic State inspector and Phenomenon/vector layers. Orbit history, prediction, and one-period geometry continue through the existing trajectory provider and path representation; live orbital elements remain editable through the generic Semantic State page and POC command validation. The provider/type/source variants and viewport code removed here contained no orbit solver or classifier behavior.

This removes a hard-coded content schema dependency from the viewport without changing POC evolution. Static default property IDs remain POC-specific, and a launched-window review is still outstanding. Current Rust source totals 15,360 lines, including 5,965 runtime UI lines. Workspace/example compilation and the 240-tick comparison passed after this removal; no tests were added or run.

#### Ninety-fifth consolidation slice — make the POC's single scale explicit

The host POC adapter now prepares, validates, installs, and publishes the Mass and Gravity Field pair only at the POC's declared `POINT_MASS_SCALE`. Its previous scale traversal loop and fallback to empty or hosted Phenomena at any other scale were dead weight: the current definition registers only this one scale. Generic multi-scale traversal remains the host's responsibility, while the POC does not pretend to contain multi-scale Field data. The unused `use_provided_masses` alternative graph helper was deleted; the checked-in graph uses `scene`.

This is limited to the POC runtime adapter and does not alter the Core or host contracts. Rust source totals 15,314 lines, including 5,965 runtime UI lines, 2,417 POC content lines, 1,654 POC runtime-adapter lines, and 342 Core lines. `cargo check --locked --workspace --examples` and the existing 240-tick comparison passed with zero state and Field error. No tests were added or run.

#### Ninety-sixth consolidation slice — share the Field-membership transition path

Changing whether one Phenomenon contributes to the Mass Field now routes through the same candidate validation and publication path used for Phenomenon edits and lifecycle changes. This removes a second local copy of coordinator reset and transition publication. The command still forces an orbital discontinuity when membership actually changes, preserving its previous behavior; unchanged membership remains a no-op. `cargo check --locked --workspace --examples` and the 240-tick comparison pass. Rust source is 15,296 lines, with 1,636 in the POC runtime adapter. No tests were added or run.

#### Ninety-seventh consolidation slice — remove unused generated graph-inspection metadata

The runtime workbench's build script still validates the authored Rust composition graph and generates the Rust calls used to register the POC Definition. It also generated a second static description of every compiled node, input, and Field access, exposed through `compiled_composition()`. Nothing in the workbench consumed that description. The generated DTOs, static, public accessor, and one catalog variant targeting the already-removed `use_provided_masses` helper are deleted. Build-time graph validation and execution generation remain intact; this does not remove the comptime graph model or change POC behavior.

This is a narrow changeset 1.6 cleanup: metadata with no current behavioral or inspection consumer is removed instead of retained as a speculative API. It does not resolve the larger authored-metadata duplication or establish a runtime editable graph. Current Rust source totals 15,206 lines: runtime workbench 8,863 (including 5,965 UI lines), POC content 2,498, POC runtime adapter 1,631, definition workbench 1,323, composition graph 1,146, Bevy host 1,034, and Core 342. These counts are from the current `crates/**/*.rs` files and supersede the earlier snapshot counts; the UI and POC remain the principal simplification surfaces. Vapor Rust 1.97.0 `cargo check --locked --workspace --examples` succeeds, and `definition_backend_comparison` retains zero state and Field divergence for all 240 ticks. No tests were added or run.

#### Ninety-eighth consolidation slice — share read-only value rendering across runtime views

The Phenomena inspector, Scales page, and Universe computed-sample inspector each carried their own recursive renderer for the same read-only `InspectableValue` variants. They now call one UI helper for scalars, vectors, text, Phenomenon references, opaque values, records, and sequences. Callers keep their existing scalar precision, so this removes a maintenance fork without changing the displayed format. The editable Semantic State renderer and Field value editor remain separate because they enforce distinct edit rules and emit different commands.

This is a workbench-only consolidation following the checklist's 1.6 simplicity constraint. The helper is downstream display code; it adds no Core or POC schema knowledge and does not change observation or orbit behavior. Rust source is now 15,141 lines, with 5,900 in the runtime UI and 8,798 in the runtime workbench package. Vapor Rust 1.97.0 `cargo check --locked --workspace --examples` succeeds; `definition_backend_comparison` retains zero state and Field divergence through 240 ticks. No tests were added or run. The app has not been launched for a visual review, so this is not a UI acceptance claim.

#### Ninety-ninth consolidation slice — evaluate the prepared Mass Field directly

The POC definition validator and runtime adapter previously projected PointMass values into a Mass Field, then invoked a convenience function that projected the same values and built another Mass Field for the gravity Kernel. Runtime candidate preparation also built the source list solely to reconstruct that duplicate. The integration now constructs one candidate Mass Field and passes that exact instance to the Kernel. The resulting Gravity Field is paired with and published alongside the same Mass Field. The exact isolated-pair regime still selects `softening: None`; softened N-body uses the authored setting. The POC's standalone direct gravity helper follows the same Field-to-Kernel path.

This gives a concrete implementation to the changeset's Fields→Kernel dependency: the Kernel consumes the prepared Mass Field itself, while the POC adapter owns construction and publication. It removes one source projection/Field construction per gravity Field build and makes the runtime's two authored Fields share one input instance. `crates/content/usf-poc/INVARIANTS.md` records that relationship. No Core contract or orbit policy changed. Current Rust source is 15,144 lines (runtime workbench 8,800; POC content 2,499; Core 342). Vapor Rust 1.97.0 `cargo check --locked --workspace --examples` succeeds, and the 240-tick definition/backend comparison retains zero state and Field error. No tests were added or run.

#### One-hundredth consolidation slice — keep authored gravity settings in the Definition

`GravityState` cached a copy of `GravitySettings` even though it also owned the immutable `GravityDefinition` from which that value came. The adapter now reads settings directly from that Definition for reset, trajectory observation, transition preparation, orbit handoff, and Semantic State edits. This removes one duplicate value and avoids a second runtime source of truth; runtime state remains independently mutable where it actually changes, such as Phenomena, Semantic State, Field membership, simulation time, and history.

This is changeset 1.6/9.9 cleanup within the downstream POC adapter, not a Core or content model change. The 240-tick reference/Bevy comparison retains exact state and Field agreement, and `cargo check --locked --workspace --examples` succeeds. Current Rust source is 15,141 lines; the POC runtime adapter is 1,630 lines. No tests were added or run.

#### One-hundred-first consolidation slice — let Phenomenon selection use its actual identity

Runtime workbench multi-selection held `SelectionKey::Phenomenon(PhenomenonId)` even though Phenomenon was its only selectable entity kind. The wrapper and its repeated unwrap mapping are removed; selected IDs are now carried directly. The Phenomena page also exposes a group removal action for selected runtime Phenomena, dispatching the existing per-ID runtime command for each eligible selection. The POC still validates each removal independently, so permanent default masses and other rejected cases report their actual rejection while accepted changes take effect. This adds a missing common selection action without adding a batch mutation contract to Core or POC.

The Phenomena page now shows the number of accepted changes or the POC's returned errors. The app requests a repaint after processing commands so the result appears with the refreshed observation. This is app behavior downstream of the existing runtime command and observation contracts; it does not change gravity, orbit, or Core. Current Rust source is 15,188 lines (runtime UI 5,947; POC content 2,418; POC runtime adapter 1,630; Core 342). Vapor Rust 1.97.0 `cargo check --locked --workspace --examples` succeeds, and `definition_backend_comparison` retains zero state and Field divergence for all 240 ticks. No tests were added or run. The app was not launched, so this is not visual acceptance of the interaction.

#### One-hundred-second consolidation slice — share mutation feedback between runtime pages

The Fields and Phenomena pages had separate copies of the same result-state and colored-label behavior. Both now use one small workbench feedback component. It distinguishes accepted edits from individual rejected commands, so partial success is visible without reducing errors to a page-wide red status. The pages retain their own selection and command behavior; this helper does not enter the runtime API or POC.

This is a small UI consistency pass under changeset 1.6 and the broader request to remove duplicated page behavior. It makes no claim that either page's overall layout is coherent and has not been visually reviewed in a launched app. Rust source is 15,190 lines, including 5,949 runtime UI lines. Vapor Rust 1.97.0 `cargo check --locked --workspace --examples` succeeds. No tests were added or run.

#### One-hundred-third consolidation slice — derive default view sources from observation

The runtime viewport and Phenomena/Semantic-State page view defaults no longer name POC property IDs or the `gravity-acceleration` Field. They select available 3D vector Phenomenon properties and computed Field sample types/IDs from the first Core-contract snapshot, then pair those requests with reusable workbench representations. The POC's present observation still supplies the expected PointMass and gravity layers, but another content package can provide different identifiers and Field names.

This improves the downstream boundary under changeset 1.1/1.2 and reduces a set of fixed POC assumptions. Core snapshots do not currently identify a property as a spatial position; the point layer uses the first observed finite 3D vector property as a presentation heuristic. The UI makes no ontology claim, and the heuristic may need explicit content-provided view hints if multiple vector properties make the default ambiguous. `cargo check --locked --workspace --examples` succeeds; the 240-tick gravity/orbit comparison retains zero state and Field divergence. Rust source is 15,231 lines, of which runtime UI is 5,990. No tests were added or run, and the app was not launched for visual acceptance.

#### One-hundred-fourth consolidation slice — make spatial controls follow the configured property

The Phenomena page's location checks and the runtime viewport's drag gizmo previously assumed the property ID `position`, even after a user chose a different point property. Those checks now read the active point provider's configured property. A drag retains that property ID through the edit command, and the gizmo only starts from a point belonging to that configured property. The generic provider menu also derives vector-property choices in one shared place instead of preferring literal POC IDs `position` and `velocity`; empty-state copy refers to Phenomena rather than masses.

This carries the observation-driven source choice through its interactive behavior, so view configuration and mutation target no longer diverge. The first/second observed vector property choices remain presentation heuristics without typed Core spatial-role metadata. `cargo check --locked --workspace --examples` succeeds; the 240-tick gravity/orbit comparison retains zero state and Field divergence. Rust source is 15,265 lines (runtime UI 6,024). No tests were added or run, and the app was not launched for visual acceptance.

#### One-hundred-fifth consolidation slice — read the accepted orbit regime from Semantic State

`OrbitalCoordinator::model_label` was a forwarding accessor that accepted the POC's Semantic State and returned its `ActiveModel` as a string. The coordinator does not own this accepted choice. The method is removed; the runtime trajectory projection and the comparison example now read the typed `ActiveModel` directly, using its display identifier only at string-facing output. Prediction boundary checks compare the enum value, not labels.

This reduces one misleading POC API and makes the existing ownership statement literal: Semantic State carries the accepted model, while the coordinator owns classification evidence, transition diagnostics and trajectory provenance. Orbit classification and evolution are unchanged. Rust source is 15,259 lines (POC content 2,414; runtime UI 6,024). Workspace/example compilation succeeds, and the 240-tick comparison retains zero state and Field divergence. No tests were added or run.

#### One-hundred-sixth consolidation slice — author the demo actors in GravityDefinition

The initial two PointMass Phenomena were constructed by a public `initial_masses()` function in the gravity integration module, and `GravityDefinition::default()` pulled those actors from that numerical module. The scene now lives in a named `GravityDefinition::two_mass_demo()` constructor, with `Default` delegating to it. The standalone ECS comparison obtains the same initial Phenomena from `GravityDefinition`, so the demo scene has one authored owner. `gravity.rs` now contains gravity settings, integration and validation, not content-scene construction.

This makes the POC's content definition directly inspectable and keeps the demo's identity/state out of its numeric algorithms. It adds no Core or generic scene abstraction. Source is 15,261 Rust lines (POC content 2,415; runtime UI 6,024). `cargo check --locked --workspace --examples`, the 240-tick definition/backend comparison (zero state and Field error), and the ECS gravity example all complete successfully. No tests were added or run.

#### One-hundred-seventh consolidation slice — remove unused viewport test diagnostics

`ViewportOutput` exposed canvas bounds, target counts, errors and empty-state text, but the live app consumed only its pending edit. Its dead fields were kept alive by an `expect(dead_code)` annotation that named removed startup-layout regression tests. `viewport_ui::draw` now returns `Option<PendingEdit>` directly, and the app no longer stores or unwraps the unused wrapper. The dead test reference and unused diagnostics contract are gone.

This is cleanup resulting from the user's removal of unhelpful tests, not replacement test work. A source scan finds no Rust `#[cfg(test)]` blocks or remaining viewport regression-test references under `crates/`. Workspace/example compilation passes. Rust source is 15,235 lines, including 5,998 runtime UI lines. No tests were added or run; the viewport was not launched for visual review.

#### One-hundred-eighth consolidation slice — express probe scope in provider requests

The Fields page cloned a full `UniverseSnapshot` to filter one computed sample by Field, address and probe, then repeated that copy/filter for every visible layer. `ProviderRequest` now carries a small explicit probe selection (`Center` or a numbered probe; absent means all probes), and the provider applies that filter while decoding the original snapshot. The inspector sends the same source request; the canvas draws all configured layers from one cloned view state and the unmodified snapshot. Two pass-through FieldsPage methods were also removed.

This keeps presentation-level probe selection beside the provider's existing Field/address criteria, without putting UI state into Core or the POC. It removes 24 net Rust lines and the per-layer snapshot copies. Rust source is 15,211 lines, including 5,974 runtime UI lines. `cargo check --locked --workspace --examples` succeeds. No tests were added or run; the GUI probe controls were not launched for visual review.

#### One-hundred-ninth consolidation slice — bind computed views to matching sample types

Computed sample type decoding was repeated in the Fields navigator and initial view setup, while the Add Provider menu always selected the first computed Field regardless of whether it contained scalar or 3D-vector samples. A shared workbench check now maps observed values to generic computed scalar/vector provider kinds; vector-magnitude providers accept the same vector sources. The navigator and defaults use this check, and Add Provider selects a matching Field and disables incompatible computed choices when none is observed.

This removes a concrete source/method mismatch in the downstream visualization layer while keeping data values and provider types generic. Rust source is 15,244 lines, including 6,007 runtime UI lines. `cargo check --locked --workspace --examples` succeeds. No tests were added or run; the provider menu has not been visually reviewed in the running app.

#### One-hundred-tenth consolidation slice — represent vector magnitude as a method

Vector magnitude had been modeled as another computed provider, causing the same observed vector Field to appear twice in the Fields source navigator and requiring the provider adapter to perform a representation transform. Computed vector samples now remain one provider and can be drawn by either the arrow method or a magnitude method. The latter reuses scalar mark rendering and its range/radius settings. Layer labels include both source and method so representations over the same source remain separately understandable and switchable.

This directly implements the UI-side distinction requested in changeset §3 between a data source and its representation, without adding a Core or POC abstraction. It removes the duplicate provider kind, duplicate navigator choices, and vector-to-scalar conversion from snapshot decoding. Rust source is 15,266 lines, including 6,029 runtime UI lines. `cargo check --locked --workspace --examples` succeeds; the 240-tick definition/backend comparison retains zero state and Field divergence. No tests were added or run, and the UI has not been launched for visual acceptance.

#### One-hundred-eleventh consolidation slice — give every world view one camera vocabulary

Universe, Fields, Phenomena, and Semantic State each exposed different mode/camera controls. Universe had selectable planes plus a separate camera menu, Fields had a plane combo and rotation but no world-center setting, Phenomena had its own plane buttons and center/rotation widgets, and Semantic State exposed neither directly. A shared View menu now supplies the same XY/XZ/YZ/Perspective choice and the matching world-center, zoom, and perspective-camera settings on all four pages. The Universe toolbar no longer duplicates the old mode buttons and camera menu; Fields' Sampling menu now contains sampling controls only. All page viewports use the same initial Perspective mode.

This is a downstream UX consistency change under changeset §1.6, not a Core or POC contract. It removes three page-specific control implementations and makes view controls available to Semantic State. Rust source is 15,194 lines, including 5,957 runtime UI lines. `cargo check --locked --workspace --examples` succeeds. No tests were added or run. The app could not be visually inspected because this session exposed no native app window, so layout and popup usability remain unverified.

#### One-hundred-twelfth consolidation slice — make the Fields page sample and show a spatial Field

The Fields page previously favored stored address/value entries over computed spatial Fields, and its computed-source choices represented individual probes. Selecting a source also defaulted to the center probe, which hid the spatial distribution. It now groups computed samples by Field and scale, prefers a computed source when one is available, and samples the configured probe lattice by default. The canvas uses the remaining pane area rather than an enclosing scroll area, includes the world coordinate grid, and gives vector Fields a direction-only glyph default sized for the existing probe spacing. The existing representation controls still allow center-only sampling and method/settings changes. Stored values remain inspectable and editable; they are labeled in the canvas when no spatial rendering applies.

The runtime workbench's Universe and Fields canvases now share cursor-capture navigation: hover a Perspective viewport and press Z to capture/hide the cursor; mouse movement looks, WASD moves along camera forward/right, Q/E moves vertically, and Escape or Z releases. Cursor capture also ends on focus loss or when leaving the page. These are workbench presentation and navigation changes; they add no simulation behavior or Core/POC contracts. `cargo check --locked --workspace --examples --offline` succeeds with no warnings. No tests were added or run, and the app was not launched for visual acceptance. The broader runtime/definition workbench responsibility and architecture cleanup remains open; this slice addresses the concrete empty Field view and viewport navigation requests only.


#### One-hundred-thirteenth consolidation slice — share runtime workspace chrome and remove example targets

The runtime app and its Fields, Phenomena, Scales, and Semantic State pages now enter the same Browse / View / Inspect workspace through one shared layout method and use one pane-visibility menu. Phenomena and Semantic State no longer wrap their canvases in vertical scroll areas that compete for the same height; their canvas gets the remaining view pane. The Phenomena View menu now sits beside the shared pane menu, matching Fields and Semantic State. Layer creation is labeled as adding a layer because each entry combines a source with a representation method.

The data seam is clarified without exposing storage-backend types to UI code. The frontend consumes positioned scalar/vector samples: analytical fields, dense grids, and quadtree/octree leaves can feed point renderers when content supplies positions and values. The present `WorldSample<T>` contract has no cell bounds or connectivity, so raw voxel/cell surfaces are not supported. Phenomenon locations/properties and trajectories remain different source domains but use the same representation registry and world canvas. This does not claim that the POC currently implements those alternative Field storage backends.

All five Rust example files were removed at the user's request. This also removes the runnable 240-tick gravity/backend comparisons and the small field-gravity example; their earlier results remain historical evidence in this map but cannot be rerun from the current tree. The `crates/**/*.rs` source count is now 14,443 lines, including 6,069 runtime UI lines and 1,323 definition-workbench lines. `cargo check --locked --workspace --offline` succeeds without example targets. No tests were added or run, and the UI was not launched for visual acceptance.

#### One-hundred-fourteenth consolidation slice — reduce runtime workspace navigation and bound pane scrolling

The runtime workbench's 190-pixel text navigation rail competed with each page's separate 220-pixel Browse pane, consuming 410 pixels before the view and a further 285 pixels for Inspect at wide layouts. Navigation is now a compact icon rail with page names on hover. The Fields Browse pane no longer mixes selectable Field samples with contributor membership and mutation controls in one long list; those are separate Samples and Contributors sections. Long Field descriptions truncate in the narrow pane and remain available on hover.

Pane lists and inspectors now cap their vertical scroll area at the height left after their headers, using a small shared helper for the Fields browser/inspector and the same bound in the other runtime pages. This addresses a concrete layout cause of lists overflowing their panes and making scroll behavior appear unreliable. Source inspection also found that the Fields navigator forced long descriptions and identifiers into its narrow column, explaining unusually tall wrapped text. Workspace compilation and whitespace checks succeed; no tests were added or run. This session could not visually inspect the native window, so icon legibility, actual pointer-wheel behavior, and final spacing still need human visual review.

#### One-hundred-fifteenth consolidation slice — keep adjustment menus open and give scroll regions stable IDs

The runtime workbench used egui's default `Ui::menu_button` close behavior. In the pinned egui 0.38.1 source this is `PopupCloseBehavior::CloseOnClick`, so clicking a checkbox, selecting a view option, or grabbing a slider closes its menu immediately. A shared menu helper now uses `CloseOnClickOutside` for top-level menus and nested submenus. Explicit `ui.close()` actions still close intentionally after removing or adding a layer.

The recurring `First use of ScrollArea …` / `Second use of ScrollArea …` diagnostics are egui's duplicate-ID warning: `ScrollArea` defaults to the same `"scroll_area"` ID salt within a given parent UI. Every runtime and definition workbench scroll region now has a named, stable ID salt, and scroll panes also stay bounded by their available height. The source-level causes are confirmed against the locked egui implementation. `cargo check --locked --workspace --offline` succeeds. No tests were added or run; the app could not be visually exercised in this session, so persistence of an open popup during slider drag and disappearance of the duplicate-ID overlay still need confirmation in the running workbench.

#### One-hundred-sixteenth consolidation slice — give mass and gravity spherical source semantics

The mass-bearing Phenomenon now stores a positive radius and nonnegative average density; its total mass is derived from uniform-sphere volume and density. The Mass Field samples local scalar density at arbitrary world positions, with overlapping sphere contributions added. Its analytical representation allocates no grid. The Gravity Kernel copies the Mass Field's sphere source definitions into the computed acceleration Field rather than attempting to infer source procedures from sampled density values. Each sphere contributes linear-in-radius acceleration internally and inverse-square acceleration externally. The orbital classifier only admits non-overlapping pairs to exact two-body mode, so both bodies lie outside the other sphere and the Kepler model matches the Field law there. A POC Mass Classifier exposes radius, average density, and derived total mass in the authored definition inventory. Runtime snapshots expose sphere extents for Phenomena and recognized orbital regions; selecting either frames the corresponding extent and sets camera boom from its size.

This is a bounded Scale 0 content change: it adds no octree or other spatial backend, no Core type, and no general semantic-state extent contract. Runtime `SpatialExtent` is an app-facing observation value. It advances the Changeset's spherical-Phenomenon, continuous Field, explicit Field-to-Kernel source, classifier inventory, and semantic visualization requirements, while leaving general Field-source composition and representation transfer open. Existing `PointMass*` Rust identifiers remain legacy names although the authored content ID and UI kind now say spherical mass; a dedicated naming cleanup should be driven by content clarity rather than a broad mechanical rename.

No tests were added or run. The modified Rust files pass formatting, the full workspace passes `cargo check --locked --workspace --offline`, and `git diff --check` passes. The previous executable comparison could not be rerun because its example targets were removed in the earlier cleanup. The desktop workbench was not launched for visual acceptance.

#### One-hundred-seventeenth consolidation slice — remove graph authoring and return composition to the POC

Leslie clarified that the Rust-node graph experiment and the separate Definition Workbench should be removed entirely. This is now reflected in the workspace: the definition editor, graph tooling crate, graph fixtures, runtime build script, and generated composition path are deleted. The existing gravity content is installed through the explicit `usf_poc::bevy::gravity::install` Rust function. That function is in a POC integration module; the generic `usf-bevy-host` still owns the Bevy `App`, `World`, and schedules. The runtime workbench still owns presentation and its state observation/command adapter.

Inspectable concept declarations remain beside their Rust types and behavior (`PointMassState::definition`, Field declarations, Kernel/classifier declarations, and orbital Semantic-State declaration). `definition::inventory` assembles these declarations instead of repeating their metadata. Ordinary structs and functions remain the authoring medium for both declarative data and algorithms; no editor-only representation or build-time code generator is required. The POC now directly depends on the generic Bevy host so its integration module can install content; this makes that compile-time dependency explicit and keeps content wiring out of the UI app.

This removes a complete alternate authoring surface and makes one POC source tree the place to inspect content definitions, initial state, and runtime composition. It does not settle the broader runtime API / Core boundary or add generic authoring infrastructure. No tests were added or run. Vapor Rust 1.97.0 `cargo check --locked --workspace --offline` succeeds, scoped `rustfmt --check` passes, and `git diff --check` reports no whitespace errors.

#### One-hundred-eighteenth consolidation slice — publish one complete POC transition

The scheduled path previously let the workbench run the host schedule, then separately rebuild and publish the Mass and Gravity Fields. A Field-construction error could therefore be returned after Phenomena, Semantic State, and GravityRuntime had already advanced. The POC Universe now registers one composed Bevy system configuration. Its exclusive POC system prepares the Phenomenon and Semantic-State candidate, builds both Field representations from that candidate and its contributor set, verifies the Semantic-State and Field identities/types and the candidate Phenomenon identity set, then performs the participant writes and coordinator acceptance together. A failed preparation or preflight records the typed POC transition error while leaving those participants and coordinator state at their preceding accepted values.

Runtime edits use the same POC-owned preflight/publication function. `GravityState::step` now advances the host schedule and reads its result; it no longer rebuilds Fields after that accepted transition. The host exposes the actual typed ECS participant components, the scale schedule, one registration method that rejects a second composition call, and a scoped World mutation boundary for content-owned transitions. The old cloned-slice callback helpers, ordered-map `Field<K>` Resource path, and independent Field/Semantic-State/Phenomenon replacement APIs had no remaining workspace callers and were removed. The Core did not change. The POC inventory remains descriptive metadata assembled separately from executable installation; both use the same authored content declarations, but no reflection or registry derives one from the other.

This is concrete evidence for changeset §§1.1, 1.5, 1.F3, 1.F4, 7.1, 7.2, 7.9, and 9.5/9.7. It remains a local Gravity POC authority boundary: it does not define global writer arbitration, generic multi-mechanism contribution, independent-host equivalence, or a Core transaction protocol. No tests were added or run. With Vapor Rust 1.97.0, scoped formatting and `cargo check --locked --workspace --offline` pass; `git diff --check` is clean. The prior executable comparison examples have been removed, so no standalone runtime behavior check remains. The desktop workbench was not launched for visual acceptance.

#### One-hundred-nineteenth consolidation slice — put gravity evolution with its authored Kernel

The POC's gravity algorithm was split: `Gravity.kernel.rs` evaluated a Mass Field into a Gravity Field, while `src/gravity.rs` owned velocity-Verlet evolution and the settings that selected its behavior. Gravity settings and evolution now live beside the authored Kernel. The Kernel remains responsible for evaluating the Mass Field's procedural source contract; `src/fields/integration.rs` only projects PointMass sources into Mass Field inputs; and `src/gravity.rs` now contains the shared vector and error types used by the POC's fields and mechanisms. The orbit implementation calls the authored gravity evolution functions rather than a second gravity API in `src/`.

This makes the authored file the place to inspect gravity's field algorithm and evolution, while preserving the one POC transition owner and its all-participant publication boundary. Two unused public stepping entry points were removed because the active POC had no callers for them. The work does not generalize gravity beyond PointMass content or alter USF Core. No tests were added or run. Scoped Rust formatting and full workspace compilation passed; the runnable app was not launched for visual validation.

#### One-hundred-twentieth consolidation slice — move the gravity runtime implementation out of the workbench

The runtime workbench's `poc_runtime/` held roughly 1,200 lines of POC-specific code: PointMass command validation and mutation, orbital Semantic-State edits, gravity Field sampling and observation projection, recorded trajectories, orbital prediction, and ideal Kepler geometry. Although it was labeled an adapter, it was executable gravity policy owned by the UI app.

That implementation now lives under `crates/content/usf-poc/src/runtime/`. `PocUniverseDefinition` itself implements the runtime-definition contract, so the app selects the POC definition and hands its state and inventory to generic UI code without a gravity-specific wrapper or factory. The shared `usf-runtime-api` integration crate now owns the backend-neutral command/observation contract; it depends only on Core, and `usf-poc` implements it. The app retains the generic rendering and interaction UI, and no longer directly depends on the Bevy host, `bevy_app`, or `bevy_ecs`. It has no gravity or orbital simulation implementation; its entry point only selects `PocUniverseDefinition::default()`.

This directly tightens changeset §§1.1, 1.5, 5.1, and 9.1 around the boundary the user identified. It does not make the API a Core contract, prove a non-Bevy runtime consumer, or make the POC implementation backend-independent. No tests were added or run. With Rust 1.97.0, `cargo check --locked --workspace --offline`, scoped `rustfmt --check`, and `git diff --check` pass. The UI was not launched.

#### One-hundred-twenty-first consolidation slice — put lifecycle in Core and extract the workbench UI

The former `usf-runtime-api` package mixed the definition/state lifecycle with owned observation, sampling, and mutation exchange values. `usf-core` now owns only `UniverseDefinition` and `UniverseState` lifecycle traits: definitions return a concrete associated state, and state exposes step/reset with an associated error. Scale traversal remains content-authored. The runtime exchange DTOs and `RuntimeAccess` contract moved to `usf-bevy-host`, an existing integration both POC and workbench already use. The POC implements the lifecycle and host contracts without a dependency on UI code. The eframe tree moved to `usf-runtime-workbench-ui`; `usf-runtime-workbench` now composes the POC definition/state and launches that UI crate.

This removes one package without moving tool-shaped data into Core or making the POC depend on workbench UI. It is not evidence that the DTO protocol is a universal USF contract or that another backend can run the same POC. The UI crate is a repo-local presentation component, not a promise of external reuse. No tests were added. Compilation/formatting evidence is recorded only after this slice's final checks.

#### Foundation audit follow-up — correct identity and stop content from building UI snapshots

A concrete POC trace found two wrong boundaries, not merely awkward names. The UI's Universe grouping row had been assigned a reserved `PhenomenonId(0)`, which could collide with a valid content Phenomenon even though the gravity path prohibited that ID. The fake row and reserved-ID assumption are removed; `UniverseSnapshot` is Universe context and only actual actors appear in its Phenomenon list. The typed orbital subject still distinguishes Universe scope from pair scope.

The Core `UniverseDefinition` contract now requires each definition to declare its own scale identity type and scale domains. The POC declares only `SpatialScale(0)`, and its host traversal reads that declaration instead of carrying a 71-value default range. Core does not define whether scale means spatial magnitude, hierarchy, or scheduling order.

The authored `Orbit.semantic_state.rs` had also imported host snapshot DTOs and knew how to manufacture a UI-facing subject. That conversion now lives in the POC runtime observation adapter, where content state is projected into the host contract. Likewise `POC.universe.rs` no longer returns the host's `DefinitionInventory`; the Core no longer owns descriptor vocabulary, and the POC runtime exposes descriptions through `usf-bevy-host`. The later user-directed composition is a typed `PocContent` structure containing initial values and configuration, not a `content_units` list and not an executable registry. `poc_host` still has a separate explicit inventory projection and installation path; they can drift. Do not describe the selected concept set as mechanically unified until a content-shaped contract actually makes that true. The exact behavior and metadata of each selected unit are handwritten Rust, not reflection-verified.

The mass-source selection moved from a Field-named module to `usf-content/relations/MassFieldSources.relation.rs`. This better says what the value is: a content-owned relation from the Mass Field to selected Phenomena, separate from the Field's sampling representation. The transition still validates and publishes it alongside Phenomena, orbital Semantic State, and derived Fields. The runtime snapshot now exposes the Orbital Classifier's actual retained candidate pair, source Field, and evidence counts; stateless Mass and Gravity mechanisms do not pretend to own persistent state. Invocation counts and a general relation model remain open. The workbench has a dedicated Mechanisms page for authored Kernel/Classifier descriptions and current retained state. This advances concrete identity, relation, and integration evidence for changeset §§1.1, 1.4, 1.7, 2.1, 2.4, 3.2, 5 and 7.1 while leaving broad mechanism scheduling/authority open. No tests were added or run. Rust 1.97.0 `cargo check --locked --workspace --offline` and `cargo fmt --all -- --check` pass; `git diff --check` and `git diff --cached --check` are clean. The workbench was not launched for visual acceptance.

#### Foundation audit follow-up — validate relation endpoints and reset runtime identity allocation

The full `PocContent` constructor previously accepted a `MassFieldSources` relation containing a Phenomenon ID absent from its `PocPhenomena` group. The convenience setter rejected such IDs, so equivalent authored inputs had different validity rules. `PocUniverseDefinition::from_content` now validates every source endpoint against the initial Phenomenon set before building its Fields. The invariant is documented where the POC transition contract is recorded.

Reset also rebuilt the hosted Universe and cleared history/update count while retaining the dynamic Phenomenon ID high-water mark from the discarded run. Reset now derives that mark again from the initial definition. This preserves the POC's monotonic allocation within one run without leaking identities across reset. No tests were added or run; compilation evidence is pending the current pass's final verification.

#### Foundation audit follow-up — preserve classifier validity and reuse authored descriptors

`PointMassState::mass` and `MassContribution::total_mass` previously converted the Mass Classifier's invalid/overflow result into `NaN`. They now return `Option<f64>`; gravity Field construction/sampling and orbit derivation convert absence into their existing typed error, while optional trajectory and extent projections return no result. `MassContribution::is_valid` is the shared source of procedure validity for the Mass Field and Gravity Kernel. This removes a hidden invalid-value convention without promoting mass classification into a Core Semantic-State policy.

Runtime Field snapshots now take names, declared address/value types, and descriptions from each Field's authored definition. Phenomenon type labels likewise come from the PointMass definition. Runtime entries, live values, and current representation remain observations. The selected Universe Definition owns the inspection inventory, but its explicit descriptions and the host's installation path can still drift. The aggregate `PointMassState`, its ECS materialization, general relationship contracts, and generic multi-mechanism authority remain open. The active architecture note now accurately calls the default pair elliptic. No tests were added or run; Vapor Rust 1.97.0 workspace compilation, scoped formatting, and tracked whitespace checks pass.

#### Foundation comparison reopened — direct Bevy authoring or a USF ECS/App layer

The Core boundary is explicit: `usf-core` remains ECS-independent. The current POC path uses Bevy ECS and surrounding Bevy facilities. The user now wants to compare that direct authoring surface against a complete USF-owned ECS/App layer backed by Bevy, potentially split into `usf-ecs` and `usf-app` crates. The workbench remains downstream of the POC's accepted observations and commands in either design.

This does not make Bevy's `Entity`, hierarchy, or transform concepts canonical USF identity or ontology. Stable USF identity and meanings remain Core/content-owned. The wrapper proposal is technically plausible but not costless by definition. A Bevy `Component` implementation on a generic wrapper stores that wrapper as the actual component type; a procedural macro that emits an implementation for the content type needs a downstream-visible hidden bridge to Bevy's trait. Bevy's `SystemParam` is an unsafe trait whose implementer must register all world access correctly; deriving it around native Bevy parameters is safer than hand-writing wrappers. Generic monomorphization and `repr(transparent)` do not alone prove end-to-end zero runtime cost. `transmute` is not needed for either design.

The current repository already has a direct `bevy_ecs` dependency in `usf-poc`; `usf-bevy-host` re-exports `bevy_app` and `bevy_ecs`, exposes the underlying `App` during definition composition, and provides runtime `app`/`app_mut` access. This is the direct-Bevy baseline. A USF layer could instead provide generic Component/Resource/Message wrappers or macro-generated implementations, custom safe system parameters, schedules, and app composition, but it must account for wrapper type identity, Bevy's unsafe SystemParam contract, macro paths, version maintenance, and measured performance. The source quotation is a hypothesis, not a settled plan. No wrapper crate has been added. Vapor Rust 1.97.0 `cargo check --locked --workspace --offline`, scoped `rustfmt --check`, and `git diff --check` pass. No tests were added or run. The separate open work on Field procedures, classification/semantic-state transitions, authority, POC module boundaries, and workbench observation and command quality remains active.

#### Field-first POC implementation slice — 28 December 2026

The current branch replaces the POC's initial Phenomenon list and `MassFieldSources` membership relation with two identified analytical sphere procedures authored in `PocFields`. The Mass Field owns a durable zero-density baseline and samples the sum of its sphere procedures at arbitrary positions. The Gravity Field has a durable zero-acceleration baseline, and `GravityKernel` builds it by reading the Mass Field's typed procedures directly. Workbench probe samples are still a presentation choice; neither the POC's sphere classifier nor the simulation's source definition uses a baked sample grid.

The Mass Classifier recognizes the POC's parametric uniform-sphere procedure and produces complete `SphericalMass` Semantic State. This is deliberately not a claim that arbitrary sphere recognition from scalar samples is generally possible, nor a universal restriction that all classifiers must consume procedures. Initial installation classifies before publishing runtime participants, then materializes one PointMass Phenomenon per accepted semantic value. The same stable logical identity connects procedure, accepted semantic value, and Phenomenon. Runtime observation now includes the accepted mass Semantic State as well as orbital Semantic State, procedure payloads, and root baselines.

One POC transition still uses temporary `PointMassBody` projections to feed the existing gravity and orbital algorithms. Those projections are built from accepted `SphericalMass` state, not held as the authoritative source collection. The candidate classifies updated sphere procedures into per-identity Upsert/Remove changes; each Upsert carries its matching semantic value and procedure, while publication derives the Phenomenon bundle from that accepted value. The candidate applies its procedure changes to the accepted Mass Field procedure set and preflights every affected participant—including current agreement between Field procedure values, accepted semantic values, and Phenomenon components—before publishing Semantic State, Phenomenon components, Fields, orbital state, and mechanism memory. A successful field-procedure removal is coupled to removal of its linked non-permanent Phenomenon and mass Semantic State. Gravity still evaluates its complete physically interacting source set. This remains a POC-specific protocol; it does not define a universal relationship model or global writer arbitration. Broader runtime/orbit module cleanup and interactive acceptance are listed in the implementation plan and are not claimed complete here.

`usf-core` changes are limited to removing the Field-to-Phenomenon membership assumption from the runtime exchange (`FieldProcedureSnapshot` and `RemoveFieldContribution`) and removing the obsolete `manifested_by_fields` Phenomenon metadata. The POC remains the owner of the actual composition and transition. No tests were added or run. `cargo check --workspace --offline` passes with the installed stable Rust toolchain. The workbench was not launched for visual acceptance, and the previous code path has not been compared by a long-duration runtime run.

#### Nested multi-scale gravity slice — 28 December 2026

`NestedEarthMoon` is the first runnable POC composition with two related spatial representations. Its parent domain contains the Sun and an Earth–Moon barycentre representation in AU/day; its child domain contains Earth and Moon in a translated barycentric km/second chart. One `PocGravityScaleRelation` declares the aggregate and its child members. The child excludes the aggregate from its own sources, imports other parent mass procedures into its Gravity Field in child-local coordinates, and subtracts both the parent Field's acceleration at the aggregate origin and the mass-weighted mean differential acceleration across the declared child members. Child bodies therefore receive differential solar tide with zero mean group acceleration, while the parent aggregate owns bulk translation and the child barycentre remains on the relation. This is a first-order comoving approximation: it does not feed finite-size tidal backreaction into the parent aggregate. The parent source is visible in the child Gravity Field's observed procedure set with its source-scale identity. No aggregate is double-counted as a child source.

At the initial nested-slice checkpoint, the host step declared one canonical interval and prepared parent and child candidates before one POC publication. Each scale mapped that interval into its local clock and integrated its configured number of local substeps. Clock-unit conversion and semantic progression were separate authored values: the parent used days at unit rate 1×; the child converted day to seconds (86,400) and applied an authored semantic rate of 2×, integrating two local steps, while its local gravity constant remained converted to ordinary seconds only. This made the child Earth–Moon orbit advance twice as far relative to the parent's canonical motion. It was an authored Newtonian semantic-time mapping, not relativistic proper time or a claim about physical time dilation. The parent-source trajectory was interpolated linearly in canonical time between parent endpoints for each child substep; this was a bounded first proof, not a high-accuracy arbitrary-coupling integrator. At that checkpoint `ScaleSpacetime` used a constant-rate affine clock. The later nonlinear-clock follow-up below supersedes that point. Both spaces and the POC Gravity Kernel remained Euclidean Newtonian. Physical non-Euclidean geometry, its metric/connection and matching gravity law remain open and must not be inferred from coordinate conversion. The parent aggregate uses a spherical finite-radius approximation whose far-field monopole is appropriate for the current Sun distance; its interior Mass Field is not a resolved Earth–Moon density model.

The schedule validates the aggregate/member total mass and the mapped child barycentre and velocity before publishing. Initial `PocUniverseDefinition` construction now performs the same mass, centre, and centre-velocity checks, so malformed authored relations fail before an App is installed. Relative mass tolerance is normalized by the actual group mass rather than by a unit-sized floor; the centre residual is normalized by the corresponding mass-weighted moment, so both checks work across the chosen mass and coordinate units. Runtime edits run the same relation validation; a linked member edit that would break the declared relation is rejected, and an accepted parent-source edit rebuilds the dependent child Gravity Field immediately. A long-run defect was found and corrected: origin-only acceleration removal left a nonzero mass-weighted mean tide, which drifted the child barycentre and made the schedule reject a valid candidate. The related-scale Kernel now removes that mean while preserving the differential part. A release headless probe advanced 10,100 canonical ticks, then 10,000 more, observed both local clocks and moving bodies, confirmed the child Field contains the related-scale Sun procedure, confirmed removing the parent Sun removes that child influence immediately, and confirmed a rejected linked-member removal leaves the next tick valid. A separate disposable public-API probe confirmed all three scenario definitions can be constructed and stepped once, that an intentionally inconsistent aggregate is rejected at definition construction, and that an empty H³ Field rejects a non-finite gravitational constant. The latest rerun measured 19.9 μs per active tick and 75.6 μs per observation; it is a headless POC measurement, not full workbench frame time. `cargo check --locked --workspace --offline` passes. No repository tests were added or run. The workbench was not visually launched. This is a first concrete nested-Newtonian milestone, not completion of R05/R12 or the requested non-Euclidean spacetime ambition.

**Geometry research for the next slice:** a real constant-curvature gravity model must couple the metric, geodesic separation/direction, field law, and trajectory evolution. It is not a coordinate-only transform. Izmestiev and Tabachnikov's *Ivory’s theorem revisited* derives the rotationally symmetric harmonic point-mass field in hyperbolic space; in 3D its magnitude follows the inverse square of `sinh(geodesic_distance)` and its direction lies along the geodesic ([DOI: 10.1093/integr/xyx006](https://doi.org/10.1093/integr/xyx006), Sections 4.1 and 4.2). This is a credible first H³ content experiment because the source law is explicit, and the same paper gives a hyperbolic spherical-shell theorem. A reviewer recommends the hyperboloid embedding for the first proof, with tangent four-vectors in Minkowski `R^(1,3)` as a representation of 3D H³ rather than a fourth physical spatial axis; the covariant step must kick in the tangent space, drift through the hyperbolic exponential map, parallel-transport velocity, then recalculate force. The corresponding 2× semantic clock can remain authored independently in this Newtonian-like model; no GR or mass-sourced curvature claim follows. Do not feed the curved force to Euclidean Verlet or route current Euclidean related-scale coordinate arithmetic into H³ without a geometry-aware influence mapping. Keep this as POC/content until an actual model pressures reusable Spacetime Engine geometry utilities; do not move a speculative metric abstraction into USF Core.

#### H³ content proof and stability result — 28 December 2026

The POC now has a standalone, typed hyperbolic experiment: `geometry::hyperbolic3` owns the H³ hyperboloid metric and tangent operations; `HyperbolicGravity.field.rs` samples a continuous point-mass acceleration Field; `HyperbolicGravity.kernel.rs` prepares one covariant kick/drift/parallel-transport/kick transition; and `HyperbolicPair.scenario.rs` composes those pieces. The metric, separation, direction, acceleration law, integration, and updated Field all use the same constant-curvature space. A public-API release probe confirmed a near-flat (`r/L = 0.1`) symmetric pair remains on its circular solution for eight revolutions at 4096 steps/revolution; its measured radius drift was `7.65e-8` and total energy drift about `1.5e-14` in the probe's normalized units. A second probe at `r/L = 1` escaped outward after numerical perturbations, which initially looked like integrator failure.

That escape is physically consistent with the chosen H³ force, not evidence that every orbit drifts. For the symmetric equal-mass pair, `a(r) = Gm / (L² sinh²(2r/L))`, the circular speed is `v² = a L tanh(r/L)`, and linearizing the fixed-angular-momentum radial equation gives `δr̈ = [a/L * (3 tanh(r/L) - coth(r/L))] δr`. The circular solution is locally stable for `r/L < atanh(1/√3) ≈ 0.65848` and unstable above it. The probe's `r/L = 1` case is therefore expected to amplify tiny integration/rounding perturbations and escape. `HyperbolicPairExperiment` documents this distinction; it does not claim an H³ orbital classifier.

The near-flat run exposed a separate representation issue: after 1545 steps, the exact exponential-map point missed the hyperboloid constraint by roughly `5.8e-12`, just beyond the current validation tolerance. `exp_map` now reconstructs the upper-sheet time-like coordinate from the resulting spatial embedding coordinates, restoring the represented point to the metric surface. The same near-flat probe then completed all eight revolutions. This is a numerical projection back onto the same H³ manifold, not a change to the physical trajectory model.

At the initial H³ checkpoint, this remained a standalone same-scale content experiment: it was not installed into the Bevy `PocScenario` schedule and had no H³ ECS observation or workbench viewport. The nested `NestedEarthMoon` proof remained Euclidean. `ScaleSpacetime` then used a constant-rate affine clock and fixed Euclidean frame; its `SpacetimeMap` derivative contract could express nonlinear time/frame mappings, but no nonlinear map was implemented or used. The later nonlinear-clock follow-up below supersedes the clock claim only. We had proved an H³ spatial Field/Kernel path and a constant-rate multi-scale Newtonian time mapping separately, not one coupled non-Euclidean multi-scale spacetime. Geometry-aware cross-scale mapping and dynamic clock semantics were then open; the latter now has a bounded local-rate experiment, while H³ remains uncomposed.

The H³ field law follows the constant-flux potential derived for hyperbolic space in [Izmestiev and Tabachnikov, *Ivory’s Theorem revisited*](https://arxiv.org/abs/1610.01384), Sections 4.1–4.2. The circular-stability condition above is independently derived from the radial equation for this POC's symmetric pair, not taken as a general statement about all hyperbolic potentials or multi-body systems. No repository tests were added or run; the evidence is from temporary public-API probes and workspace compilation.

#### Nonlinear child clock and relation-frame correction — 28 December 2026

The nested Euclidean `NestedEarthMoon` transition now uses a quadratic canonical-to-local clock map. The child clock rate is `172800 + 8.64 * (t - t0)` seconds per canonical day: it starts at twice the unit-conversion rate and rises by 1% over each 200 canonical days. Each of the two solver substeps receives the exact local duration obtained by mapping that substep's canonical start and end, instead of reusing a fixed `dt`. Parent mass procedures remain linearly interpolated in canonical time at each child substep midpoint. One accepted transition still prepares all scale candidates and publishes them together; the nonlinear clock does not change canonical publication time.

The child relation also carries a fixed, right-handed orthonormal detail-frame basis. Parent source positions and velocities are expressed in that basis when imported. This is only a rigid Euclidean orientation change; it is not a curved spatial chart or a time-varying frame. After each local child step, the POC measures the related group's normalized barycentre and barycentre-velocity residual, rejects a residual above `1e-8`, then removes the smaller common offset and solves the first authored member from the remaining weighted sum. This keeps the detail group on its declared relation despite floating-point accumulation without silently accepting a larger discrepancy. Pre-publication validation still checks the mapped aggregate/member mass, centre, and velocity. This projection is POC relation policy and should not be generalized into Core.

The clock is intentionally a *local simulation-rate* experiment. Parent source positions and velocities are mapped at canonical substep times, but the related-scale Kernel does not transform accelerations through the complete `d²(local_time)/d(canonical_time)²` chain rule or establish that parent and child are exact coordinate descriptions of one physical trajectory. A full chain-rule contract exists in `SpacetimeMap`, but this scale coupling does not implement it yet. The code therefore demonstrates coordinated scale-local Newtonian solvers with an authored rate map, not relativistically consistent or coordinate-invariant dynamics. This is an explicit limitation, not an accepted general rule for USF.

A disposable release probe advanced the affine and nonlinear nested cases for 20,000 host ticks each, round-tripped canonical/local times at multiple epochs, rejected a clock interval reaching non-positive rate, and confirmed one tick still publishes a related candidate coherently. The nonlinear case reached 200 canonical days with local time 34,732,800 seconds and instantaneous rate 174,528 seconds per canonical day. These values follow the authored quadratic map; the rate has risen 1% while accumulated local time is 0.5% ahead of a constant 2× clock over that interval. Three release runs on an Intel Core i3-9100F measured 20.56–20.84 μs per nested `step()` call and 325.45–327.36 μs per headless observation snapshot (1,000 snapshots timed after the 20,000-tick run each time). This excludes workbench rendering and input/UI work, so it does not explain or rule out paused workbench frame cost. The probe is not a repository test and no test files were added.

This improves the *time mapping* of one nested Newtonian proof but does not close the non-Euclidean multi-scale goal. The H³ model remains a standalone same-scale experiment; neither the nested runtime nor its relation transform accepts H³ points, tangent vectors, geodesic distance, metric-aware source laws, or covariant acceleration transport. The local gravity model is still authored Newtonian gravity with an accelerated simulation coordinate. No Einstein/GR claim follows, and spatial curvature, time-varying frames, general cross-scale geometry transport, multiple nested levels, and integrated H³ workbench inspection remain open. The next geometry proof needs an explicit parent-to-child chart, such as a content-authored normal-coordinate map `F(u) = Exp_o(L s B u)` into H³, plus a declared rule for how parent Field procedures become curved-space sources or a pulled-back potential. That map is not isometric, so it must be described as a model choice rather than a transparent coordinate conversion.

#### Runtime workbench visibility follow-up — 28 December 2026

The runtime workbench now launches into `NestedEarthMoon` and that scenario requests its child scale as the initial observation. The workbench fits the camera to the selected scale's observed extent, so the first viewport opens on the Earth–Moon detail state in kilometres instead of reusing the default two-body camera framing. A compact viewport HUD identifies the active scale, parent, coordinate units, local time, and mapped rate. Its Scales page displays all authored scale contexts together (parent, spatial unit, local epoch, and current mapped rate), plus the selected context's frame and clock derivatives. This makes the distinction inspectable: one canonical host transition still publishes the scale candidates together, while each scale's authored time map determines its local solver interval. Neither app update frequency nor the canonical POC step changed. The smaller two-mass demonstration and 36-body Solar System remain available in the scenario selector. This is a workbench visibility improvement, not evidence that H³ has been integrated; that remains open as stated above.

#### Owner review of the first nested-scale display — 28 December 2026

The owner reports that the first runnable two-scale workbench view is materially insufficient: the apparent Scale 0 → Scale 1 parent direction, loss of the expected `35 … -35` range, invisible grid away from the Universe origin, narrow/coarse mass and gravity sampling, verbose Scale-page copy, and absence of an all-scale composite view are all still open. This supersedes any implication that selecting a scale and listing its parent/clock context is an adequate multiscale inspection experience.

At the time of this review, `NestedEarthMoon` authored Scale 0 as the parent and Scale 1 as its child. The owner has since approved `10^s` metres per local coordinate unit and `S+35` coarsest through `S-35` finest. The POC scale catalog remains definition-owned rather than a Core-wide 71-domain default. This implementation pass corrects the nested content to use Scale 1 as the parent of Scale 0; whether every empty canonical label belongs in every definition remains open.

The POC `PocScaleContent.parent` relation is separate from `ScaleSpacetime`'s local unit and clock mapping. `PocGravityScaleRelation` additionally carries a moving aggregate origin and a fixed Euclidean detail basis. That is not a general transform contract: arbitrary translation/rotation histories, non-Euclidean cross-scale maps, and their composition are not implemented. H³ remains disconnected from the nested runtime. Do not equate hierarchy position, spatial size, unit conversion, orientation, translation, clock rate, or solver subdivision.

The runtime observation currently projects Phenomena and Field state for one selected scale. The Scales page can select that scale and list multiple scale contexts, but it does not request or compose a multi-scale snapshot. Putting child-local kilometres and parent AU directly into one drawing would be an invalid projection; a composite requires explicit, traversable authored mappings and a clear rule for unmapped domains.

The workbench grid used 8-unit chunks, a 3-chunk neighborhood, and a fixed fade end at 24 world units. In perspective, once the camera boom exceeded that fade distance, all loaded chunks could fade out. Grid chunk spacing and the fade band now adapt to camera distance while chunk neighborhood selection remains centered at the boom origin. Computed Field visualization previously defaulted to a fixed 16-unit volume with 5 samples per axis regardless of scale units. Its default now follows the active scale's observed extent, uses 9 samples per axis, and exposes manual-region control. These are source-level corrections only; visual acceptance in the running workbench remains open, and the correct sampling region may instead need to follow viewport zoom.

The user further establishes that world-generation authority flows top-down, while canonical generation entry is not inherently restricted to the coarsest scale. The runtime has no general world-generation graph today: scenarios provide all `PocScaleContent` directly. How a middle-scale entry point relates to absent ancestors, global overrides, and generated descendants remains open. A proposed V1 proof is one mass represented as a cube with smaller cubes attached to its sides across scales, without relying on gravity interaction; whether those details are refinement of the same mass or additional matter remains open.

No item above closes the multiscale gate or settles general USF ontology. The next design step depends on the owner clarifying scale ordering/catalog, arbitrary generation entry semantics, composite projection, and cube mass identity. No tests were added or run. `cargo check --locked --workspace --offline` passed after the grid and sampling source changes; the native UI was not launched for visual review.

#### Owner clarification and Spacetime Engine comparison — 28 December 2026

The owner clarifies that a generated scale must have an ancestor at every coarser step, but an ancestor's world-generation behavior may be pass-through: it can carry the phenomenon/extent through without adding detail. A world-sized phenomenon may therefore persist through many scale levels and materialize as an ordinary cube at Scale 0. The pass-through is a generator behavior, not a missing parent link. Finer scales have smaller scope and more computational/representational room: they may refine a known object's extent and also add detail that the coarser level did not represent. The cube-on-cube-face scenario is a geometric/fractal proof; whether attached cubes are physical matter or only geometric detail remains content-authored, not implied by the drawing.

The checked-out Spacetime Engine already supplies a useful neighboring model, with one critical owner correction: the USF's scale relationship is a reinterpretation of bounded local-unit calculations. It should not routinely turn the world into enormous SI-valued coordinates. Physical-unit conversion belongs only at explicit boundaries that need it. Thus the engine is evidence for scale ordering, ancestry, and separation of semantic truth from realization—not an instruction to copy its meters-based terrain-field API wholesale:

- `src/usf/mod.rs` maps Scale `s` to `10^s` metres per native unit, with `S+35` coarsest and `S-35` finest. `S0` is a unit convention, not a hierarchy origin. `src/usf/chunk_address.rs` makes each canonical chunk's parent the immediately coarser exponent.
- `src/spatial/residency/plan.rs` makes runtime residency ancestor-closed: requesting a fine chunk retains its full parent chain. This is a concrete structural precedent for mandatory ancestry independent of how much work each ancestor performs.
- Scale Slices are explicitly documented as persistent partitions of one canonical world, not LOD levels or separate universes (`src/spatial/slice/mod.rs`). The engine separately represents a body's scale-independent semantic terrain (`src/voxel/celestial_field/mod.rs`) and disposable authority-plus-scale voxel realizations (`src/voxel/celestial_realization.rs`). A single radius-in-metres sphere procedure can be sampled in different numerical charts without choosing a different terrain algorithm (`src/voxel/base/celestial/field.rs`).
- The view-demand path uses camera frustum and projected angular size, then bounds surface demand by a chunk budget (`src/spatial/view/demand/model.rs`, `src/voxel/realization/intent.rs`). The realization domain separately declares which scales can realize, collide, or be edited (`src/voxel/realization/domain.rs`). This is evidence that physical semantics, view-dependent representation, and physical capabilities can stay distinct.
- `src/worldgen/` currently provides deterministic generation provenance and a sparse catalog of authored construction constraints. It is not yet a top-down chain of per-scale generators and does not demonstrate a pass-through generation step. Do not claim that part is already solved by the engine.

The `loo-cast-game` crate itself is currently a thin installer for game plugins; most terrain and multiscale machinery lives in the Spacetime Engine repository. This distinction matters when borrowing the model: reuse the engine's demonstrated separation and demand logic as evidence, but do not attribute every engine mechanism to game content or assume its terrain-specific architecture is the final USF object model.

The POC's Field viewer remains a separate unresolved boundary. Core `Field` exposes both `sample(address)` and typed backing `procedures()`. POC sphere procedures already have finite center/radius, while the workbench's `WorldSample<T>` only records point positions and values, so it cannot describe voxel-cell bounds or mesh connectivity. For 3D inspection, there is no natural finite whole-view sampling volume: a useful policy needs finite support/extent where available, camera projection/frustum, a bounded representation budget, and an explicit fallback for unbounded baselines. This supports investigating a procedure/source geometry or conservative-bounds capability plus view-controlled representations; it does not yet justify adding a generic geometry method to Core. The first actionable proof can use the existing sphere support and a bounded cube procedure, then see what the interface actually lacks.

The owner approves the numeric convention `Scale s = 10^s metres per local coordinate unit`, with `S+35` coarsest and `S-35` finest. This is a unit interpretation; an object's extent is a separate value. The earlier question contrasting unit size with cube side length was poorly phrased: a cube whose side is one local unit at S+35 corresponds to `10^35 m`, but the cube need not be one unit wide and finer representations must work through bounded local charts rather than one enormous coordinate. Whether every one of the 71 possible labels must be actively declared in each POC definition remains open. Hierarchy ancestry, pass-through ancestors, and same-object-plus-detail interpretation are clarified above. No source was changed in Spacetime Engine or Loo Cast Game.

#### Scale-aware dimensional state and fidelity — owner direction, 28 December 2026

The owner emphasizes that bounded local coordinates are only the easiest example. USF must eventually make high-range, high-precision domains practical across gravity, electricity, magnetism, temperature, pressure, collision/fracture and related behavior, while retaining ordinary local calculations. Position, velocity, acceleration, angular state and inertia do not share one spatial multiplier: their dimensions and chart/time dependence differ. Field values such as temperature, current, magnetic flux density and energy also have independent dimensions and magnitudes. The shared scale model therefore needs dimensional state and transformation rules, while each content domain remains responsible for its valid equations and model changes.

Temporal intent: keep the outer application/simulation cadence fixed; each local simulation is parameterized by both spatial and temporal context, so local elapsed time can be reinterpreted without changing that outer cadence. This is directionally consistent with P17 and R12.1. It is not yet a complete model for fast unresolved dynamics: R12.2–R12.3 explicitly require useful aggregate representations and meaningful consequences, because merely enlarging a local `dt` or scaling a force is not generally sufficient. Spatial/temporal unit maps, dimensioned state, and logical/model fidelity remain distinct, potentially coupled axes.

The owner confirms the spatial and temporal axes should be separately authored, with content free to couple them through a rule where appropriate. Neither axis is universally derived from the other. The ordinary Loo Cast spatial-zoom/time-progression coupling remains a content/world rule to specify; it does not change host cadence.

Gravity gives a concrete dimensional check. For local length, mass, and time units `L`, `M`, and `T`, respectively, the Newtonian local coefficient is `G_local = G_physical * M * T² / L³`. The familiar local gravity equation can then keep bounded local positions and times while its coefficient changes with the authored unit context. Cross-scale exchange must also transform position, velocity, acceleration and any Field procedures consistently; with non-affine time or moving/rotating frames, derivatives need the corresponding chain-rule and frame terms. This is an engineering derivation for the Newtonian proof, not a universal USF law. Angular velocity scales with inverse time; inertia carries mass and squared-length dimensions and rotates with its frame; vector/tensor Field values need domain-appropriate frame transformations. Temperature and electromagnetic quantities require their own dimensional/unit contracts.

Logical/model LOD is not the same as those unit choices. The existing R05.6–R05.7 research already calls out intrinsic, observational and representational scale, plus distance, angular extent, relative magnitude, causal relevance and interaction accessibility. A distant neutron-star collision may use a coarse but causally meaningful event model; closer observers may demand intermediate structure; near the event, fine collision/fracture detail may become relevant. This may select different compatible models and representations while leaving outer cadence and scale-unit definitions intact. How those models preserve/aggregate state and transfer authority remains open.

This checkpoint records the owner's ambition and a concrete dimensional anchor, not an approved universal unit algebra, unit registry, kernel trait, or cross-domain transform API. The next research discussion should separate: (1) spatial chart units, (2) temporal units/rate maps, (3) dimensioned property/magnitude representation, (4) derivative and frame transformation, and (5) logical/model fidelity. Do not collapse these into one `Scale` value. No code change follows from this research note alone.


#### Cube scale proof: bounded refinement and Phenomenon identity — owner direction, 29 December 2026

The owner selects a bounded local refinement when moving from the cosmic cube toward S0: the finer chart is a finite region of the larger cube, not a second drawing of its entire extent. The S0 region may reveal more detail while retaining its link to the larger reality. This makes region mapping and representation identity separate concerns.

The owner clarifies that a Phenomenon is not synonymous with one ECS entity or one manifestation. One logical Phenomenon may have several scale-local manifestations; a subregion may also be a Phenomenon with its own identity. Fractal pieces can be authored Phenomena and linked to a composite Phenomenon. Therefore `same logical identity across scales`, `finer region refines coarser reality`, and `distinct object is part of a composite` are not interchangeable relations. The scale root has no higher-scale parent; generated descendants must retain an ancestry chain, with pass-through ancestors permitted. The precise general relation API remains an implementation question, but the four cube scenes must exercise these distinctions rather than resolving them through renderer structure.

The first geometry proof is deliberately non-physical: a cube does not imply mass or gravity. Four scenarios pair solid/fractal geometry with cosmic/ordinary scale, while sharing authored procedures, classification, Semantic State, Phenomenon identity, and generic spatial presentation. The fractal proof should exercise both identity cases: one logical cube realized at multiple scales and distinct attached cube Phenomena. The workbench should request/render geometry generically; its sampling or meshing budget is a representation decision, not an authoritative Field grid.

The owner adds a UI direction: the geometry view should be a reusable inspection/editing surface for geometric properties and the procedures/state from which other content derives, not a cube-specific visualizer. This touches semantic and authority boundaries: edits must become content-supported commands and flow through the accepted transition. The current slice now exercises that path for scale-local center and half-extent edits: surface selection and the generic inspector target one manifestation, then one content command updates the backing Box Field procedure, accepted geometry Semantic State, and display mesh together. The all-scale workbench view uses labeled, side-by-side local charts with display-only spacing; clicking one drills into that scale. This is an inspection atlas, not a shared physical chart. It proves this one path only; it does not yet provide reusable domain-policy selection or authoring for coupled properties.

The owner extends the authoring goal toward domain integrations with their own composable policies. A geometry edit may affect physical properties through a content-owned rule: changing volume might preserve mass and therefore change density, or preserve density and therefore change mass. These are mutually exclusive policies for a given transition unless content explicitly defines a more complex combined law. Geometry itself should not choose either rule, and Core should not impose a physical interpretation. A future workbench inspector should expose the active authored policy and issue an edit intent that content can validate and publish coherently. This is a direction to investigate after the geometric edit path is proven, not a request to add mass or density to the cube scenarios.

This closes the earlier question of whether attached small cubes must all be renderer-only detail or always independent physical objects: authored content chooses their Phenomenon and relation semantics. It does not establish a universal hierarchy primitive, geometry Field API, mesh contract, or arbitrary multi-scale transform system. Those must be kept to the minimum contract actually required by this vertical slice.

#### Fractal scale coverage and view scope — implementation evidence, 29 December 2026

> Historical checkpoint. The recursive cube checkpoint below supersedes the repeated per-scale arrangement described here.

Reviewing the running cube scenarios exposed a gap between the declared scale ancestry and authored content. The cosmic fractal had declarations from S35 to S0 but only a root manifestation at S35 and the remaining content at S0; the ordinary fractal used only S0 and S-1. Thus the middle domains were empty pass-throughs, and the S35 chart appeared as an isolated extra cube rather than as one level of the fractal proof. The content now has seven authored geometry Phenomena per domain: Cosmic Fractal spans all 36 labels S35…S0, and Ordinary Fractal spans S0…S-35. The root keeps one logical ID with an adjacent-scale `refines` chain; each scale authors its six attached cubes as distinct Phenomena linked to that scale's root by `part-of`. This improves the scale-coverage proof but does not settle a universal chart transform or claim the display atlas is one physical coordinate chart.

`All` was also being inserted into `UniverseSnapshot.scales`, conflating a view scope with a content-defined domain. The Core observation request now uses `ScaleSelection::{Default, All, Specific(String)}`; the snapshot's scale list contains only actual labels. `All` asks content for an aggregate observation, and the POC combines per-scale observations while leaving mixed-chart spatial extent unset. The workbench remains responsible for its labeled, display-only atlas layout. This is a typed distinction in the runtime observation contract, not a Core-wide scale hierarchy or a claim that every simulation has 71 active domains.

The workspace compile check passed at this checkpoint. No tests were added or run, and the changed cube view had not yet been visually inspected in the running workbench. The atlas description above is superseded by the entity-realization and mapped-composite checkpoint below.

#### Logical Phenomenon, scale-local realization, and view projection — implementation checkpoint, 29 December 2026

After reviewing the prior entity-split work in the Spacetime Engine (`UsfEntity → authority partition → logical realization → presentation projection`) and the related Living Research Map, the POC implements the narrower seam that the cube proof currently needs: one durable logical `PhenomenonId`, one `RealizationId` per scale-local computational realization, and a view-only projection derived downstream. This deliberately does not copy the Engine's authority-partition layer into the POC.

The Core observation contract now carries optional realization identity on Phenomenon, Semantic State, and spatial-geometry snapshots, plus explicit realization relations. The cube content owns the adjacent-scale `refines` mappings; its logical `part-of` Phenomenon relations remain separate. The Bevy POC stores each logical Cube once, stores each local realization and its mesh separately, and links accepted SolidGeometry Semantic State to that realization. A property edit can target the realization ID, so repeated realizations of one logical Phenomenon are no longer ambiguous. Removing a logical Phenomenon removes its realizations; removing a Box procedure removes the matching local realization.

Cosmic Solid and Cosmic Fractal now author the root realization at every scale S+35…S0; Ordinary Fractal authors it at S0…S-35. The adjacent mapping chain defines each finer root chart's bounded region in its coarser parent. Fractal attached cubes remain distinct logical Phenomena with local `part-of` relationships. `All` remains a view/observation scope rather than a scale label.

The runtime workbench composes these mappings in the view layer for geometry, Phenomenon points/vectors, trajectories, computed Field samples, and coordinate grids. Mapped charts are presented in the S+35 chart for the current composite mode; disconnected charts retain a clearly separate inspection offset. Per-scale mode continues to show native local coordinates. The mapping is a chart/presentation input, not a physical interaction or world-topology rule. The current projection uses bounded affine composition and rejects missing/non-finite mapping data; it does not modify accepted simulation state.

This is a concrete entity-split and composition proof, not a complete multi-scale viewport. The composite currently anchors in the coarsest mapped chart rather than dynamically re-anchoring to the observer's scale, so very fine geometry may be below visible resolution in that view. No portal/wrapping topology, general nonlinear or non-Euclidean chart map, authority-transfer rule, or general realization synchronizer was added. Those remain separate questions. The workspace compile check passes; no tests were added or run, and the view has not yet been visually inspected in the running workbench.

#### Recursive cube generation and nested chart composition — implementation checkpoint, 29 December 2026

> Historical checkpoint. Its single deep continuation and eager/frontier notes describe the intermediate implementation only; the full recursive, view-demand-driven result is recorded in the later checkpoint below.

The preceding “Fractal scale coverage” checkpoint is superseded: six independent attached cubes authored at every scale were not recursive generation. The four cube scenarios now keep the root's complete pass-through `refines` chain, while the two fractal scenarios use one content-authored, top-down face-child rule. An expanded parent produces six distinct child Phenomena at exactly the next finer scale. Each child has its own local geometry procedure and a `part-of` realization mapping into its direct parent region. Generated identities derive from the seed and parent path, not tick order.

The fractal demonstration starts at the coarsest authored realization and reaches the configured current-scale floor across all 35 adjacent transitions. Every expanded parent generates six finer face children, but one content-selected face continues recursively while the other five remain terminal. This creates 210 generated children across the 36 scale levels with a one-parent frontier, instead of an exponential full six-way tree. One parent expands per fixed host tick; the outer cadence is unchanged. Generation does not descend below the content-declared current scale. This is a scale-spanning recursive spine with six sibling regions at each step, not a fully branched fractal. A complete six-way fractal would need compact procedural or demand-driven branches, not a larger eager frontier. Removing or editing a generated parent removes its stale descendants; a later generation step can rebuild them from the accepted parent.

Composite geometry no longer flattens a full realization chain into one large coordinate transform. The provider retains each explicit spatial chart mapping, and the shared surface compositor recursively draws mapped realization groups in local camera/depth charts. Phenomenon relationships are separate data and do not select a rendering operation. A spatial chart mapping itself carries the bounded region and basis needed to place its source chart within its target chart; the workbench uses those mappings for nested presentation. It projects the mapped parent region to the viewport, marks that screen region in stencil, replaces the parent pixels there with the panel background, then draws the child chart through the mask. Screen-space stencil is a backend implementation of the chart mapping, not a generic relation model. The view path is limited to the configured current scale and its coarser ancestors; it neither renders nor simulates below-current-scale descendants.

Review found that `All` had erased the current-scale floor in the viewport, allowing finer observations into the render tree. The viewport now remembers its last specific scale while `All` is selected, and only that scale and coarser geometry are composed. While in the composite, wheel input steps that presentation floor through the authored scales; camera zoom remains bounded and the host simulation cadence is untouched. Recursive content validation also requires a real starting realization, and POC create/add commands reject scales finer than the authored floor instead of silently bypassing the boundary. Rendering now maps the parent camera direction through each child-to-parent basis and rebuilds the parent depth inside a child aperture after drawing that child; unrelated root charts start with independent depth. This prevents local depth values from one chart from occluding siblings or parent geometry in another chart.

The compositor is still a bounded cuboid-region proof: the relation carries a center, half-extents, and basis. The backend now rasterizes the mapped cuboid in the parent chart and depth-tests its actual faces against the parent surface before marking stencil coverage; the stencil is still the compositing mechanism, not the aperture contract. This prevents a mapped back-face region from erasing nearer parent geometry. Arbitrary aperture shapes, multiple parent placements for one realization, and broader chart topology remain open. Depth buffer repair and compile evidence do not replace interactive visual verification.

Reviewing the reported All-view lag found that scale-floor filtering parsed only `S0` labels, while the POC publishes bare numeric labels such as `0`; the filter therefore did nothing. The canvas now accepts both forms and removes finer geometry before building the recursive render tree. The compositor also packs all group and aperture vertices into one frame buffer upload, reuses a capacity-managed VBO, uses indexed group lookup instead of a linear search for each insertion, and caches shader-uniform locations instead of querying them during every nested draw. These changes remove repeated CPU allocation/search and OpenGL upload/query work, but no running-workbench frame-time measurement has yet been collected; interactive performance still needs verification on the owner's setup.

The cube face geometry recipe and child-size ratio now live on the content definition. The runtime applies that recipe, assigns seed/path identities, and owns the bounded work frontier. Editing a side child no longer promotes it into a new recursive branch; only the authored continuation path can be requeued. Generation validation requires an adjacent scale ancestry down to its declared floor, and expansion preflights child identities and budget before publishing the six children. Generated-child ownership is tracked separately from authored `part-of` mappings, so deleting a parent does not implicitly destroy unrelated authored children.

The geometry renderer remains a workbench projection and does not author or mutate simulation state. Generation remains POC-owned and does not depend on camera visibility. The workspace compiles with the locked dependency set and `git diff --check` passes; no tests were added or run. The updated composite has not yet been visually verified in the interactive workbench. Demand-driven continuation of all six branches, shape-aware aperture contracts, multiple parent placements, edits that preserve or transform descendant state, and general non-Euclidean mappings remain open.

#### View-dependent geometric LOD — owner direction, 29 December 2026

The owner highlights that visible representation fidelity should diminish when geometry is barely resolved from the current viewpoint, and rise when its projected presence warrants detail. Distance alone is not enough: camera position, orientation, projection, and final visible footprint determine what the view can resolve. Keep this separate from Scale-domain membership, local unit interpretation, and simulation/model fidelity. The nested compositor applies a deliberately local presentation policy: it projects each mapped cuboid silhouette in its parent chart, clips it to the viewport and every ancestor aperture, then opens a child chart at 64 square logical pixels of clipped silhouette area and at least 2 logical pixels on each screen axis. Once open, it stays open until it falls below 16 square logical pixels and 1 logical pixel on either axis. Clipping box edges against the perspective near plane prevents a close region from vanishing from the estimate. The parent chart remains the lower-detail representation. This stops local child-chart framing from independently claiming detail that has only a tiny final screen window. CPU LOD measures projected overlap through the geometric aperture chain, not the final depth-tested pixel mask; nearer parent/sibling surfaces can still hide counted pixels. This affects neither accepted state, generation, nor host cadence. The thresholds are specific to opening nested geometry charts, not universal to other representations and not a Core/content invariant.

The same observer-driven idea applies differently to other presentation data. Computed Field visualization still uses a fixed sample layout; points need to retain selectable hit targets while their displayed geometry may simplify; vector/scalar marks may need density reduction or meaningful aggregation; trajectories may simplify by projected error while preserving important turns and endpoints; and coordinate grids should avoid overlapping projected lines. Current non-surface layers also project directly and do not inherit nested chart aperture masks. These are follow-up workbench/provider problems, not reasons to mutate simulation state or change the host tick cadence. General view-aware provider inputs and representation-specific detail policies remain open.

The owner's clarification keeps this choice concrete: one bounded object may be represented as one Phenomenon when one local form is adequate (for example, `TerrainSphere`); when its extent or required detail is too large, the represented space is divided into bounded patches (for example, `TerrainPatch`). Whether a patch is its own Phenomenon or a region/realization of a larger Phenomenon is a content decision. Do not invent a universal candidate-set, coverage, or identity layer for this yet. The workbench may cull or select available patches for the current view, but that is observation and presentation; it must not cause authoritative world generation or change simulation state. The current cube aperture proves nested scale-chart presentation, not general spatial partition selection.

#### All-scales idle cost and chunk residency — measured correction, 29 December 2026

> Historical checkpoint. The eager materialization and missing chunk-loader statements below were true at this measurement point and are superseded by the later frustum-driven checkpoints.

The owner reported severe lag in All-scales mode even with every visualization disabled. A Release-mode probe of the `CosmicFractalCube` POC directly called `RuntimeAccess::observe(All)` 100 times. Before the projection refactor, 36 scales, 276 Phenomena, and 276 meshes took 3.463 seconds total (34.6 ms per observation). After replacing the per-scale scans and nested entity lookups with one ECS walk plus keyed joins, the same probe took 121.6 ms total (1.22 ms per observation), about 28x faster. This remains observation construction cost, not a complete UI frame measurement. The workbench also retains the snapshot behind an `Arc`, keyed by state revision, exact observation context, and status; steps, resets, successful edits, or changed context trigger a rebuild. Camera movement therefore rebuilds the snapshot. No cached-frame or interactive frame-time measurement has yet been collected.

The current cube content is still eagerly materialized: the recipe creates a bounded first two levels of six-face branching and then a single deep continuation. It is not a spatial chunk loader, and it does not demonstrate all six branches continuing through the full scale range. A genuine loader remains a POC/runtime responsibility driven by explicit spatial demand: content defines refinement and pass-through rules; Bevy resources and systems own demand processing and residency, run through a POC streaming schedule independent of simulation ticks; and the runtime preserves top-down ancestry and stable identities. The workbench may provide view-demand data, but it does not author geometry or become the authority for loaded state. Persistence of unloaded state is deferred. This is now an active gap rather than a deferred question about whether the sparse branch is sufficient.

#### Frustum-driven cube realization checkpoint — 29 December 2026

> Historical checkpoint. This records the first demand-driven version; its single-branch and host-owned-frontier statements are superseded by the recursive and ECS-resource corrections below.

The eager frontier drain and the call from `CubeUniverseState::step` are removed. A new engine-neutral Core `ViewDemand` carries six inward-facing frustum planes, an optional scale-local realization anchor, and the composite scale floor. Perspective and orthographic viewport modes derive the planes from their camera pose and current viewport aspect ratio. The workbench publishes this descriptor through `ObservationContext`; it supplies view demand but does not choose geometry or mutate loaded state.

The POC now services that demand before constructing an observation, without advancing the simulation clock. A dedicated POC-authored Bevy schedule tests candidate refinement parents against the frustum in each candidate's local chart. The POC's authored face-generation rule materializes only child regions intersecting the current frustum; it leaves off-view children unrealized and retains the parent for later view demands. Generated branches outside the current view are removed; authored root/pass-through realizations remain. Chart planes are carried across the existing scale-mapping tree, including sibling branches through their shared ancestor, so the frustum and candidate child region are compared in the same local chart. That conversion currently requires orthonormal mapping bases, now checked when the content definition is validated. Generated IDs remain deterministic from the content seed and parent path. Unloaded state is not persisted; returning view demand reconstructs it from the same parent and recipe. Eviction requeues a retained expandable parent, and re-expansion reuses still-resident siblings instead of treating them as ID collisions. The active anchor and its ancestry are pinned during eviction. If an external removal invalidates an explicit anchor, the POC refuses to reinterpret that stale chart's planes in another chart and waits for fresh view demand; when no anchor was supplied, it can choose a live selected realization or authored root.

This changes the demonstration from startup/tick-driven eager generation to view-demand-driven realization and residency. The Bevy schedule owns visibility selection, while the POC host still applies the selected generation tasks and owns the durable frontier/residency metadata. That split does not yet satisfy the intended Bevy-owned streaming boundary; moving the state transitions themselves into ECS resources/systems remains open. The authored proof still deliberately limits full six-face expansion and follows one deep continuation path; the loader does not yet imply an exponential six-way tree or a general-purpose spatial index. The latest `cargo check --locked --workspace` passes. No tests were added or run, and interactive behavior across camera/chart changes remains to be verified in the workbench.

#### Recursive frustum residency and Phenomenon relation semantics — owner clarification, 29 December 2026

The owner clarifies that small Phenomena may be intrinsic partitions of a larger Phenomenon, not only attached additions or detail extensions. These are different relationships and must not be conflated in the data model. Cube content distinguishes `PartOf` from `AttachedTo`: an intrinsic part requires an explicit realization-to-realization chart mapping into its whole, and its mapped region must lie inside the whole's region; an attached Phenomenon may extend beyond the other Phenomenon's bounds. Relation snapshots preserve realization endpoints when the content binds a relation to a specific local pair. The generated cubes placed beyond each face are `AttachedTo`, not `PartOf`. The ordinary solid-cube scenario now authors eight smaller cube Phenomena whose mapped regions tile the parent cube, exercising intrinsic partition independently of recursive face attachment. The relation means intrinsic bounded membership; a single relation does not claim exhaustive coverage, and the eight-piece coverage is authored by this scenario.

The fractal recipe no longer has a two-level branching cap followed by one privileged continuation face. Every visible face-child can itself branch across all six faces down to the declared scale floor. The full recursive tree is defined by the content recipe, while the frustum and chart anchor are input information. The cube-specific POC policy interprets those inputs against its face-child geometry and its residency budget; neither Core nor the workbench defines a universal “frustum means generate” rule. Only demanded branches become resident. Stable seed/path identities let unloaded children return deterministically; persistence remains deferred. The simulation update cadence is unchanged. The POC still owns the durable frontier and applies expansion/eviction after Bevy selects candidate work, so a fully ECS-owned loader remains open. The face recipe describes outward attachments; the separate ordinary-cube scenario demonstrates an authored intrinsic partition.

#### Full-range fractal and streaming ownership correction — 29 December 2026

> Historical checkpoint. The fixed-frontier policy described below is superseded by the expandable-inventory correction at the end of this map.

The cosmic fractal now spans the complete authored S+35…S-35 range (71 scale labels). Cosmic Solid remains S+35…S0. Ordinary Fractal now declares S+35…S-35 ancestry but enters recursive generation at its ordinary-sized S0 realization; the coarser scales are explicit pass-through ancestors. `CubeGenerationConfig` names the root realization rather than inferring the coarsest item. The ambiguous generator field name `current_scale` is now `generation_floor`.

Each demanded parent may continue all six face branches, subject to the content-authored region rule and bounded generation frontier. The child recipe's local half-extent ratio and adjacent scale mapping determine where each new local realization sits in its parent chart. The workbench composes each mapped chart recursively. For a nested child without its own active chart anchor, the compositor now maps the full parent camera through the inverse chart transform; it no longer resets the child camera to a centered framing. The renderer remains an aperture/LOD presentation system and does not create simulation entities.

Persistent generation frontier, expandable-parent identities, and resident child→parent ownership now live in `CubeStreamingState`, a POC Bevy ECS Resource. The Bevy schedule still performs budgeted candidate selection only; content-specific candidate construction and accepted entity, relation, Field, and eviction changes remain in the `CubeUniverseState` host. A saturated frontier now defers unmaterialized children instead of failing a view service. Runtime-edited generated realizations are pinned in residency so camera movement does not discard accepted edits. Unedited generated Field procedures, semantic states, and Phenomena are still created and removed with residency; this is a deliberate current POC policy, not a general truth-versus-residency contract. A reusable layer that can evict presentation residency while preserving or restoring authored changes remains open. This is a more honest Bevy boundary, but not yet a fully ECS-system-owned loader. Whole-frame performance has not been measured. No simulation tick-rate change was made.

The ordinary solid-cube partition keeps eight same-scale `PartOf` Phenomena mapped into the parent. Editing a parent now rejects a geometry change that would place any authored part region outside it. Same-scale mappings are composed in the view but remain distinct from scale navigation steps. The view's optional `scale_floor` is presentation demand; cube content uses it to stop generating finer detail than the active view requests, while `generation_floor` remains the content-authored lower limit.

The workspace passes `cargo check --locked --workspace`, and `git diff --check` passes. No tests were added or run. The updated 71-scale scene and nested camera behavior have not yet been visually reviewed in the running workbench.

#### Multi-scale audit follow-up — 29 December 2026

> Historical checkpoint. The final paragraphs' fixed-frontier and repeated settled-view scan notes are superseded by the expandable-inventory correction below.

The audit found UI consistency and idle-work issues in the in-progress implementation. Chart-bound, matrix, and point transform math now lives in one internal `chart_transform` module shared by observer navigation, provider projection, and the depth compositor. Scale navigation uses the actual fixed normal in orthographic planes and the camera direction in perspective; it enters a finer realization only when the viewport center ray intersects its direct mapped region. It no longer picks an unrelated nearest child when the observer is outside every region. Scale labels are parsed once through a fallible helper instead of silently treating malformed labels as S0. Transform inversion and camera assignment reject non-finite results before changing the view. A bounded round-robin cursor gives visible generation parents a fair turn when the per-pass budget truncates work. View servicing reports a snapshot change only when accepted residency actually changes, and a settled identical demand is a no-op until demand or POC state changes. No tests were added or run; the full workspace check, formatter, and whitespace check pass.

Chart-map extent semantics are now stated explicitly: extents use target-chart units along source-chart axes, with the basis mapping those axes into the target. The current UI still derives the source chart extent from the observed geometry bounds. That is sufficient for this bounded cube proof, but it couples chart conversion to the chosen geometry representation; a general realization contract should expose authored chart bounds separately from rendered mesh tessellation.

The remaining performance boundary is explicit: the per-pass budget bounds selected expansions, not the initial scan of all pending frontier tasks or the residency eviction scan. The round-robin cursor prevents starvation but does not reduce those scans. This bounded cube proof therefore has not established the desired low-microsecond whole-system performance and still needs an indexed or top-down demand traversal before the same policy is used at substantially larger frontiers. The visual behavior has also not been manually inspected in the running workbench.

#### Expandable inventory and view-service lookup correction — 29 December 2026

The audit found two structural problems in the intermediate streaming service. First, its fixed-size task frontier could fill with parents that each needed room for both their own continuation and demanded child work; at that point no task could make progress. Second, a newly added lookup index was built before checking whether an identical view had already been serviced, so the no-op path still walked all ECS entities and cloned Field procedures on every repeated observation. A stale per-pass index also needed to account for identities generated by earlier candidates in the same service pass.

The POC now treats expandable realizations as the durable work inventory and lets the Bevy schedule's per-view budget select which parents to service. There is no bounded parent queue to deadlock. A separate content-authored `max_generated_realizations` limit bounds generated resident entities; a full limit defers children, and the same view can retry after an accepted state or residency mutation invalidates the processed-view key. The temporary ECS lookup index is built only after the no-op check, uses the same canonical first-Field-per-scale lookup as the existing POC, and tracks IDs generated during the current pass before validating later candidates. Each parent computes its child recipe once per service pass and batches admitted Field procedures into one Field replacement before publishing the corresponding Phenomena, realizations, Semantic States, relations, and chart mappings. This keeps domain decisions in the cube POC and leaves frustum demand as input.

The schedule now selects parent tasks directly from the expandable inventory with a round-robin BTreeMap cursor before demand transformation and child planning, so that part of the service is bounded by the configured pass budget. A new demand starts at its nearest expandable chart ancestor, reducing wait for the active view's direct refinement when the inventory is large. Per-demand progress records remaining inventory entries until a full sweep completes, allowing a no-op view to settle even when the inventory exceeds one pass. A changed demand still builds a resident ECS index and checks generated residents for eviction; those scans are not bounded by the parent budget. Full workbench frame timing remains unmeasured, the host still applies accepted realization changes after Bevy schedule selection, and interactive branch-capacity behavior has not been manually verified. The outer simulation tick cadence remains unchanged. No tests were added or run.

An explicit runtime removal is distinct from streaming eviction. Eviction preserves the parent's recipe so the same deterministic realization can return when the view demands it again. A user removal records a run-local suppression for generated identity; reset clears it. This prevents a live view request from silently reversing an explicit delete while preserving ordinary unload/reload behavior.

Generated subtree eviction now gathers the full descendant set once, stages removals grouped by scale, rebuilds each affected Box Field once, and applies the matching ECS and relation removals as one host transition. This removes recursive full-map scans and per-realization Field rebuilds from the previous path. Editing a generated parent also invalidates descendants before rebuilding the edited Field from the post-invalidation procedures, avoiding stale descendant procedures being restored by the edit.

Generated path IDs are checked against a run-local identity ledger that survives residency eviction. A hash collision with another path now fails materialization even if the earlier realization was unloaded; reloading the same parent/scale/face path keeps its identity.

The composite viewport now reconciles a removed chart anchor against surviving realizations before publishing another demand. If it must switch to an unrelated chart, it reframes there rather than interpreting the old local camera coordinates as if they belonged to the replacement. The open demand contract still does not identify which representation/provider is requesting realization work, and the Bevy schedule still performs candidate selection rather than owning the accepted ECS transition.

A final review found two concrete corrections. A repeated saturated view now caches its settled no-op even if undispatched parents remain; only work deferred by the per-pass budget keeps the same demand active for another pass. The face-generation recipe also receives the parent's current local center, so editing that center and regenerating descendants keeps attached regions relative to the moved parent rather than the chart origin. These corrections were compile-checked but not interactively exercised.

The audit also caught a regression against the earlier current-scale-floor behavior: entering `All` reset the floor to the finest declared scale. Composite mode now retains the last specifically selected scale as its active floor (or starts at the coarsest chart if entered without a remembered scale), then moves the floor with each semantic chart step. This follows the owner's scope of current scale and coarser context while avoiding finer content requests until navigation enters it.

Two additional boundary corrections came from the branch review. View demand now derives its scale floor from the active `ScaleSelection`; the cube runtime uses the same content-selected first scale for `Default`, an exact scale for `Specific(s)`, and the composite demand floor for `All`. A retained realization selection is used as the camera chart only when it is resident and matches the requested scale, preventing a newly selected scale from streaming against old-chart planes. POC `UniverseComposition::install` now prepares classifications and both Fields for every scale before the first ECS mutation; related-scale gravity reads authored parent procedures rather than assuming the parent has already been installed. The install contract is recorded in `crates/usf-poc/INVARIANTS.md`. These checks were compile/format reviewed only; no tests were added or run.

Camera pose and view demand are no longer part of the stable workbench snapshot cache key. The session still services view demand first and invalidates the snapshot when residency changes; when service reports no accepted change, changing the camera does not rebuild and deep-copy the same all-scales observation. Candidate discovery and eviction still scale with resident/frontier size, so this is not a full frame-time or whole-loader bound.

#### View-chart anchor validity — 29 December 2026

An independent branch review found that a composite chart anchor could survive a scale-mode transition or explicit realization removal and still be copied into a non-composite `ViewDemand`. The cube host accepted any supplied ID, so a removed anchor could fail its later resident-index check after task scheduling on every repaint. The viewport now includes chart anchors only for `All` scale mode; the POC rejects a nonresident explicit anchor before scheduling. Reconciliation also checks that the current chart is not finer than the selected composite floor. If a removed chart has no live replacement at or above that floor, it withholds the view demand rather than clearing the ID and reinterpreting old planes in a fallback chart. Core's six-plane contract is unchanged. No tests were added or run; workspace compilation is the mechanical check, and the workbench still needs interactive verification for removal while streaming in both composite and specific-scale modes.

In the same audit, provider source registration/resolution and cross-scale chart projection were separated into `providers.rs` and `spatial_projection.rs`. Existing provider-facing projection functions remain available through the provider module; this is a responsibility boundary, not a new visualization abstraction or behavior change.

The four runtime workbench pages also had their own copies of the viewport lifecycle order (allocate/input canvas, track camera, publish view demand, and sync observation location). That sequence now belongs to the shared `viewport_canvas::begin` path. Pages still choose their interaction mode and retain their own selection/editing behavior, but can no longer drift in when they publish demand or camera location.


#### Multiscale POC responsibility and transaction audit — 29 December 2026

A structural review split the cube POC host into focused modules for app installation, geometry edits, realization lifecycle, chart-space frustum transformation, recursive realization planning/materialization, and view residency. These remain internal parts of the POC host; the file split does not create a generic loader API or move cube-domain policy into Core or the workbench.

The review found that geometry editing previously invalidated generated descendants before resolving the replacement Field, mesh target, and accepted geometry Semantic State. That could reject an edit after already deleting accepted descendants. The edit now computes the final Box Field with descendant procedures removed and the edited procedure applied, classifies the replacement, builds its mesh, and resolves all target components before subtree invalidation. The only post-invalidation work is the corresponding preflighted Field, mesh, Semantic State, and residency update. `crates/usf-poc/INVARIANTS.md` records this all-or-nothing boundary.

Streaming snapshots also previously deep-copied the generated realization/Phenomenon path ledgers, whose history is intentionally retained across eviction to detect deterministic identity collisions. Streaming snapshots now share immutable residency maps, pinned IDs, path ledgers, and suppression IDs through `Arc`; accepted mutations use copy-on-write after the temporary snapshot is released. This makes per-parent inspection independent of collection size and avoids repeated deep copies of historical paths. The retained history itself is still unbounded across a long run. Parent demand planning is bounded per service pass, and one unchanged demand completes a finite inventory sweep before caching; temporary ECS index construction, eviction, and resident bookkeeping still scale with live resident state. No simulation tick cadence changed. No tests were added or run; the locked workspace check and whitespace check passed after the audit changes.

At that checkpoint, mutable cube topology had moved to `CubeRuntimeTopology`, a POC ECS resource. It owned accepted Phenomenon relations, spatial chart mappings, and monotonic runtime identity allocation, while `CubeUniverseDefinition` remained authored startup input. The later one-Universe migration below replaces that separate definition/state path with `PocUniverseDefinition` and the shared POC runtime state. The original boundary observation remains historical: the POC host coordinated entity/Field/Semantic-State writes rather than authored Bevy systems.

Visualization providers now declare whether a visible request requires spatial realization. The viewport combines that capability across enabled sources before publishing frustum demand. A coordinate grid alone no longer starts cube residency work; Phenomenon geometry, trajectories, and spatial geometry opt in. This is a workbench-to-observation request signal, not a Core rule that frusta generate content. Other remaining gaps are still material: changed-demand index/eviction work scales with resident state, and the loader's accepted mutations remain host-coordinated.

Initial install and streaming materialization now share one POC integration function for the box procedure → classification → accepted Solid Geometry state → Cube realization and mesh preparation path. Geometry edits use the same classifier entry point. The three-layer assembly is therefore authored once at the host boundary, while BoxClassifier and Cube manifestation remain independently owned content. Startup and runtime mutation still have separate commit paths because one installs a whole authored definition and the other applies a preflighted accepted change to a live World.

## POC transition input and composition ownership — 29 December 2026

The audit found two avoidable copies around accepted tick preparation. The ECS composition resource cloned every authored `PocScaleContent` even though execution only reads scale ancestry and spacetime mappings; it now stores those metadata values only. At tick start, accepted spherical-mass Semantic State, orbital Semantic State, and Mass Field procedures are gathered in one read-only ECS pass across declared scales. This avoids separate whole-world scans per scale and avoids cloning the full indexed Mass Field to read its procedure list. Each scale now makes one mutable body snapshot for substep evolution rather than cloning the same snapshot twice, and consumes accepted Field procedures by reference until it builds the next Field. Candidate evolution and the existing preflighted publication owner are unchanged. Cross-scale interpolation, recentering, and consistency checks now live in `ecs_integration/scale_relations.rs`; `schedule.rs` owns the tick order and scale substeps, while `publish.rs` remains the accepted-state writer. In the Fields browser, computed choices are now enumerated per installed scale and matched by both Field ID and scale; the previous first-match-by-ID behavior made same-definition Fields at other scales select the first scale's source. Field widget identity also includes scale. A redundant all-scale/world-grid branch was removed because both sides called the same provider. The plugin host rejects recursive plugin registration while a plugin is building, rather than recursing indefinitely on a plugin dependency cycle. These are focused boundary and correctness cleanups, not a generalized content registry or state cache. The existing transition invariants were extended to state the read-snapshot and authority boundary. Workspace compilation is the mechanical check; no tests were added or run.

## Field observation dispatch cleanup — 29 December 2026

The POC's single-address and multi-address Field observation paths duplicated address conversion, scale parsing, Field lookup, and value projection, and their validation order could diverge. Single-address observation now delegates to the batch implementation, leaving one POC-specific dispatch path for Mass and Gravity Field output. Batch observation validates all requested finite 3D addresses before parsing the scale, so one or many addresses use the same path. This is a local POC consolidation; it does not add a generic registry or change Core's paired Field sampling/procedure contract.

Cube Box Field observation also used to clone the complete Field representation and its acceleration data to sample one address. It now uses the existing borrowed ECS Field sampling integration directly. The indexed Field remains owned by its ECS entity; observation borrows it for the sample. The locked workspace compile and whitespace check pass. No tests were added or run, and workbench behavior was not manually exercised.

The cube geometry edit path had a related avoidable copy: it cloned the whole indexed Box Field, then copied its procedures into the replacement Field. It now resolves the ECS Field entity once and copies only its procedures while constructing the edited replacement, avoiding the intermediate index/tree clone. The replacement and all preflight checks still complete before descendant invalidation and accepted publication. Workspace compilation and whitespace checks pass; no tests were added or run.

Cube realization addition and removal now follow the same rule: retain the ECS Field entity, then borrow and copy only procedures needed to construct the replacement Field. Removal no longer clones every scale's Field representation while scanning. A changed-demand residency index still scans live ECS state and holds per-realization procedure copies, so these changes do not claim a bounded view-service cost. The cube runtime also no longer maps an invalid or unavailable `Specific(scale)` request to its first authored scale; exact scale selection now yields no selected scale, matching the gravity POC/Core meaning of `Specific`.

The broader audit confirms that the new cube path is not a completed multi-scale proof: scale-local cube realizations and mesh apertures exist, but stream-service accepted writes are still host-coordinated, changed demand still indexes resident entities, and the same-scale cube proof does not establish general pass-through or intrinsic-part refinement. In parallel, POC content ownership remains hard to read because the `usf-content/` tree does not yet expose the concepts as separate authoring units and the `src/` integration still carries sizable orchestration modules. These are active architecture gaps, not documentation-only caveats.


## POC Field implementation ownership and content granularity — 29 December 2026

The spherical-mass spatial acceleration implementation was under `src/fields/spatial_index.rs` even though its procedure contract and both consuming Fields are POC content. It now lives in `usf-content/fields/SphericalMassProcedures.field.rs`, alongside `Mass.field.rs` and `Gravity.field.rs`. The small PointMass-to-MassContribution conversion and Field-instance constructor remain POC integration code, now named `src/poc_mass_field_bridge.rs`; this bridge is where the simulation chooses how accepted Phenomenon state is projected into the authored Field procedure type. The generic-looking `src/fields` module was removed. This is a concrete boundary correction, not a claim that every content responsibility is now well-factored.

The inspection also found remaining authored monoliths: `Gravity.kernel.rs` combines derived-Field construction with point-mass evolution, numerical integration helpers, and validation; `POC.universe.rs` combines content composition, scale metadata, inventory, and validation; `Cubes.universe.rs` combines startup composition and generation policy. These responsibilities need to be disentangled by actual ownership before the content directory can serve as the promised place to author and reason about individual USF concepts. In particular, a file move alone does not establish whether point-mass evolution should be a separate Kernel or how Kernel output metadata should express state changes. Workspace compilation passes after the Field-boundary move. No tests were added or run.

#### Viewport point-scale projection correction — 29 December 2026

The runtime viewport searched the Phenomenon snapshot for a matching identity and approximate position to rediscover a rendered point's scale, then fell back to the scale already carried by that point. The search was redundant and could assign the wrong scale when same-position representations overlapped. Point selection and drag targets now use the projected point's own realization scale directly. This is a local data-flow correction; it does not address the larger built-in/custom provider contract split or multi-scale Field sampling demand. Workspace compilation passes; no tests were added or run.

#### Composite scale-floor observation correction — 29 December 2026

The cube generation service already used `ViewDemand.scale_floor`, but `CubeUniverseState::selected_scales` ignored it for `ScaleSelection::All` and projected every finer scale as well. Observation now retains only the active scale and its coarser context; malformed or undeclared floors produce an empty projection instead of silently widening scope. The workbench session cache also keys the composite floor, because changing scale charts can change an observation even when residency does not. This makes generation and projection agree on the view's active scope; it does not decide whether each pass-through chart ancestry step should also carry visible geometry.

That remaining distinction is now explicit in the checklist: `Cubes.universe.rs` authors one drawable realization of the same logical cube at every scale. The nested compositor can show these as repeated same-Phenomenon surfaces. The code has not yet established whether those are valid bounded regions of one reality, should be chart-only pass-through links, or need a different realization rule. This is a content/ontology decision and should not be hidden by viewport filtering. Workspace compilation and whitespace review are the mechanical checks; no tests were added or run.

#### Historical architecture audit — before one-Universe migration, 29 December 2026

**Historical snapshot:** The audit notes through the following pre-migration diagnosis describe an earlier branch state. They are retained for chronology, not as current source claims. The later “One-Universe migration correction” entry supersedes the statements below that cube scenarios use a second Universe/host/App or that cube content is not part of `PocUniverseDefinition`.

An independent audit found that cube scenarios then bypassed the POC's authored Universe and created a second `CubeUniverseDefinition`, `CubeUniverseState`, ECS `App`, installer, and `RuntimeAccess` projection. The scenario picker hides this split, but does not make it one Universe. The owner has now clarified the direction: the POC has one Universe; cube variants are scenarios/configurations within it, and this cleanup must not create another POC. Consolidation requires adding cube-authored content and generation policy to the existing POC composition and migrating cube observation, editing, and streaming onto the existing `PocUniverseState`/World boundary. A wrapper enum around two state implementations would preserve the same split and is not the target.

The audit also corrected the preceding in-progress notes against source. The candidate `CubeFaceExpansion.kernel.rs` extraction was reverted because it changed the authored generation model and was not a safe refactor. Cube face placement and the `CubeGenerationConfig` still live in `usf-content/universes/Cubes.universe.rs`; no `CubeFaceExpansionKernel` currently exists. The Newtonian N-body and exact-pair Kepler extractions remain in content beside the existing Field-derivation and related-scale gravity Kernels, while coordinator/model selection and final transition publication remain in POC `src/`. The compile check passes for the retained orbit extraction. No tests were added or run. The next cleanup should consolidate the two Universe/runtime paths before extending cube generation or claiming that all workbench scenarios share one POC composition.

Further boundary corrections were made during this audit. `PocKernels` was a one-field wrapper around `GravitySettings`, so it implied a Kernel collection/composition that did not exist; `PocScaleContent.gravity` now names the data it actually owns. The Universe inspector also applied a command while rendering its panel; it now returns that request to the frame's existing post-render command batch, keeping UI drawing from mutating runtime state mid-projection. The mechanisms page now calls its list a definition catalog and says active Kernel selection is not observed; this avoids presenting static metadata as execution state. The Core `UniverseDefinition` comment now distinguishes its lifecycle contract from the separate optional `RuntimeAccess` exchange contract. Initial Field derivation now reads the active model from the same coordinator that owns regime selection instead of repeating `SoftenedNBody` in the installer.

The runtime authority review found that `ecs_integration::schedule::prepare_and_publish_tick` owns cross-scale ordering, local clock mapping, parent procedure interpolation, detail-frame recentering, Field derivation, relation validation, and publication. Command edits stage some of the same relations and derived Fields through a separate preparation path. The current all-scale preflight and shared low-level accepted writer are sound boundaries to preserve; the next refactor should move preparation behind a POC transition owner and align the overlapping rules, without turning Bevy scheduling into the simulation model or adding a generic transaction layer. Pure relation interpolation, recentering, and validation have now moved from `ecs_integration` to `runtime::gravity_relations`; the schedule still coordinates them with ECS snapshots and candidate publication. The definition inventory is likewise inspection metadata rather than executable composition: install and coordinator code still choose mechanisms directly. These are implementation gaps, not evidence that the POC needs a registry.

The corrected invariant now reflects that cube placement and frustum intersection are in `CubeUniverseState` runtime code, with no authored cube Kernel. The locked workspace compile and whitespace diff check pass; no tests were added or run.

The first migration seam is now explicit. `PocContent.scale_domains` owns shared scale ancestry and spacetime mappings, while the optional `gravity_scales` buckets own the POC's gravity-specific Fields, Phenomena, Classifiers, Semantic States, and settings. A geometry-only scale can therefore be declared without fabricated gravity data. Cube scale domains now use the same `PocScaleDomain` values and retain the authored `10^s m` spatial mapping. The transitional POC observation path reports an empty snapshot for a declared scale with no gravity content, and All keeps the complete topology inventory while aggregating only authored gravity projections. This does not yet make cube content part of `PocUniverseDefinition`: cube scenarios still use `CubeUniverseDefinition`, `CubeUniverseState`, and a separate Bevy App. The remaining migration is to move typed geometry content, installation, observation, commands, and view servicing behind the single `PocUniverseState`/World boundary. Geometry relations must remain distinct from aggregate/detail gravity relations; common hosting does not make their meanings identical. This is the data-model and runtime blocker to the one-Universe migration, rather than a need for a second POC or new Core command variants.

#### One-Universe migration correction — 29 December 2026

The second-host path has now been removed. Cube presets construct a `PocUniverseDefinition` containing `PocContent.geometry: Option<CubeContent>`; their scale ancestry is owned by the shared `PocContent.scale_domains`, and the cube bucket validates its realizations and chart mappings against that topology. `PocScenario::runtime` now instantiates the same `PocUniverseState` type for gravity and geometry presets. Geometry resources and its view-service schedule install into that host's one Bevy `App`; geometry-only content installs no empty gravity transition resource or gravity Update schedule. Runtime observation, Field sampling, commands, reset, and step now cross one public runtime authority, while gravity aggregate/detail relations and geometry `PartOf`/`AttachedTo` relations retain separate meanings.

Logical Phenomenon ID allocation is owned by the shared POC runtime state and begins after all authored gravity procedures and geometry Phenomena. Geometry topology retains only realization allocation and mutable geometry relations/mappings. The content inventory is assembled by the authored Universe definition from the domain buckets that are present; the geometry-only inventory no longer claims gravity definitions. Unknown Field IDs now return an error rather than a vector of `None`, keeping “unknown Field” distinct from “known Field with no value at these addresses.” The runtime-workbench scale selector displays its snapshot-derived default scale rather than asserting scale 0.

The cleanup does not establish a general world-streaming contract: geometry expansion and eviction still use POC host methods around ECS resources, and no interactive viewport verification was performed in this pass. Locked compile checks passed for `usf-poc` and `usf-runtime-workbench-ui`; no tests were added or run.

## POC tick preparation boundary — 29 December 2026

Cross-scale tick preparation has moved from `ecs_integration::schedule` into `runtime::transition_tick::prepare`. The POC transition function receives the authored scale topology, clock mappings, transition state, and accepted per-scale snapshots as ordinary Rust data; it does not read or mutate a Bevy World. The ECS schedule remains the adapter that gathers one read snapshot and publishes the complete candidate set through the existing preflighted writer. This is a real separation of domain transition preparation from Bevy access, while preserving the prior tick order and publication authority. Command-driven edits still prepare related participants through their own path and remain an explicit consistency gap. The split compiles with the locked workspace; no tests were added or run.

## Mixed-content command and Field observation follow-up — 29 December 2026

Reviewing the single-host path exposed two seams that the first compile did not catch. First, geometry command dispatch was based on content IDs without checking whether geometry content was installed; a direct API request to create a Cube in a gravity-only Universe could reach geometry mutation code that assumes its runtime resources exist. Dispatch now requires the geometry bucket and recognizes commands by the installed Phenomenon, Semantic State, or Field instance where possible. Second, batched Box Field observation resolved the same ECS Field once per address. It now validates the complete batch, resolves the Field once, and samples each address from that borrowed accepted representation. The single-address Core runtime path already funnels into the batch path, so both calls now share identical address and Field-availability behavior. Mixed-content snapshots also used to report the gravity bounds while silently dropping geometry bounds; the merged extent now encloses both datasets in their shared selected scale chart, while All-scales observations intentionally leave cross-chart extent unset. This is a local POC dispatch/performance correction, not a new Core registry. Workspace compilation is the mechanical check; no tests were added or run.

## Canonical generation versus visible geometry — 29 December 2026

The audit found a deeper authority bug in the frustum-driven cube path: leaving the view called the same accepted removal path as deleting a Phenomenon. That removed generated Phenomena, their accepted SolidGeometry Semantic State, their Box Field procedures, relationships, and chart mappings. A camera move therefore changed the canonical POC Universe, and Box Field samples could change solely because the observer moved. The prior “eviction removes only residency” wording was false: it was describing the implementation's intent, not its actual ownership of data.

The POC now keeps generated geometry as canonical run-local world state once its domain-specific recipe materializes it. View demand still informs which new branches the cube recipe generates, but moving away only changes `presentation_visible`, which filters the rendered geometry projection. Phenomena and accepted Semantic State remain inspectable across the selected scale. It does not rewrite the Field or remove ECS entities. Explicit remove commands remain canonical state transitions with run-local suppression. Editing a parent may explicitly regenerate its descendants, but is rejected when a descendant has its own accepted edit. This draws the needed boundary between content generation, accepted world state, and presentation culling without claiming that the current generation budget is a reusable chunk persistence policy.

The cap now bounds all generated realizations in the current run rather than only currently visible/resident ones; leaving view does not free capacity. Generated state is still reset with the POC and is not persisted across reset or restart. This is a deliberate bounded proof tradeoff. The loader still scans generated content when demand changes, and whole-frame performance remains unmeasured. No tests were added or run; the locked workspace check, diff review, and interactive visual verification remain outstanding.

## Cube generation mechanism ownership correction — 29 December 2026

The audit found that `Cubes.scenario.rs` still owned executable `face_children` and frustum-intersection methods while `runtime/geometry/generation` invoked them as scenario helpers. The generation behavior is now an authored `CubeFaceGenerationKernel` in `usf-content/kernels/`, stored by the cube content bucket and invoked through the Core `Kernel` contract. The POC host still owns chart conversion, schedule budgeting, stable identity, materialization, and accepted ECS writes. The Kernel receives the demand already expressed in its parent chart and decides which of its child regions intersect it. Its definition is included only when the scenario composes the Kernel.

This is one real authored-mechanism path, not a general registration layer. Gravity's inventory still describes types while the POC integration selects its typed mechanisms. Also, the world-truth issue is not resolved by moving the rule: `BoxField` and accepted geometry Semantic State still contain only the branches that view servicing has materialized. An unvisited region is not yet a queryable procedural Field contribution, and the total generation cap makes materialization order observable. The next architectural requirement is chart-addressed, deterministic procedural Field access that can answer about recipe-defined regions without first creating ECS entities; only then can viewport frustum demand be limited to representation/materialization. This must preserve the owner's distinction between domain meaning (content) and Bevy scheduling/materialization (host), and should not be disguised as a generic loader or a cached sample grid.

The cube content module now lives at `usf-content/scenarios/Cubes.scenario.rs`, not under `universes/`. It defines a scenario's geometry bucket and generation recipe for the shared `PocUniverseDefinition`; it does not define or instantiate a second Universe. The old path was a misleading remnant of the removed `CubeUniverseDefinition` and is retained only in historical entries above.

## Mixed-content command and Field observation follow-up — 29 December 2026

Reviewing the single-host path exposed two seams that the first compile did not catch. First, geometry command dispatch was based on content IDs without checking whether geometry content was installed; a direct API request to create a Cube in a gravity-only Universe could reach geometry mutation code that assumes its runtime resources exist. Dispatch now requires the geometry bucket and recognizes commands by the installed Phenomenon, Semantic State, or Field instance where possible. Second, batched Box Field observation resolved the same ECS Field once per address. It now validates the complete batch, resolves the Field once, and samples each address from that borrowed accepted representation. The single-address Core runtime path already funnels into the batch path, so both calls now share identical address and Field-availability behavior. This is a local POC dispatch/performance correction, not a new Core registry. Workspace compilation is the mechanical check; no tests were added or run.

## Deeper boundary and Field-chart correction — 29 December 2026

The Cube scenario file still built a complete `PocUniverseDefinition` itself, so the content bucket both depended on the Universe composition and was itself embedded by that composition. Composition now happens in the POC scenario catalog; `Cubes.scenario.rs` returns its authored scale domains and geometry bucket without constructing the Universe. A related inventory bug allowed depth-zero content to retain a generation Kernel that could never run while still advertising it as part of the composed definitions. Validation now rejects that contradictory configuration; recursive content still requires a Kernel.

The wider Field audit confirmed that `sample_field(field, scale, coordinates)` lost local chart identity. A scale and three numbers are not a complete address when multiple realizations have independent local charts. Core runtime sampling now carries an optional realization identity. The Box Field's typed address and procedures both identify their realization; sampling requires the chart to be currently realized at the requested scale and evaluates only that chart's procedures. The runtime workbench chooses a chart from the active view/selection or the scale's root and bounds generated sample positions to that chart.

The ownership pass then removed the remaining direct Cube-scenario ↔ POC-Universe dependency: shared scale identity/domain/time mapping now lives in `ScaleDomain.poc.rs`; chart region and geometry relation data live in `CubeRelations.geometry.rs`; Cube content is mounted under the geometry content module; and the scenario catalog alone assembles that bucket into `PocUniverseDefinition`. The 350-line POC composition-validation block now has its own file instead of being interleaved with composition accessors and inventory. This is a real reduction in mixed responsibility, not a claim that the POC authoring boundary is finished: Cube generation validation is still substantial, and gravity validation still hard-codes its present domain model.

This corrects same-scale address ambiguity. It does **not** solve canonical procedural truth: a recursive recipe branch that has not materialized into the POC ECS still cannot be queried as a Field procedure or observed as accepted SolidGeometry Semantic State. View order and the run-wide generation cap therefore still affect which procedural facts are available. The next deep step is a content-owned, deterministic query over an explicit chart/path address that can answer from the Cube recipe without first materializing ECS entities; only representation and interaction should be view-demand bounded. No tests were added or run. Scoped formatting, workspace compilation, and whitespace review are the mechanical checks for this slice.

## Chart ownership and cube-content boundary — 29 December 2026

The audit's chart/realization distinction is now carried through the observation and rendering contract. A `SpatialChartId` identifies coordinates even when no Phenomenon is realized there. Core chart snapshots now carry optional chart-local bounds; POC `CubeChartDefinition` owns finite bounds for its charts; runtime Field addresses, frustum anchors, and scale mappings refer to charts. The workbench's chart framing no longer uses the current mesh bounds, and the surface compositor builds empty intermediate chart groups from a geometry's full mapping path. Removing a realization therefore does not remove its separately authored chart or parent mapping.

At this checkpoint, the POC's spatial-region validity and containment rules were authored once on `ScaleRegion` and reused by cube validation, the face-generation Kernel, and geometry editing. The large `CubeContent::validate` implementation moved from the scenario factory to `usf-content/geometry/CubeContent.validation.rs`. This intermediate path was superseded on 30 December: the reusable content types and validation now live in `usf-content/Geometry.content.rs`, while `Cubes.scenario.rs` constructs the preset.

This closes chart-local framing and pass-through topology ambiguity, but not the largest outstanding truth problem: recursive Field procedures and accepted SolidGeometry Semantic State for unvisited paths still do not exist until the view-driven host materializes them. Chart identity alone cannot make the full Field queryable. The next architectural question remains how a content-authored recursive procedure/path can be addressed and evaluated without creating every ECS realization; the workbench frustum should select presentation and work demand, not decide what the Field's procedural definition contains. Generation also remains host-coordinated after Bevy schedule task selection, and full interactive All-scales frame cost remains unmeasured.

Verification for this checkpoint: workspace `cargo check --locked --workspace --offline` succeeds. No tests were added or run. The native workbench was not launched, so nested rendering and interaction still need visual review.


## Typed Field procedure access and state ownership — 29 December 2026

The Core `Field` contract now returns a borrow of an associated typed `Procedures` representation. Address sampling and procedure access remain peer operations. Core no longer assumes procedure access means iterating a finite collection; content can expose a composite expression or recursive procedural representation while retaining its concrete type. The current POC Fields still use `Vec<Procedure>`, so this contract change opens the right implementation surface but does not yet make the recursive Cube Field truth queryable. The workbench's generic sample exchange also still addresses a realized `SpatialChartId`, not a content-defined path through unmaterialized charts.

The cube runtime no longer stores canonical generation identity/history and observer-specific service data in one `CubeStreamingState`. `CubeGenerationState` owns accepted generated ancestry/path identity, suppression, edits, and expandable canonical facts. `CubePresentationState` owns visible-set projection, pending view servicing, no-op cache key, and its scheduling cursor. This makes the ownership split real in the ECS resources; it does not yet change the fact that view-informed content Kernel execution materializes previously absent geometry Field procedures and Semantic State. That remains an active authority/world-truth gap in §2/§3/§9.

Verification for this slice: `cargo check --locked --workspace --offline` succeeds. No tests were added or run. The native workbench was not launched.


## Gravity relation and procedure-access naming — 29 December 2026

The scale-crossing aggregate/detail relation is now named `PocGravityScaleRelation` and lives in `usf-content/relations/GravityScaleRelation.relation.rs`. `PocContent.gravity_scale_relations` and the POC runtime integration name the actual relationship domain. This is not a general Scale relation mechanism; geometry continues to use its distinct `PartOf`, `AttachedTo`, and spatial-chart mapping types. The Universe content module composes the gravity relation instead of defining its coordinate math inline.

`GravityKernel` now requires the Mass Field's typed `Procedures` representation to implement the Mass-domain `MassProcedureAccess` contract. The current implementation is a Vec visitor, but the Kernel no longer names `Vec<MassFieldProcedure>` as its input storage. This is only a seam for alternative Mass Field representations; it does not yet provide recursive query-by-chart/path or change the current POC's finite materialized Box Field truth.

Workspace compilation passes after these boundary changes. No tests were added or run.

## Gravity domain contract ownership — 29 December 2026

The focused `Gravity.field.rs` implementation previously imported its error type from `Gravity.kernel.rs`; N-body evolution, scale-coupling gravity, orbital evolution, scenario data, and the POC transition also reached shared settings/errors through that Kernel module. The dependency direction made one executable Kernel the accidental owner of the gravity domain's shared contract. `GravityError` and `GravitySettings` now live in `usf-content/Gravity.model.rs`. `ScaleGravityKernel` owns its external-source acceleration helper, its only caller. The Field-derivation Kernel retains the mass-procedure-to-Gravity-Field operation and convenience adapters used by N-body and orbital mechanisms. This is a POC content boundary correction, not a Core model or a claim that the remaining Kernel adapters are ideally owned.

The geometry runtime's generation responsibilities are also now visible as separate POC implementation modules: canonical generation state, view-service state, task selection, one-pass ECS indexing, child planning/materialization, chart-demand transforms, and visibility projection. They share the same one-Universe host and schedule. This module split does not cure the larger authority issue: view-informed generation still determines which recursive Field and Semantic-State procedures become accepted. Recipe-addressed truth remains open as recorded above.

Verification for this slice: locked offline workspace `cargo check` passes after the module split and gravity contract move. `git diff --check` passes. No tests were added or run; the workbench was not launched.

## Checklist claim correction — LOD presentation versus world generation — 29 December 2026

Auditing `docs/usf-todo.md` against the generation path found that its checked LOD item said view-dependent detail demand never changes accepted state or generation. That was too broad: the aperture thresholds choose presentation scale, but the same published view demand separately enters `service_generation_view`, runs `CubeFaceGenerationKernel`, and may publish new ECS Phenomena, Semantic State, Box Field procedures, and relations. The checklist now distinguishes those paths and points to the still-open recipe-truth item. This is a documentation correction backed by current source; it does not resolve the authority issue.

## Content recipe versus view-demand filtering — 29 December 2026

`CubeFaceGenerationKernel::evaluate` no longer accepts a frustum and no longer returns a view-pruned recipe. For a valid parent realization and adjacent scale ratio it returns the complete six-face candidate set. The same content unit exposes `children_for_demand`, which applies the domain's geometric intersection rule to that set after the POC host maps the view demand into the parent's local chart. This keeps the geometry rule in content while making recipe evaluation independent of one camera request.

This is a narrower boundary than canonical procedural Field truth: the per-scale `BoxField` still stores only materialized procedures, recursive descendants still require further expansion, and view servicing still decides which accepted ECS participants are created. The checklist's recipe-addressed query requirement remains open. This step only makes the authored next-generation candidates available without view history.

Verification: locked offline workspace `cargo check` succeeds. No tests were added or run.

## Typed gravity Kernel composition — 29 December 2026

The checklist exposed that gravity content did not actually own its executable Kernels: `PocGravityScaleContent` carried Fields, Phenomena, settings, Classifiers, and initial Semantic State, while the engine and coordinator constructed gravity mechanisms by concrete Rust type and the definition inventory independently described them. A typed `PocGravityKernels` group now belongs to each authored gravity scale. Initial Field construction, accepted transition Field derivation, related-scale environment preparation, N-body/Kepler candidate evolution, and the N-body trajectory-preview shortcut all route through those composed instances. N-body and Kepler Kernels receive the composed Gravity Field Kernel for their indexed or spectator Field paths; the small N-body path stays fused and uses the same content law to avoid rebuilding a Field per target. This keeps the composition explicit without a heterogeneous registry or dynamic dispatch.

This does not make the inventory an execution trace. The coordinator still selects an applicable evolution regime from accepted classification and source-set evidence. The POC snapshot now reports the active evolution Kernel's definition ID as mechanism state, separately from the available Kernel definitions in the inventory. This closes that narrow inspection gap without adding a Core contract. It does not resolve the larger view-dependent geometry truth gap: unmaterialized cube recipe branches still have no queryable Box Field procedures or accepted geometry Semantic State.

Verification for this slice: locked offline workspace `cargo check` succeeds after adding the typed composition. No tests were added or run. The native workbench was not launched.

## Recursive Field truth requires an address model — 29 December 2026

The remaining Box Field gap is not solved by replacing `Vec<BoxProcedure>` with a lazy container. The Core erased sampling exchange currently carries `FieldSampleContext { chart: Option<SpatialChartId> }`. `SpatialChartId` is an opaque `u64` identity. POC `BoxAddress` still requires one such chart ID, and generated chart IDs are entered into runtime topology only when their realization is published. POC now defines a `CubeRecipePath` value for root-procedure-plus-face-key identity, but no Field request accepts that path and no Box Field resolves it into chart-local procedures. Thus an unmaterialized branch has a content identity but still no address the Field API can resolve.

The recipe itself is now independent of one frustum for a single generation step, but the recursive address path and the Field's typed `Procedures` value remain disconnected. An actual solution must preserve three distinct things: stable content path identity (which can exist before realization), spatial chart identity (where coordinates are interpreted), and runtime residency (whether ECS participants are currently materialized). It must also decide how the erased Core sampling exchange can carry a content-defined nested address without teaching Core about Cube faces. These are contract choices; simply caching more IDs or increasing generation depth does not establish recipe-defined Field truth. No contract was added in this audit slice.

## Box procedure identity and Phenomenon materialization — 29 December 2026

The Box Field's analytical procedure previously carried a `PhenomenonId`, even though the same authored realization separately declared its Phenomenon. That made Field geometry look intrinsically owned by a Phenomenon and forced view-generated procedures to allocate a Phenomenon identity before the classification/materialization boundary. `BoxProcedure` now contains only its procedure identity, chart, and geometry. `CubeRealizationDefinition` and runtime `CubeRealization` retain the explicit mapping from a procedure-backed realization to its Phenomenon; `BoxClassifier` classifies the procedure's geometry, and the realization composition binds that result to the authored Phenomenon after classification.

This is a concrete POC boundary improvement, not a universal resolution of the Field → Semantic State → Phenomenon relationship. The POC still accepts a geometry Semantic State only as part of realization preparation, and recursive unmaterialized cube procedures are still absent from the installed Box Field. The larger truth/address issue above remains open. Verification for this slice: locked offline workspace `cargo check` passes; no tests were added or run.

## Classification produces Semantic State before Phenomenon association — 29 December 2026

The Box Classifier previously returned plain `SolidGeometry`; only the realization helper subsequently wrapped the value in `SemanticState<SolidGeometry, PhenomenonId>`. That made classification data look like Semantic State only after a Phenomenon already existed. The classifier now returns `SolidGeometryState`, whose subject is the stable Box Field procedure identity. The Core runtime snapshot can represent `FieldProcedure { field_id, procedure_id }` as a semantic subject. A `CubeRealization` separately joins this accepted state to a logical Phenomenon, and workbench selection follows that explicit realization link.

The ECS still installs the currently authored geometry procedures and their accepted states together, and generated procedures still become states only when view-demand materializes their realization. This change clarifies the ontology of each state and the subject contract; it does not yet make unmaterialized recursive classifications persistent/queryable. The checklist's recipe-addressed Field truth requirement remains the larger open item. Workspace compilation passes; no tests were added or run.

## Stable recursive cube recipe identity — 29 December 2026

Generated descendants previously stored an immediate edge `(parent realization, parent scale, face key)`, and their Phenomenon, realization, and chart IDs were derived from the parent's current realization ID. That was enough to detect and retain issued identities, but it made the content path dependent on runtime realization ancestry and offered no complete path value to a Field address.

The POC now defines `CubeRecipePath` as a root Box procedure identity, local Scale, and ordered face-key sequence. A child path can be composed before it has an ECS entity. Generated Phenomenon/realization/chart IDs are derived from the complete path with separate domains, not from an immediate parent ECS ID. Historical path maps remain separate from active generated-parent relationships because removals and regeneration have different lifecycle semantics.

This establishes content identity only. `BoxAddress` and the Core erased Field sampling exchange still accept chart identity, and `BoxField` remains a finite set of materialized procedures. The next architectural decision is how the POC Field resolves a `CubeRecipePath` into its authored procedural geometry, and whether that typed address needs any generic transport in Core. Locked offline workspace `cargo check` passes; no tests were added or run.

## Geometry Classifier is part of authored CubeContent — 29 December 2026

The Box Classifier was declared in `CubeContent::inventory()` and invoked by a free runtime helper, but the `CubeContent` value did not own a classifier instance. This was the same “inventory says it exists; runtime silently constructs it” split already found in gravity composition. `CubeContent` now contains `BoxClassifier`; inventory asks that instance for its definition, and initial installation, edits, and generated realization materialization pass the composed classifier into the classification path.

`BoxClassifier` is presently a stateless, copyable type. This corrects composition/inventory drift for the actual POC but does not establish how a stateful Classifier's working memory is retained and atomically published with its classification result. That remains an explicit open requirement in the checklist. Workspace compilation passes; no tests were added or run.

## ScaleGravityKernel availability belongs to scale content — 29 December 2026

`PocGravityKernels` previously required `ScaleGravityKernel` at every gravity scale by default, while definition inventory listed it only when the Universe authored a cross-scale gravity relation. The executable composition and its inspection view therefore disagreed for ordinary single-scale scenarios. The Kernel is now optional in each scale's typed group. A gravity relation is rejected during content validation unless its detail scale composes this Kernel; inventory includes the definition when at least one composed scale contains it. `NestedEarthMoon` authors it on the detail scale that consumes parent procedures. This is still a POC-specific composition rule, not a Core relation contract. Locked offline workspace compilation passes; no tests were added or run.

Initial gravity validation also constructed `GravityKernel` directly even though the same scale had an authored `PocGravityKernels::derive_field` instance. Validation now evaluates the composed instance. Otherwise a configurable/stateful Kernel could validate one law and install another. Together these changes make per-scale Kernel presence and use agree across validation, runtime, and inventory. Current Kernel values are stateless, so this closes a real composition boundary without claiming that stateful Kernel memory is solved.

## Observation does not implicitly process view demand — 29 December 2026

`WorkbenchSession::observe()` previously called `RuntimeAccess::service_view()` before producing or returning its cached snapshot. In the cube POC, servicing demand can materialize and publish new Phenomena, Semantic State, Field procedures, relations, and chart mappings. The method named “observe” therefore had a hidden state-transition side effect. The workbench frame now calls `service_view_demand()` explicitly before `observe()`, while `observe()` only projects/caches accepted state. This clarifies when the workbench supplies demand and when it reads the result; it does not settle whether view demand should decide which accepted world facts get materialized. That larger recipe-truth and authority question remains open in the checklist. Workspace compile and diff checks pass; no tests were added or run.

## The Bevy generation schedule currently owns only task selection — 29 December 2026

The geometry streaming path spans seven modules (`generation/`: 1,193 lines at this checkpoint). `CubeGenerationSchedule` is a single Bevy exclusive system that selects a bounded set of parent IDs from `CubeGenerationState.expandable` and writes `StreamScheduleOutput`. `service_generation_view` then removes those temporary resources, builds `CubeViewIndex` by walking the World and Field procedures, transforms demand into each parent chart, runs `CubeFaceGenerationKernel`, checks identities and capacity, and calls the realization/publisher path outside the schedule. That path writes ECS Phenomena and Field state, chart mappings, semantic states, and generated ancestry. Bevy is the storage/scheduling substrate, but the schedule does not currently own the domain generation transition. The exact seam is captured in the unchecked “Bevy-owned generation boundary” TODO; avoid moving code into systems mechanically if the clearer solution is to remove this selector schedule.

## H³ experiment is not composed into the POC Universe — 29 December 2026

`HyperbolicPairExperiment` is a public, standalone state machine with its own bodies, H³ Gravity Field, Kernel calls, and clock values. It is not in `PocScenario::ALL`, does not implement `RuntimeAccess`, and does not use `PocUniverseDefinition` or the Bevy host. Its H³ math/Field/Kernel code may still be valuable as a focused geometric proof, but the experiment is not currently evidence that arbitrary geometry participates in the single POC Universe architecture. The checklist now distinguishes preserving a research spike from claiming it is an integrated POC scenario; no code was removed or moved during this audit.

## The POC Kernel group had two stored owners — 29 December 2026

`PocTransitionState` and its `OrbitalCoordinator` both stored a copy of the same scale's `PocGravityKernels`. The transition wrapper now obtains the group from the coordinator instead of retaining a duplicate. This removes one concrete ownership split, but it does not make stateful Kernel execution coherent: the current Kernel implementations are stateless unit structs, and Field/evolution helpers still accept Kernel values by copy, so mutations to a future stateful Kernel could be discarded. The Core Kernel trait explicitly allows mutable retained state; the POC must stage one candidate Kernel state and publish it with the rest of the accepted transition before that capability is treated as supported. No tests were added or run.

There is a useful contrast with Classifiers: `OrbitalCoordinator::prepare_step` clones the current coordinator, the stateful `OrbitalClassifier` advances in that candidate, and `PreparedPocTransition` carries it through publication preflight. The `MassClassifier` candidate is carried separately in the same prepared value. `publish_dependent_state` calls `PocTransitionState::accept` only after participant/Field destinations pass preflight. This is evidence that one POC classifier's working memory is published atomically with its classification/physical result; it is not yet a general multi-classifier or Core lifecycle contract.

## Scale labels and coordinate-unit mappings contradict each other — audit finding, 29 December 2026

The accepted POC convention says label `s` means one local spatial unit is `10^s` metres. `Cubes.scenario.rs` follows that convention by using metres as canonical length and setting `spatial_unit` to `10^label`. `NestedEarthMoon.scenario.rs` instead labels its AU parent `S1` and km child `S0`, while the parent's canonical unit is AU and the child's `spatial_unit` is the km-to-AU conversion. `ScaleSpacetime` is therefore currently a local-to-canonical coordinate conversion, not necessarily a metres-per-local-unit value, and `PocScale` itself is only an integer label. POC validation checks finiteness and positivity, not correspondence between label, unit name, and physical magnitude. The Scales observation can consequently present the label-derived `10^s m` for geometry while gravity reports authored AU/km units for the same scale identity.

This is not just a display inconsistency: the code currently uses “Scale” for both magnitude convention and hierarchy/domain identity, while the actual coordinate chart may use an arbitrary unit and conversion. Before generalizing cross-scale dimensional state, the POC needs one unambiguous contract: either preserve the approved `10^s m` meaning and represent AU/km as explicit unit factors within that scale, or treat scale identity/order independently from physical unit magnitude and revise the approved convention and observation accordingly. No implementation choice is made by this audit note.

## Orbital regime selection is still hardcoded outside authored content — audit finding, 29 December 2026

`PocGravityKernels` composes the available N-body and Kepler Kernel instances from `PocContent`, but `src/orbit/model_selection.rs` decides that only `SoftenedNBody` and `KeplerTwoBody` exist, that Kepler is applicable only to exactly two positive-mass sources, and when entry/exit happens. `OrbitalCoordinator::is_coherent_with` separately hardcodes that `EllipticPair` must mean Kepler and `GravitationalTrajectory` must mean N-body. Thus the algorithms are content-authored, but the semantic binding and domain applicability policy are in POC runtime code. A new Kernel type can be composed and listed without being selectable; adding a new regime requires edits under `src/orbit/`.

This is a genuine engine/content boundary question, not proof that the selector should simply move. The engine needs generic candidate staging, validation, and publication; the POC content needs to be able to describe when a domain-specific mechanism can advance accepted state. The current two-mode enum and semantic-state equivalence rule encode orbit assumptions in the host-side coordinator, so the checklist now marks that seam for review before further regime expansion.

## Spherical Field backend scope is mixed with authored procedure code — audit finding, 29 December 2026

`usf-content/fields/SphericalMassProcedures.field.rs` is a 616-line module containing `SphericalMassIndex`, direct-source storage, a sphere-aware octree, density broad-phase queries, direct pair acceleration, and Barnes–Hut gravity evaluation. Both `MassField` and `GravitationalField` own an index built from their procedure lists. The direct-source branch is selected at 64 or fewer sources; the built-in Solar System starts with 36, while the public create-Phenomenon command can cross the threshold and reach the tree path. Therefore the tree is not unreachable, but current startup benchmarks do not measure it and the code is specialized to uniform spherical mass rather than a general spatial index for Spacetime Engine use.

This implementation combines three responsibilities under one Field-adjacent module: the typed sphere procedure contract, a POC-specific acceleration structure, and gravity/density query algorithms. That may be a coherent optimized backend for this exact domain, but its file path and “Field procedures” name imply a more general authored Field abstraction than the code provides. Preserve the current algorithm only with a stated source-count workload and approximation/error budget; decide later whether shared geometric indexing belongs in a broader spacetime tools layer, while keeping sphere and gravity laws with their content. No algorithm was moved or deleted during this read-only audit.

## General POC scale ancestry accepts reversed or skipped magnitude labels — audit finding, 29 December 2026

`PocUniverseDefinition` validation rejects missing parents, self-parenting, and cycles, but does not check the parent label against the child label or require that intermediate labels be present. That is weaker than the owner-approved ordering where larger `s` denotes coarser scale. `CubeContent::validate` adds its own stricter rule for recursive cube generation: every adjacent label exists and each child points to `label + 1`. Consequently, an invalid/reversed scale graph can pass general POC validation and be rejected only when a specific geometry bucket happens to impose stronger semantics. The scale-domain contract itself needs to establish the allowed ancestry direction and whether a hierarchy edge may skip labels; content-specific adjacency can then be an additional requirement, not the first place ordering is enforced.

## Mass Field procedure currently mixes spatial contribution and kinematics — audit finding, 29 December 2026

`MassContribution` contains stable identity, position, velocity, radius, and average density. The Mass Field's density sampler and the Gravity Field's spatial index use position/radius/density; the velocity field is consumed by `ScaleGravityKernel` to map parent sources between canonical-time samples. The same struct is therefore both the instantaneous spherical Field contribution and the moving source state needed by one cross-scale interaction. Because `Field::Address` is only `Vec3`, neither Field sampling operation takes a time or evaluates a worldline; temporal interpolation is performed by separate scale-gravity code over copied procedure records.

This may be a suitable compact POC contract if explicitly treated as a time-bearing procedural source. It may instead be an accidental coupling that makes Fields carry Phenomenon kinematics. The content should decide what a procedural Field contribution means across time before this record is generalized or split. Removing `velocity` without redesigning scale interpolation would break real behavior, so the review records the seam rather than changing the code.

## Classifier Field dependencies are descriptive metadata, not an execution binding — audit finding, 29 December 2026

`MassClassifier::definition()` declares the Mass Field ID, but the actual classifier is `Classifier<MassContribution>` and receives neither a Field identity nor a borrow of a Field. Initial validation invokes it on authored procedures directly. During accepted runtime transitions, `classify_body` reconstructs a `MassContribution` from candidate `PointMassBody` state and invokes the classifier before the next Mass Field is built. This is sensible for classifying a proposed procedure candidate, but it does not prove that the declared `INPUT_FIELD_IDS` are enforced dependencies; another Field with the same procedure type could be passed, or metadata could drift without changing compilation.

The general mechanism boundary must distinguish a candidate contribution from a read of accepted Field state. Keep the current direct typed input if that is the intended contract, but avoid presenting `input_field_ids` as an executable dependency until content composition or the type system connects the two. This is a POC integration gap; the Core Classifier trait is deliberately typed over its input and does not promise Field lookup.

## Mass Field procedure identity is coupled to a Phenomenon — audit finding, 29 December 2026

The Mass Field's `MassContribution.identity` is a `PhenomenonId`; the `MassClassifier` copies it into `SemanticState<SphericalMass, PhenomenonId>`, and `PointMass::manifestation` materializes the matching Phenomenon with that ID. A Field-only initial procedure must therefore already carry the identity of the Phenomenon it is expected to become. The geometry path now makes a different choice: `BoxProcedure` has an independent string identity, `SolidGeometry` Semantic State is about that Field procedure, and `CubeRealization` provides the separate relation to a logical Phenomenon. Both could be legitimate domain contracts, but the difference has architectural consequences for emergence, unmaterialized semantic state, and multiple manifestations.

This path difference means the POC currently demonstrates both “Semantic State before Phenomenon identity is associated” (geometry) and “Phenomenon identity is assigned to the Field procedure before classification” (mass). The user’s object-model intent needs to decide whether these are genuinely distinct content choices or inconsistent prototypes. No ID or relation type was changed during this audit.

## Core lifecycle contract and runtime exchange surface need separate boundary review — audit finding, 29 December 2026

The current `usf-core/src/runtime.rs` is a 538-line, backend-neutral exchange surface containing `RuntimeAccess`, observation contexts/snapshots, Field sampling, view demand, mutation commands, and inspectable value DTOs. This matches the earlier owner decision to remove the standalone `usf-runtime-api` crate and let the runtime workbench depend only on Core contracts. It is not the same kind of contract as Core `UniverseDefinition` / `UniverseState` lifecycle or typed `Field` / `Kernel` / `Classifier` contracts, and it includes an explicitly view-oriented request (`ViewDemand`) plus app-facing commands.

The proposed changeset asks for fundamental simulation contracts to be separated from composition, inspection, serialization, and workbench integration contracts. These statements can coexist if Core has a clearly separated optional runtime exchange module, but “the app only depends on Core” does not by itself prove the exchange DTOs are foundational USF concepts. Earlier branch history also contains a different placement of `RuntimeAccess` in `usf-bevy-host`, so the living map must follow current source while preserving the owner’s prior decision as evidence. Revisit this boundary before adding generic reflection/serialization or expanding the command surface; no move was made during this audit.

## Runtime command vocabulary does not advertise per-content capability — audit finding, 29 December 2026

Core `RuntimeCommand` contains broad variants for Field value writes, representation replacement, and sequence-item duplication. The POC explicitly rejects these for its current Mass/Gravity and Cube content; it accepts only a subset of property edits, create/remove operations, Field-procedure removal, and an orbital-elements Semantic State edit. `DefinitionInventory` describes types/properties but does not state which command kinds the composed Universe supports. The POC therefore has content-specific rejection logic, while a generic workbench has no capability declaration from which to decide whether to offer an operation.

This can be a valid shared request vocabulary if unsupported requests are expected to fail, but it does not by itself provide a usable editor contract. The unresolved choice is whether command support belongs in content-authored descriptors, a typed capability exchange, or remains a UI-level best-effort request. Whichever choice is made, the API should distinguish “request can be expressed” from “this composed content supports the action”; otherwise reusable UI either hardcodes POC rules or exposes controls that always error.

## Core Universe lifecycle is not participant lifecycle — audit finding, 29 December 2026

Core `UniverseDefinition::instantiate` and `UniverseState::{step, reset}` define the outer lifecycle of one Universe instance. Core identity/value wrappers and `Field::sample` do not define lifecycle transitions for Field procedures, Semantic State, Phenomena, relationships, or mechanism working memory. Those create/revise/invalidate/remove rules are currently authored and enforced by POC transition code. Describing this as a generic “Core lifecycle” blurs the outer application boundary with the unresolved object-model authority contract. The invariant document and checklist now name the distinction explicitly; no Core API was changed.

## Geometry realization uses a scale-label ratio instead of the authored unit map — audit finding, 29 December 2026

`CubeRealization::plan_children` computes child-local extent as `10^(child label - parent label)`. `ScaleSpacetime` separately accepts any finite positive `spatial_unit`, and `CubeContent::validate` checks adjacent scale ancestry without checking that the spatial-unit ratio matches the label-derived ratio. The current Cubes scenario authors matching powers of ten, so its placement works; a valid `PocContent` with another unit map can pass validation and produce incorrect child geometry. This is a more concrete instance of the scale-label/unit contradiction above: recursive geometry currently treats the label as the conversion authority while the rest of the POC exposes an authored mapping. Decide which conversion is authoritative, then validate or consume that same mapping in generation.

## Geometry installation is not part of the gravity preflight boundary — audit finding, 29 December 2026

Gravity installation prepares classifications and Field instances before its ECS writes. `PocUniverseState::create_runtime` then calls geometry `host_install::install`, which registers resources, spawns logical Phenomena, and loops through realizations to classify, spawn, and build Box Fields. The current Box Classifier is infallible and the partially constructed `App` is local and never returned if creation fails, so this is not currently an externally observable partial Universe. It is nevertheless false to describe the entire multi-domain installation as prepare-all-then-publish; a future fallible or stateful geometry classifier/backend would expose that boundary. The invariant and checklist now state the narrower fact and track whether installation should become atomic across content buckets.

## Public UniverseComposition installation omits authored geometry — audit finding, 29 December 2026

**Superseded by the 30 December composition-install correction.** The current `UniverseComposition::install` path in `ecs_integration::install` installs the geometry bucket through `cube_runtime::host_install::install` as well as gravity content; `PocUniverseState::create_runtime` no longer needs a second geometry installation path. The historical finding below records the prior source state only.

`PocUniverseDefinition` implements `usf_ecs::semantic::UniverseComposition`, whose documented contract is to install the composition's initial state into one World. Its implementation delegates to `ecs_integration::install`, which prepares/publishes gravity and inserts only a seed when no gravity scales exist. The complete `PocUniverseState::create_runtime` constructor then separately calls `geometry_runtime::host_install::install`. Consequently direct use of the public composition contract on geometry-only content silently omits the authored geometry. The complete UI/POC path works because its private constructor knows this extra step, but the public contract is weaker than its name/documentation and is not the complete Universe installation boundary. This is more than the atomicity question: callers can observe different initial Worlds depending on entry point. The checklist now tracks aligning the contract or narrowing its promise; no code change was made.

## Workbench demand can request accepted content materialization — audit finding, 29 December 2026

**Superseded by the 30 December one-cube view-residency refactor.** Current
cube view service changes only `CubeSurfaceResidency`; it does not publish
canonical Phenomena, Semantic States, Field procedures, relations, or mappings.
The finding below records the prior recursive-generation implementation.

The workbench does not author definitions or advance the fixed physics tick from view servicing, and `observe()` itself is read-only. But `service_view_demand()` calls the POC's geometry service, which can publish new Phenomena, Semantic State, Box Field procedures, relations, and mappings. Saying simply that the workbench does not “author or advance simulation state” obscures this important distinction: the UI supplies demand, while the POC owns the rule and accepted transition. The invariant now says so directly. This still leaves the larger question of whether view-dependent demand should cause accepted world materialization at all.

## The POC content composition is typed but closed over current domains — audit finding, 29 December 2026

`PocContent` is a readable typed struct, but its domain-bearing fields are specifically `gravity_scales` and `geometry: Option<CubeContent>`. `POC.validation.rs` knows how to validate both; `PocUniverseState::create_runtime` separately installs geometry and conditionally registers gravity schedules; runtime observation and commands also branch on these domain types. Thus `usf-content/` provides focused authoring files, but it is not yet a set of independently integrable content units: a new field/phenomenon/kernel domain requires changes to central POC composition and engine paths. This may be a deliberate limit for the POC, and a typed closed struct is simpler than a heterogeneous registry. It should not be mistaken for the final authoring promise that content can grow by composing modules without continually teaching the engine each domain. The checklist now asks whether the composition should remain closed or gain a typed integration seam; no generic plugin mechanism is proposed absent a concrete contract.

## POC domain relations are resource records rather than ECS relationships — audit finding, 29 December 2026

`PocGravityScaleRelation` is carried in the `PocScaleComposition` resource, and cube phenomenon/chart links live in `CubeRuntimeTopology`; both are POC-owned vectors of ID-based records. `usf_ecs` already exposes typed `Relationship` components with reverse-link maintenance and entity-lifecycle hooks, but these paths do not use them. That may be justified because POC relations include scale/chart mappings, refer to logical identities before a manifestation exists, and need atomic cross-layer validation. The hidden cost is that ECS cannot query the links directly and deleting an entity does not by itself maintain these records; POC removal and relation validation must stay coordinated manually. The checklist now distinguishes links between live ECS entities from richer domain relation records and asks how the two representations should remain coherent. No conversion was made.

## The scheduled gravity path requires orbital Semantic State — audit finding, 29 December 2026

The POC authors separate `NBodyGravityKernel`, `KeplerPairEvolutionKernel`, and `GravityKernel`, but the runtime transition is not independently gravity-shaped. `PocGravityScaleContent` requires `PocSemanticStates::orbital`; `PocTransitionState` always constructs and owns `OrbitalCoordinator`; and `transition_tick::prepare` requires an orbital Semantic State for every scale before candidate evolution. Thus even the N-body path cannot be composed as gravity evolution without the orbital state/coordinator. This makes orbit a mandatory POC runtime mechanism despite the user's direction that orbital classification is domain content and not foundational USF machinery. The checklist now treats this as a central mechanism-composition issue: preserve a coherent accepted transition while making classifiers/classification optional or composable, instead of merely moving `model_selection.rs` into a content folder. No code change was made.

## Runtime observation unconditionally builds trajectory products — audit finding, 29 December 2026

Every gravity `UniverseSnapshot` calls `trajectory_observation::snapshots`. That function rebuilds the stored-history path projection (up to 512 frames), advances a private 64-step prediction, and, for an accepted elliptic pair, computes 97 ideal-orbit sample times (96 segments plus the endpoint). The UI provider later filters `snapshot.trajectories` according to whether the trajectory provider is requested; that choice is not passed into POC observation. `ScaleSelection::All` calls the complete per-scale snapshot path for every declared scale, including trajectory generation wherever gravity content exists. `WorkbenchSession` caches snapshots when both state revision and its narrower observation projection are unchanged, so this is not necessarily repeated on every repaint; it is still mandatory on every invalidation even if the user disabled all trajectory visualizations. This gives a concrete explanation for avoidable cost in an “all-scales, no visualization” state and reveals a contract mismatch: heavyweight diagnostic/visual products are embedded in the base state observation. The checklist treats demand-driven optional observation as distinct from caching and keeps the UI downstream of the content-owned trajectory algorithm.

## Frustum service and the realization cap make accepted generation view-order-sensitive — audit finding, 29 December 2026

**Superseded by the 30 December one-cube view-residency refactor.** The
current service has no recursive recipe evaluation, generation cap, or
accepted generated membership. The finding below applies to the removed
recursive-generation path and is retained as historical evidence.

Generated IDs are deterministic from the root recipe path, seed, child face sequence, and scale. However, the POC evaluates/materializes children only for demand-selected parent tasks, then admits them under one global `max_generated_realizations` budget in `expand_generation_task`. `service_view` schedules a preferred branch for the current anchor and continues with a round-robin cursor; `PlannedChild` lists are filtered by the current frustum before ECS publication. The accepted additions include Phenomena, Semantic State, Box Field procedures, relations, and chart mappings, and the cap limits which additions enter the live World. Thus the same authored recipe and cap can yield different accepted membership after different view-service histories, despite stable IDs. If this state is meant to be graphics residency, residency is currently conflated with accepted domain state. If it is meant to be domain world generation, camera order is currently an input to which Universe is generated. The required next boundary is logical/queryable recipe truth versus temporary realized representation; this is more fundamental than making the cap larger or the task order fairer.

## Runtime observation clones Field backends to project metadata and procedures — audit finding, 29 December 2026

**Superseded by the borrowed-inspection correction recorded in `docs/usf-todo.md` §0.** Current `ecs_integration::with_field` passes `FieldRepresentation::representation()` by shared reference to the POC projection closures; `field_snapshots` and `field_contribution_snapshots` use that path. The current observation path does not require `R: Clone` or clone a `SphericalMassIndex`. The finding below records the earlier source state only; it is not a current cleanup item.

`ecs_integration::field_instance` requires `R: Clone` and clones the full `FieldRepresentation<R>` into an owned `FieldInstance`. Its only call sites are in `runtime::observation`: both `field_snapshots` and `field_contribution_snapshots` request owned clones of Mass and Gravity Fields. `MassField` and `GravitationalField` each own a `SphericalMassIndex`, whose cloned value recursively includes the octree nodes and per-node index vectors when the tree path is active. The observation projection needs metadata and copied `FieldProcedureSnapshot` values, not an owned executable Field or index. This is therefore demonstrably redundant ownership/copying in the source path, though its wall-time cost has not been measured. Since all-scales observation repeats the per-scale projection, it scales with the number and size of Field backends. The next design should expose a narrow borrowed inspection path and materialize only the requested snapshot; it should not make observation own simulation representations. The checklist records this separately from performance benchmarking.

## Explicit Phenomenon creation currently converges into the Field-classifier path — audit finding, 29 December 2026

The authored `PocFields.mass` and `PocPhenomena.spherical_mass_creations` look like distinct cross-layer initialization modes. In practice `PocUniverseDefinition::initial_mass_procedures_at` concatenates them, validation classifies every resulting `MassContribution`, and `ecs_integration::install` classifies the same merged list into `SphericalMassSemanticState` before materializing every accepted result as `PointMass`. The only distinction retained is a name supplied by `SphericalMassCreation`; field-only procedures receive an ID-derived name. Thus `SphericalMassCreation` does not provide direct authored Semantic State or a distinct Phenomenon-first accepted transition. This may be intentionally demonstrating one canonical Field → classification → materialization path, but it is not the richer explicit cross-layer creation route described in the current ontology discussion. Before adding general creation mechanisms, decide whether the two source forms should converge by design or whether explicit creation must carry coherent initial values across the three layers without pretending the classifier inferred them from a Field.

## Gravity evolution switches between a fused direct evaluator and the materialized Field — audit finding, 29 December 2026

`NBodyGravityKernel::evolve` chooses `evolve_direct` when the source count is at most `DIRECT_SOURCE_LIMIT` (64), and the direct path evaluates `MassContribution` procedures through `direct_acceleration_samples` / `direct_pair_accelerations`. It does not sample the accepted `GravitationalField`. Above the threshold, the kernel builds a `GravitationalField` through `GravityKernel`, then calls `drift_targets` and `kick_targets`, which sample that Field. The comment calls the fused route the same content law, but structurally the common demo and indexed path have different authority/evaluation routes, data representations, and numerical behavior (exact direct versus Barnes–Hut tree approximation). The threshold can therefore change approximation behavior as source count crosses 64. This may be a deliberate fast specialization, especially for small N, but it is not merely an invisible implementation detail given the explicit requirement that motion and displayed vectors come from the computed Gravity Field. The checklist asks for a content-level decision and observable semantics, not an assumption that performance alone makes the paths equivalent.

## The Bevy Update schedule is a single POC transaction boundary, not a content mechanism graph — audit finding, 29 December 2026

`ecs_integration::schedule::register` adds one exclusive `Update` system, `advance_poc`. That system calls `transition_tick::prepare_and_publish_tick`, which snapshots all gravity scales, loops over scale substeps, clones candidate state, calls concrete coordinator/Kernels directly, and then publishes the prepared batch. The content's `PocGravityKernels` are stored values, not independently scheduled Bevy systems; there is no per-Kernel registration or dependency ordering in Bevy. This design clearly centralizes authority and supports all-scales preflight/publication, while also making the POC host the mechanism dispatcher and preventing the schedule from exposing mechanism-level composition or parallelism. This is not automatically a defect: one exclusive transaction may be the simplest correct proof. It is, however, materially different from content registering mechanisms for Bevy/USF to schedule, and it should be evaluated against the intended authoring promise rather than described as if Bevy schedules the gravity pipeline. The checklist tracks this as an explicit atomicity-versus-composability decision.

## The steady-state gravity transition makes Semantic State authoritative after Field bootstrap — audit finding, 29 December 2026

At installation, `PocUniverseDefinition::initial_mass_procedures_at` supplies Mass Field procedures; `classify_initial_procedures` turns every procedure into accepted spherical-mass Semantic State, and `PointMass::manifestation` materializes the Phenomenon. During later ticks, `transition_snapshots` constructs the evolution inputs from `AcceptedSemanticState<SphericalMass>` entities. It does not read the Phenomenon property components as the evolution source. `prepared_transition` classifies candidate bodies back into mass Semantic State and `prepare_scale_field_instances` rebuilds both Fields from the resulting Mass procedures before publication; `publish.rs` writes the Semantic State, Phenomenon property components and Field representations together. The Phenomenon components are checked against the Semantic State and Field procedures as mirrors. Consequently the current runtime path is not a symmetric Field ↔ Semantic State ↔ Phenomenon interaction system: the Mass Field is authoritative only as an initial procedure source, then accepted Semantic State drives evolution and the Field is re-derived. This could be the right post-emergence authority rule for this demo, but the handoff and any future Field-originated reclassification/re-materialization path are not modeled as an explicit contract. The checklist records that gap instead of describing the layers as mutually updating today.

## POC Rust source-size audit — 30 December 2026

At this branch checkpoint, the tracked Rust under `crates/usf-poc/src/` and `crates/usf-poc/usf-content/` totals 14,634 lines. A path-based grouping gives 6,209 authored-content lines and 8,425 engine/runtime/integration lines. The largest engine buckets are runtime commands/observation/transition (2,892), geometry generation/runtime (2,832), and ECS install/schedule/projection/publication (1,037). The content side breaks down into kernels (1,552), Fields (1,153), scenarios (1,031), Universe composition/validation (787), Classifiers (504), and geometry (372), with smaller Phenomenon/Semantic-State and module groups.

For whole-repository context, the same tracked-source count is 41,640 Rust lines across 190 files: `usf-poc` 14,634; `usf-runtime-workbench-ui` 12,664; `usf-ecs` 7,707; `usf-app` 4,206; `usf-ecs-macros` 1,462; `usf-core` 940; and the workbench binary 27. The Core is indeed small by line count. The largest areas are the POC, workbench UI, and Bevy-facing substrate, but that distribution alone does not distinguish necessary domain behavior from duplicated authority or overbuilt integration.

This is not a bloat verdict: the count includes all current scenarios and the separate high-ambition geometry proof, plus comments and whitespace. It does show the scale of the thing being called a small POC, and where the ownership review should focus. In particular, the 2,832-line geometry runtime and 2,892-line cross-domain observation/command/transition surface are larger than the USF-specific Core and likely contain the highest concentration of integration abstraction. Meanwhile the 6,209-line content bucket includes multiple gravity regimes, a 36-body scenario, nested scales, and recursive geometry—not only the two-mass baseline. A credible simplification target should therefore distinguish the minimum two-mass content/runtime path from the additional validation domains, and trace the largest modules by responsibility before deleting or compressing code. The POC split was computed at commit `4183160`; repository-wide totals were rechecked at commit `6c60914`. Counts are not a complexity metric or a benchmark.

## Domain observation paths independently construct a Universe snapshot — audit finding, 30 December 2026

**Superseded by the focused Universe-observation ownership correction recorded in the 30 December 2026 cleanup checkpoints below.** The source description that follows records the pre-correction state only.

`runtime::observation::gravity_snapshot` and `runtime::geometry::observation::snapshot` each constructed a complete `UniverseSnapshot`, including Universe-wide seed/update count, scale labels and contexts, status, spatial extent, and domain data. The parent `runtime::observation::snapshot` called the geometry path and, when gravity was also present, called the gravity path and appended the geometry collections into the gravity snapshot; it unioned only the extents and replaced the status with a combined string. The geometry result's shared metadata was otherwise discarded. `all_scales_snapshot` then repeated this full composition for each scale and merged collections again.

At that checkpoint, two domain subsystems had authority to define what a complete Universe observation looked like, while the parent had an implicit merge policy for which metadata won. It also made additions to `UniverseSnapshot` easy to populate in one path and omit in the other. One POC-level assembly should own shared Universe metadata and compose domain results once. The later correction is recorded below; this historical audit is not current source behavior.

## Scale chart ancestry is not a pass-through generation chain — audit finding, 30 December 2026

**The recursive `OrdinaryFractal` scenario described below was removed in the later 30 December cube-source cleanup.** Its exact realization-count and generation-floor details are historical. The architectural finding still applies: chart ancestry alone does not establish top-down world-generation ancestry.

Current source declares 71 continuous scale domains and creates only demanded adjacent chart mappings as view residency. It does not author an intermediate pass-through Phenomenon/Field/Semantic-State chain carrying the same represented extent through every scale. Thus the current path is a bounded presentation refinement proof, not a top-down world-generation proof. The latter remains an explicit open requirement in `docs/usf-todo.md`.

The distinction should stay explicit. Chart mappings answer where one bounded local chart sits in another; they do not automatically establish a Phenomenon, Field, or Semantic-State representation at each ancestor. The current ordinary-fractal case may be valid if its upper charts are only coordinate context, but it does not demonstrate that world generation can canonically begin at S0 while the world’s higher-scale representation is carried by content. This remains an architectural acceptance question; no new ancestry entity or Core hierarchy was introduced.

## Active evolution Kernel is observable but not joinable to its catalog entry — audit finding, 30 December 2026

The POC's gravity observation appends a `MechanismStateSnapshot` whose `definition_id` is the synthetic string `poc.gravity.active-evolution-kernel`; its `value` is text containing the selected Kernel's actual definition ID. Core documents `MechanismStateSnapshot.definition_id` as the definition identity of a persistent mechanism instance's state. The runtime workbench's mechanism inspector instead searches `mechanism_states` for an entry whose `definition_id` equals the selected Kernel definition ID. It therefore cannot resolve the active choice, and its browser text says active Kernel selection is not currently observed. The active identity exists in the payload, but the observation contract has overloaded a mechanism-state record to transport a regime selection, and the UI does not decode that convention.

This is distinct from the existing available-versus-active distinction: the authored inventory correctly lists composed Kernel definitions, and the POC coordinator does select among them. The remaining gap is the semantic shape and consumer of the active-selection observation. A stateless active Kernel does not necessarily have retained working memory; selection and retained mechanism state should not be conflated. This is a source-backed contract/UI mismatch, not a performance claim. The TODO now tracks it without prescribing a generic registry or a broad Core redesign.

## Field procedures and samples have an API contract but no stated coherence invariant — audit finding, 30 December 2026

Core `Field` requires both `procedures() -> &Procedures` and `sample(address)`, and its docs intentionally leave evaluation, composition, indexing, storage, and acceleration to content. That is the agreed peer-capability shape. What the contract does not state is the semantic relation the two views must preserve: whether exposed procedures are the exact canonical basis from which samples are evaluated, whether a Field may be an approximation of those procedures, or whether the procedures are merely one inspectable view of richer accepted state.

The current POC is coherent by implementation. `MassField` samples using a `SphericalMassIndex` built from its procedure slice; `GravitationalField` samples the same kind of derived index, with a Barnes–Hut approximation permitted for distant aggregates above the direct-source limit; `BoxField` samples directly from its box procedures; and `HyperbolicGravityField` evaluates its procedure list. Thus this is not a discovered value mismatch. It is a missing per-Field semantic invariant, especially relevant when alternate storage, approximate acceleration, mutable accepted state, and Field-to-Field derivation are composed. Each authored Field should define that relation and any approximation/error meaning. Core need not interpret or execute opaque procedures to require honest content-level semantics.


## Mechanism input descriptors mix direct access and value provenance — audit finding, 30 December 2026

`KernelDefinition` and `ClassifierDefinition` store string IDs for Field and Phenomenon-type inputs, but the Core `Kernel<Inputs>` / `Classifier<Inputs>` traits do not bind those IDs to the Rust `Inputs` type. The current content examples give the metadata different possible readings: `GravityKernel` receives a typed Mass Field instance; `MassClassifier` declares the Mass Field but receives one `MassContribution`; `NBodyGravityKernel` declares PointMass input but receives a `PointMassBody` slice; `CubeFaceGenerationKernel` declares Box Field and Cube Phenomenon inputs but receives already-extracted parent center/extent and scale conversion values. A host may intentionally construct a typed candidate from these sources, so this is not automatically a bug or a reason to require raw ECS queries in content.

The mismatch is that the catalog and workbench display every declared ID under “Inputs,” without saying whether it is directly accessed, supplied as a projection, or merely provenance/domain association. Since descriptors are manually authored separately from the executable input types, they can drift without compiler or composition validation. Resolve the meaning before adding more metadata or a binding framework. Keep direct access, candidate-value provenance, execution dependency, and semantic association distinct if the content examples need those distinctions.


## Universe-wide definition inventory discards scale availability — audit finding, 30 December 2026

`PocGravityScaleContent` contains a `PocGravityKernels` group per scale. `PocUniverseDefinition::inventory()` emits global Kernel definitions and adds `ScaleGravityKernel` if any scale composes it, but `KernelDefinition`/`DefinitionInventory` carries no scale membership. The UI therefore lists `ScaleGravityKernel` as a Universe-level available definition even though it may be composed only at a particular detail scale. `MechanismStateSnapshot` does carry a scale for current mechanism state, but it does not resolve the availability of stateless mechanisms or link the selected evolution regime to its catalog entry (tracked separately above).

Current inventory assembly takes the first gravity scale's descriptions as the shared type set, then adds `ScaleGravityKernel` if any scale has it. That is equivalent to a unique-type catalog for current gravity content, whose other definitions are common across scales; it does not report per-scale composition and would omit a future scale-specific definition not represented by the special-case relation Kernel. The `DefinitionInventory` contract does not state whether it is a unique-type catalog or a composition-by-scope view. The open question remains whether the catalog is type-only by design or whether scoped availability should be separately projected; do not add a universal registry just to preserve a relation that content already owns.


## All-scales observation repeated global geometry topology per scale — historical audit (superseded, 30 December 2026)

A specific `runtime::geometry::observation::snapshot` filters Field/Phenomenon/geometry projections to `selected_scales`, but it always projects every `CubeRuntimeTopology` Phenomenon relation and spatial chart mapping. `runtime::observation::all_scales_snapshot` calls that specific snapshot once for every declared scale and appends each result's `phenomenon_relations` and `spatial_chart_mappings`; it intentionally keeps `spatial_charts` only from the first result. Therefore All mode duplicates the same global relations and chart mappings by the number of scale domains. For a `CubeContent` with S chart domains, M global mappings, and R generated relations, these output arrays contain up to S×M mappings and S×R relation entries, despite only M and R unique topology records. This is source-level allocation and projection amplification, not a measured frame-time claim.

This finding described an earlier branch state. Current `all_scales_snapshot` calls the geometry projection once with the incoming context, so this per-scale duplication path no longer exists. Shared topology remains assembled once at Universe scope; revisit only if new domains reintroduce duplicated global arrays.


## Top-level All observation dropped the active composite scale floor — historical audit (superseded, 30 December 2026)

The geometry-specific `selected_geometry_scales` path understands `ObservationContext.view_demand.scale_floor` when `ScaleSelection::All` reaches it. The public POC projection does not pass that context through: `runtime::observation::snapshot` immediately calls `all_scales_snapshot(state)` for All, and the aggregator creates a fresh `ObservationContext::default()`, changes only `scale` to `Specific` for each declared scale, and appends every result. The incoming active scale floor, chart anchor, and other view-demand information are lost on this path. Consequently the returned `UniverseSnapshot` includes scale-local geometry projections for every declared scale (subject to residency), even if the request's active composite floor was higher. The UI may apply a separate presentation filter; this audit establishes the DTO behavior, not a visible rendering failure.

This finding described an earlier branch state. Current `runtime::observation::snapshot` forwards `ObservationContext` to `all_scales_snapshot`, which passes it to the single geometry append; the scale-floor helper filters the returned geometry. DTO contents and presenter behavior still need runtime review, but the context-dropping code path cited here has been removed.


## Correct owner-doc wording for ordinary-fractal ancestry — 30 December 2026

The checked cube-content checklist row and `crates/usf-poc/INVARIANTS.md` previously called the full chart chain “pass-through ancestry/root realizations.” Current content has chart definitions and mappings above the S0 root, but no realizations, Field procedures, Semantic State, or generation steps at S+35…S+1. The checklist and POC invariant document now distinguish the achieved chart ancestry from the still-open pass-through world-generation behavior. This is a wording correction to keep current owner docs aligned with the detailed audit above; no source behavior changed.


## Geometry scale observation unit metadata — audit correction, 30 December 2026

A prior audit claimed that `runtime::geometry::observation::snapshot` derived displayed spatial units from numeric scale labels. Rechecking the current source disproved that claim: the shared POC scale-context projection reads `ScaleSpacetime.spatial_unit`, `spatial_unit_name`, and the authored root canonical unit. No current geometry observation path is known to format a unit as `10^<label> m`. The invariant remains important because labels do not globally encode powers of ten (`NestedEarthMoon` authors AU and km domains), but the specific alleged defect is not present and should not drive implementation work.


## Spatial extents lose the chart/frame needed to interpret their coordinates — audit finding, 30 December 2026

Core `SpatialExtent` contains only `center` and `radius`. A `PhenomenonSnapshot` or `SemanticStateSnapshot` may carry scale and realization IDs, but neither directly carries the spatial chart of its extent. `SpatialGeometrySnapshot` does include `chart_id`, yet those geometry records are emitted only when the realization passes the presentation-visible filter. The workbench's camera target lookup reads the extent directly and does not resolve a chart transform before focusing it. Thus the surrounding snapshot may not provide enough stable information to interpret an off-screen or non-geometry phenomenon's extent when multiple local charts share one scale.

The POC also performs unqualified numeric aggregation: `geometry::aggregate_extent` computes one bounding sphere from raw vertices across all projected chart-local meshes, without applying `SpatialChartMapping`; mixed gravity/geometry assembly unions the two extents by raw center/radius values. Those operations are meaningful only when the values already share one coordinate frame. In an ordinary one-chart gravity scene they do; in a multi-chart geometry composition or mixed-domain scale they need an explicit frame rule. This is not a measured camera bug, but the DTO currently fails to identify the assumptions those operations require. The checklist now tracks frame-addressed extents and defers the exact Core/workbench contract choice.


## Charted Box Field inspection — historical finding, superseded 30 December 2026

This finding described an earlier branch state. The POC now dispatches chart-qualified Box Field samples for canonical and resident patch charts, returns no sample for a known empty patch chart, preserves procedure `chart_id` in contribution observations, and derives Box Field snapshot metadata from its authored definition. The workbench now offers Boolean samples as “sampled occupancy” through the Field sampling API. Interactive usability and chart-qualified address behavior remain unverified; `SpatialGeometrySnapshot` remains separate from Box Field sample data.


## Geometry implementation supersession — 30 December 2026

The current feature branch has removed the earlier canonical recursive cube-generation path. Its view-service code used a generation index, deterministic recipe-path IDs, expandable-parent inventory, scheduling cursors, caps, edit tracking, tombstones, generated Field procedures, accepted Semantic-State materialization, and relation cleanup. That path made camera demand participate in canonical world mutation and carried over 2,500 lines across the service and its neighboring content/validation code.

The replacement proof is deliberately narrower and smaller: one authored S+35 cube, one root Field procedure, a 71-domain scale declaration, a content-owned six-face/10×10 geometry partition rule, and a Bevy `CubeSurfaceResidency` resource for view-only patches. The frustum selects which bounded patch charts are resident; patches do not become Phenomena, Semantic States, or Field procedures. The runtime prepares one adjacent finer layer for the active chart rather than materializing a complete recursive tree. The new path compiled with `cargo check -p usf-poc` at this checkpoint.

This changes the prior acceptance assumptions. The old 6-cube/ordinary/fractal scenarios and the `CubePhenomenonRelation` / `CubeSpatialChartMapping` content types have been removed from the current proof. The root `BoxProcedure` supplies the canonical chart ID; child chart mappings are generated from stable resident patch addresses and are presentation-only. This is intentionally not a general chunk loader or a general multi-scale world generator.

This supersedes earlier notes that described `CubeChartDefinition` as current authored topology or described the ordinary-fractal scenario as active. No `CubeChartDefinition` exists in the current POC source. Earlier blanket wording that the All-scales atlas is display-only is also too broad: connected charts use authored mappings; only disconnected charts receive synthetic display offsets.

Evidence is incomplete. Patch mappings now derive adjacent unit ratios from `ScaleSpacetime` values; scale navigation carries the transformed observer pose instead of reframing on entry; and patch geometry reads the accepted root Box procedure, clearing residency when that root disappears. Compilation has not verified mapping continuity, nested stencil depth, all-scale traversal, camera pose preservation, performance, or workbench behavior. Non-root Box Fields are empty, and there is no semantic or physical state at those scales. The user's proof gate remains one cube browsable from S+35 through every intervening scale to S-35 and back, with coherent aperture rendering and unchanged canonical state. `crates/usf-poc/INVARIANTS.md` now records the current contract without the superseded recursive-generation narrative.


## Nested compositor sibling-depth reset — source audit, 30 December 2026

Review of `restore_parent_depth` found a concrete control-flow hole. The function previously returned when either the parent chart had no triangles or the child had no aperture. A synthetic ancestor can legitimately have child apertures and no mesh; after drawing its first child, that return left the child's chart-local depth values in the shared depth attachment. The next sibling then used `LEQUAL` against those unrelated values. The reset is now unconditional for a non-empty child aperture, while replaying parent geometry remains conditional on parent triangles. This is a source-derived correctness fix, not visual verification: overlapping siblings, translucent depth behavior, and the complete 70-transition path still need interactive review.


## Cube patch chart identity and mapped extent — source correction, 30 December 2026

Audit found that canonical realization charts and temporary surface charts both publish `SpatialChartId`, but each allocator started at 2. A realization created after view servicing could therefore collide with a resident patch. The POC now has one monotonic chart-ID allocator shared by both owners; view eviction does not recycle IDs. The same pass corrected recursive patch geometry: candidate parent-space regions are converted through the authored adjacent unit ratio to derive the child mesh and chart bounds, and a resident patch is subdivided in its own local XY chart rather than reusing the root cube face's axis labels. Chart-qualified Box Field sampling now recognizes resident patch charts, whose scale-local Box Field remains empty, and Box procedure inspection includes its chart ID. These are source-level consistency fixes; seams, resized-root behavior, per-scale presentation, and full traversal remain unverified in the running workbench.


## Specific-scale geometry and resident chart frames — source correction, 30 December 2026

Earlier provider code did use identity projection for a specific scale, which could overlay sibling patch meshes that had distinct chart IDs and coincident local coordinates. The current working change gives a specific-scale view an explicit chart anchor and maps each geometry, Phenomenon, vector, trajectory, and hit-test point through authored chart paths into that anchor. Resident siblings with a shared mapping path compose into one view; a disconnected specific-scale switch starts in a chart local to that scale. Anchored views omit disconnected charts; composite views use a synthetic per-scale inspection offset for unconnected charts, not spatial composition. Extent calculation uses the same mapped frame, so framing and drawing no longer use contradictory coordinates. This is compile/source-level correction only; no GUI capture has verified it yet.

The separate residency gap remains: `CubeSurfaceResidency::service_view` creates one adjacent finer layer for the demand's current anchor and then short-circuits identical repeated demand. Selecting a far target scale cannot, by itself, create the full chart path to that scale. Reaching a distant chart needs stepwise navigation that remaps the observer/frustum at every edge and a rule for choosing a child among intersecting patches, or an explicit UI contract that specific-scale selection only selects already-resident charts. Current specific-scale projection handles reachable resident charts; it does not claim that arbitrary target-scale residency is solved.

Composite entry also had a frame mismatch: the toolbar could choose a child `chart_anchor` but frame the camera using `scale_composite_extent`, whose result is in the root chart. The current working change aggregates the composite extent in the selected anchor's coordinates, matching drawing and `ViewDemand`, and applies the same scale-floor filter as the geometry provider. Geometry with no chart or no mapped path is omitted from an anchored view rather than silently treated as if its coordinates belonged to the anchor. These changes are source-backed and compile-checked, not visually verified.

The audit corrected stale Field claims in `docs/usf-todo.md`. Box Field sampling already dispatches through `RuntimeAccess`, recognizes resident patch chart addresses, and records each procedure's `chart_id`. The Fields page and shared provider picker now offer the Boolean Field through the existing scalar sample/representation path (`inside = 1`, `outside = 0`) and label it “sampled occupancy.” It still needs an interactive check that sample addresses carry the selected chart and that the visible sample overlay is understandable. When an active anchor has no Field chart mapping, the provider now skips the sample before calling a chart-dependent Field. This sampled view remains separate from the exact mesh presentation.

One chart-path limitation remains explicit: `SpatialChartMappingSnapshot` does not enforce one outgoing mapping per source chart. Anchored projection and camera tracking now share one breadth-first path resolver, so they agree on the selected route, but the nested composite compositor still uses a source-keyed mapping index. Multiple valid routes or portals can therefore make the anchored route and compositor route differ. Do not treat source-keyed indexing as a universal chart-graph contract; define route authority when content needs multiple mappings.


## GPU depth input and full-range local navigation — source audit, 30 December 2026

The depth-buffered surface renderer previously cast raw camera-space depth and homogeneous clip coordinates from `f64` to `f32`, then applied logarithmic depth in the fragment shader. That shader could not recover depth detail already lost by the conversion. Perspective clip coordinates and the perspective-correct depth varying now use a scale at the geometric midpoint of each chart's near/far interval. The fragment shader reconstructs `log2(1 + depth)` from that ratio; for the declared 70-decade traversal range, the near/far ratios sit about 35 decades on either side of one, within normal `f32` exponents. Aperture projection shares its parent chart's exact near/far interval, and view demand and LOD projection share a far-bound constant. This improves the depth input path but is not a general guarantee for arbitrarily wide spans or lateral coordinates: an off-screen `x`/`y` clip coordinate can still overflow on conversion, and the current triangle packer drops a triangle if one vertex cannot be represented. No GUI validation has been done.

This does not solve full-range navigation. `scale_navigation::apply_view_transform` preserves the represented physical camera pose by transforming the full view; each fineward 0.1 unit-ratio transition can therefore multiply local camera offset and orthographic range by 10. After 70 transitions the mapped offset is 10^70 times larger. `ViewState::view_demand` still has a fixed `1e15` far plane, orthographic navigation clamps at `1e6`, and the world-space demand planes can lose useful precision when the chart-local camera position becomes huge. Raising these caps would still violate bounded local coordinates. The outstanding invariant is that camera pose, demand, and the geometry used for culling must be expressed in a bounded active-chart frame at each transition. Whether scale entry preserves physical view or re-centers/rebases around an aperture is a navigation/semantic-zoom decision; keep that separate from the renderer fix.

The POC now honors `ViewDemand.scale_floor` in residency as well as observation: a coarser requested floor prevents finer patch creation and removes finer patches left by a previous demand. An invalid or non-authored floor currently leaves residency untouched, matching the existing invalid-demand no-op behavior. One numerical partition question remains: cube surface subdivision converts common tile endpoints back into symmetric center/half extents. A source-level double example produces adjacent reconstructed edges differing by one ULP. That is not evidence of visible cracks, but it does mean exact bit-identical seams are not an established invariant; the region/mapping representation may need to preserve shared endpoints if the visual proof shows a seam.

The cube content remains one root Box Field procedure with empty finer-scale Box Fields and view-only surface patches. This pass does not claim that rendering an aperture creates child Field, Semantic-State, or Phenomenon content.

This cleanup slice removed the runtime-root forwarding function for geometry installation; the POC composition installer now calls the geometry host installer directly. A geometry-only composition no longer sends unowned requests to gravity by default. Specific-scale geometry projection clones only selected realizations, and the two inspection pages share their identical reverse-draw-order point hit test. The main viewport retains separate geometry/scale-aware picking. Workbench service failures now have distinct provenance from step/edit failures. A follow-up review found the distinct error kinds still shared one storage slot, allowing one failure to erase the other; `WorkbenchSession` now retains operation and view-service errors independently, clears each only after success in that same category, and reports both when both remain. Residency publication now has one helper for replacing the complete patch set while distinguishing changed geometry from changed demand bookkeeping. These source-level changes reduce duplicate routing/projection policy without changing the open composition-capability contract or establishing visual acceptance.

## Workbench provider-control ownership and invalid source choices — 30 December 2026

Built-in and custom viewport providers now use the same descriptor-owned control dispatch: `ProviderRegistry` derives the provider ID from the selected request and calls the registered descriptor's optional control function. A built-in provider with no controls stays a no-op; the registry no longer routes every built-in request through a separate global `ProviderRequest` match. This aligns registration and control ownership without changing provider resolution or adding an application-level abstraction.

`FieldsPage::SourceChoice::Computed` now stores the supported `ComputedFieldValueKind`, rather than a generic `ProviderId` constrained by two `unreachable!` branches. Request type, representation label, and default representation follow that kind directly. The broader runtime exchange still exposes `FieldSnapshot.value_type` as a display string, so the workbench still infers its currently supported vector/scalar/occupancy cases from type names. A typed Field-display capability remains an open contract question; this cleanup does not add one to Core.

The focused review raised a Boolean-sample concern, but source inspection disproved it: the POC's Box Field sampling adapter already converts its Boolean result to a scalar occupancy value before it enters the Core observation exchange. No resolver change is needed, and the host-inspection enum intentionally does not carry a Boolean variant. The review did identify a real stale-selection case: an existing computed selection remains valid only while its current snapshot value type still maps to the stored kind. That validity check now includes the kind, and stays in the workbench presentation boundary.

The workspace compile passed after these source changes. No tests were added or run. The Fields and Phenomena pages remain large coordinators with independently identifiable source-selection, inspection, selection, framing, and command policies; extraction is tracked only where it can preserve a real ownership seam rather than merely redistribute lines.


## Runtime workbench and POC ownership corrections — source audit, 30 December 2026

Several current-source mismatches were found during the cleanup pass. The runtime app installs `CosmicCube`, while the workbench previously selected the first listed scenario as though it described the already-installed state. Scenario setup also accepted a separately supplied inventory, duplicating the session's scenario catalog. The current source change marks the installed scenario explicitly, derives the inventory from the owned session, and routes initial construction and scenario switching through one view-configuration helper. This is source-level alignment; an interactive launch has not yet verified the flow.

The session observation cache compared a narrow projection of `ObservationContext`, omitting fields such as location, radius, and arbitrary view demand. Since content may interpret the complete context, the cache now keys on the full context alongside state revision and error state. This avoids reusing observations for contexts that differ in fields the cache had ignored.

View servicing now clears view-only patch residency when demand is explicitly absent or the canonical root is gone. Invalid demand, an invalid/undeclared scale floor, or an unavailable requested anchor is not treated as an accepted transition: the last valid residency is retained. This matches the user requirement that a failed next representation must not make the old one disappear. These patches remain view residency only; canonical membership and Field content stay separate.

`SphericalMassIndex.field.rs` is a private shared implementation used by the authored Mass and Gravity Fields and their Kernels. A source-boundary review found it contains the actual uniform-sphere density and gravity laws as well as the spatial index and Barnes–Hut approximation. Treating all of it as neutral runtime support hid POC physics under `src/gravity`; the authored Field implementation now lives at `usf-content/fields/SphericalMassIndex.field.rs`. The direct-pair evolution shortcut remains in `NBodyGravity.kernel.rs`, its domain owner. This is a path/ownership correction only; algorithms and public Field contracts did not change.

The POC's `poc_mass_field_bridge` had combined Mass Field instance construction with the domain mapping from accepted `PointMassBody` state to Mass Field procedures. The former construction now belongs to `MassField::instance`; the body-to-procedure adapter lives at the `GravityKernel` content boundary and is shared by the N-body Kernel and POC transition preparation. This removes the authored Kernel dependency on a `src/` bridge while leaving the existing cross-layer data flow unchanged.

The current transition path retains one atomic accepted-state writer. That is a useful authority boundary, but it does not make the entire multi-scale proof complete. Finer geometry is currently view-only patch snapshots derived from the root Box Field procedure; it is not finer Field, Phenomenon, or Semantic-State detail. Camera coordinates still grow by a factor of ten per fineward scale map under the current full-pose transformation, and reconstructed adjacent partition edges are not proven bit-identical. Directly selecting a scale with no resident chart still does not create its chart path. These remain open rather than being hidden by renderer or scenario changes.

The UI audit also found broad responsibilities in the geometry renderer and provider modules. Built-in and custom provider requests now both resolve through registered descriptors; the renderer keeps one typed built-in switchboard. The workbench also exposes a launch entry point that accepts an application-built `ProviderRegistry`, so the registry is no longer trapped behind the internal default constructor. Renderer decomposition and whether the typed built-in switchboard should be subdivided remain open for a focused pass.

Follow-up cleanup keeps the content-to-procedure projection at a POC content boundary: the gravity content composition maps accepted spherical-mass semantics to `MassContribution`, rather than making `Mass.field.rs` or the Gravity Kernel algorithm own that cross-layer binding. The gravity scale-content bucket also owns its inventory projection; `PocUniverseDefinition` combines the bucket and geometry projections instead of listing gravity definitions inline. The app imports `PocScenario` from the POC crate root, and one-use forwarding methods (`Browser::show`, the Field composition helper, and unused default-scale definition accessors) were removed. The workbench also centralizes computed-Field value-kind recognition so provider selection and rendering use the same classification. This remains string-based UI capability matching and is not promoted to a Core contract.

The 23 KB gravity observation module was then split into Field projection, participant/Semantic-State projection, and gravity-scale assembly/status files. The split preserves the existing data flow and doesn’t change authority: accepted SphericalMass Semantic State remains the source for mass observations and the PointMass bundle remains its checked ECS manifestation, as recorded in `crates/usf-poc/INVARIANTS.md`. Workspace compilation and whitespace checks pass after the split and mapping move; no tests or interactive launch were run.

## Startup provenance and cross-scale relation limits — source audit, 30 December 2026

The latest transition audit confirms that `PocFields.mass` procedures and explicit `SphericalMassCreation` records are concatenated before validation and installation. Every resulting procedure must classify as `SphericalMass`, and install materializes every accepted result as a PointMass. Therefore the current startup path cannot preserve a Field procedure that exists without having become Semantic State/Phenomenon. This is not fixed by the recent content-file cleanup; it is an unresolved provenance and lifecycle contract, recorded in `docs/usf-todo.md`.

### View residency and Phenomenon realization are separate concepts

Core previously described `ViewDemand` as preparing or materializing
“realizations” and described `service_view` as changing
“realization/residency state.” That wording blurred stable, scale-local
Phenomenon realizations (`RealizationId`) with temporary geometry kept resident
for a view. The contracts now name these outcomes separately: content may
update presentation residency, may perform content-defined canonical
realization work, or may ignore view demand. Core leaves the policy with
content and still requires view servicing not to advance simulation time. The
current cube POC uses the presentation-residency path only. This is a contract
clarification; it does not change runtime behavior or resolve whether any
future content should let view demand cause canonical state changes.

The shared scale ancestry can be deeper than gravity's executable relation graph. `PocGravityScaleRelation` names a root aggregate and direct-child detail participants, and validation requires the aggregate scale to be a root. An intermediate scale cannot currently receive a related representation and forward/aggregate it for its own children. The runtime has top-down tick ordering, but that alone does not provide relation composition. Define what a middle scale forwards before relaxing the validation rule.

The ECS resource field formerly named `parents` is now `scale_parents`, with a comment tying it directly to `PocScaleDomain::parent`. `PocGravityScaleRelation` remains the separate content-authored participant-coupling relation. This is a naming/ownership clarification only; the two structures still have their current root-to-child semantics.

The Core `RemoveFieldContribution` request has distinct content behavior. Box content removes a procedure by its own ID. Gravity interprets a mass procedure ID as a Phenomenon ID and removes that Phenomenon plus linked state. This may be an intentional linked-object removal policy, but it does not support independently owned mass procedures. Keep the cross-content command meaning unresolved until the mass identity/materialization relationship is decided; do not make a local rename appear to settle it.

Finally, the all-scales workbench label covers non-uniform observations: geometry can render mapped resident charts above the scale floor, while Field sampling and trajectory visualization may use only the active floor scale. Residency also creates one adjacent finer patch layer for the current anchor; it does not prebuild an arbitrary path to a distant scale. The nested compositor and chart route logic are useful for current one-parent geometry, but different route resolution paths remain a future portal/branching concern. These limits are now stated directly in the checklist; none is claimed solved by this cleanup.

The All-scales observation remains a mixed contract: current geometry can expose mapped resident charts above the floor, while Field sampling and trajectory projection may remain at the active floor. Whether this should be an explicitly heterogeneous inspection view or should request all mapped data kinds at all scales is still unresolved; the UI label alone does not settle that product contract.

At this checkpoint, a follow-up cleanup moved `Cubes.scenario.rs` from the geometry namespace to `scenarios::cubes`; its `CubeContent` was still the content payload installed by the POC. This ownership was further corrected on 30 December: the `CubeContent` type and its validation now live in `Geometry.content.rs`, and `Cubes.scenario.rs` is a preset constructor. The remaining changes in this checkpoint still apply: the POC Universe derives its default scale from the payload's root realization, and the runtime-workbench app no longer repeats `S+35` as a separate startup hint. The accepted scale validation remains explicitly `S+35` through `S-35`. The CPU surface-preparation module names its dependencies explicitly instead of importing the whole parent module. Provider resolver internals are private to the registry so external callers can register typed custom providers but cannot manufacture a built-in resolver under an arbitrary ID. These are source-boundary corrections; interactive viewing and custom-provider app launch have not been verified.

The Field page exposed an editable stored-value widget that emitted `SetFieldValue`, but both current POC content paths rejected that command; its nested sequence editor also emitted a generic duplicate command that every POC path rejected. The misleading editor and duplicate action are removed, the Core no longer advertises arbitrary Field-value writes or UI sequence duplication, and Field samples are displayed read-only. Authored procedure removal remains the supported Field mutation. The Core host-exchange module is split into access/command, observation-snapshot, and inspectable-value files while preserving `usf_core::runtime::*`. It remains an optional Core integration surface, separate from fundamental simulation contracts, following the prior decision that downstream workbenches should depend on Core's backend-neutral exchange contract.

Perspective surface preparation now clips triangle polygons and line segments against the chart's calculated near/far depth interval before projection. Previously a triangle was emitted only if all three original vertices projected, so crossing a camera depth boundary could drop the whole face. The clipping path is source-level checked but the cube crossing case still needs interactive visual confirmation.


## Current cleanup pass: observation, provider, and renderer boundaries — 30 December 2026

The POC observation module now keeps Universe-level assembly and scale-context projection separate from gravity-domain projection. This is a source-organization change: it does not make the gravity coordinator optional or make the current composition generic. The gravity projection still assumes the POC's orbital Semantic State and PointMass content; that authority boundary remains open in `docs/usf-todo.md`.

The runtime visualization provider file now separates provider registration/request contracts from built-in snapshot decoding and projection (`providers/resolve.rs`). Provider descriptors no longer allow external code to forge a built-in resolver under a custom ID. The resolver split is compile-checked, but provider source/configuration/representation still have a broader responsibility boundary and are not claimed as a final authoring API.

The depth surface path now separates CPU chart/frustum preparation from GPU packing and draw calls. LOD hysteresis state is persisted by the compositor rather than stored in the GL resource owner. This is a responsibility correction only; no screenshot or interactive check establishes that edge transitions, aperture clipping, translucent depth, or nested chart visibility are correct.

The Core Field invariant now says explicitly that sampling and typed procedure access are peer operations without a Core-enforced correspondence; content defines whether samples derive from, approximate, or are maintained independently of exposed procedures. The POC's stricter canonical-procedure rule remains content-owned and is still an active checklist item because its permitted approximation and time-dependent payload semantics need to be explicit.

The POC's cube-specific host implementation is now `runtime/cube.rs` with helpers in `runtime/cube/`, and internal references name that module `cube_runtime`. The root `src/geometry.rs` remains the separate H³ math experiment. This removes two unrelated responsibilities sharing the generic `geometry` path/name; it does not decide whether the H³ experiment belongs in this crate, and it does not change runtime behavior.

The Phenomena page's hierarchy projection, browser rendering, filtering, selection/removal controls, and association diagnostics now live in page-private `phenomena/hierarchy.rs`; `PhenomenaPage` retains the module's state alongside its shared viewport and inspector. This moves the complete hierarchy interaction slice together without turning it into a generic hierarchy framework or changing displayed association semantics.

Semantic State detail projection, subject display, recursive value rendering, and edit-command construction now live in `semantic_state/inspector.rs`; the page still owns selection, camera interaction, pane composition, and command submission. This keeps the accepted-value editor downstream of the observation/command path.

The Field browser now has its own page-private `fields/browser.rs` module, owning stored/computed source selection, the Fields/Contributions navigator, and contribution-removal requests. The parent `FieldsPage` retains viewport composition and the inspector pane; the browser returns an explicit selection-change signal so the page can refresh its dependent view state without cloning the selected source each frame. This is a responsibility move with unchanged command/observation ownership.

Page-specific Phenomenon detail rendering, selection framing, property editing, and reference display now live in `phenomena/inspector.rs`. The page delegates the inspector pane while retaining viewport composition and drawing. The property-control renderer remains re-exported internally because the runtime command panel also uses it; this is shared UI behavior, not POC/Core authority.

Temporary Field All-scale and Phenomenon multi-selection projections now pass a layer slice to the shared canvas while retaining the page's persisted camera/view. They no longer clone the entire `ViewState` just to alter ephemeral layer requests, and the temporary layer set is not written back to the user's composition.

All-scales status now distinguishes declared scale domains from scales with observed canonical content. Resident cube patches contribute geometry/chart data only; they do not become Field, Semantic State, or Phenomenon observations. The one-cube proof is still a static S+35 root plus view-resident surface refinement, not 71 populated scales, a fractal world, or a general chunk loader. The cube's time mapping is identity; temporal behavior remains a separate scenario.

The status count now ignores empty Field slots and includes scales only when the snapshot has Field entries or procedures, Semantic States, or Phenomena. Cube patch residency remains presentation data and therefore does not make a scale count as populated simulation content. Internal cube residency now retains `PocScale` for parent traversal, Field sampling, and scale filtering, and selects the next child from the authored parent edge rather than decrementing a label. Scale labels remain part of Core observation and view-demand exchange, and are still parsed at some POC chart and Field boundaries; resident parent/child traversal itself uses typed `PocScale`.

## Workbench request and selection lifetime review — 30 December 2026

The app shell previously serviced `ObservationContext::view_demand` on every page, so Scales and Mechanisms could keep servicing the preceding viewport's request. The runtime now services demand while a viewport page is active; when leaving those pages, it clears the stale request and performs one empty service so POC-owned presentation residency can be released. The simulation clock is unaffected. Viewport pages still service the preceding frame's published request before publishing their next one.

Selection is page-local, while the observed snapshot can be scale-scoped. Reconciliation now applies only to the active page's selection, so one page's snapshot omission no longer erases another page's remembered IDs. Escape and the Selection menu share one clearing operation that also drops the selected realization from observation context; otherwise stale realization identity could continue highlighting geometry or biasing a computed-field chart anchor. The active selection is still reconciled against the active snapshot, so how selection should behave when its own page changes to a scale that omits that item remains tied to the existing observation/scale contract.

The app shell also applies bulk commands one at a time. Multi-item removal can therefore partially succeed, with each accepted item committed independently. This is not a Core/POC authority bypass, but the UI has not yet declared whether that is the intended user-facing group-action contract or whether a future host batch operation should be atomic. `ui/runtime.rs` remains a deliberate composition root with a broad orchestration surface; further extraction should follow clear ownership seams rather than reduce file length by itself.

Viewport interaction now delegates two pure geometry concerns to private `picking` and `gizmo` modules: mesh/point hit selection, and gizmo projection/hit/delta math. `viewport_ui.rs` retains gesture state and event orchestration. This reduces one mixed responsibility without adding a generic interaction framework; behavior remains compile-checked, not manually revalidated in the workbench.

Field inspection and Phenomenon framing/spatial availability now resolve through the same configured `ProviderRegistry` as viewport drawing, including the current `RuntimeAccess` when a provider needs it. The prior convenience helper built a process-global built-ins-only registry and silently ignored custom providers passed to the app. That helper was removed; custom provider interactions still need manual workbench verification.

The app's Run loop remains repaint-coupled: it targets a 10 ms interval, but advances at most one simulation step per frame and has no catch-up accumulator. Therefore wall-clock step rate falls when rendering is slower. This is not changed here because it would alter the workbench's run contract and potentially obscure user-approved tick semantics; the checklist now makes the choice explicit.

An independent UI review found no behavior regression in the picking/gizmo extraction or registry routing. The custom-registry contract requires extending `ProviderRegistry::builtins()` when built-in controls are also needed; a registry that omits those IDs now correctly reports the built-in request as unregistered rather than silently using a hidden global fallback.

## Residency and observation boundary review — 30 December 2026

`CubeSurfaceResidency::service_view` now leaves demand validation and policy gates visible, while `retained_ancestry` owns anchor/parent lookup and the preserved resident ancestry, and `build_child_patches` owns adjacent-unit conversion, partition filtering, chart allocation, and patch snapshot construction. `publish_residency_if_changed` remains the sole replacement point: it stores changed demand even when the observable patch set is unchanged, and returns `true` only when patches changed. This is a code-boundary cleanup; the cube's continuity and visual acceptance gate remains open.

The POC transition review found that orbital Semantic State is required before any gravity scale can advance, and the POC's steady-state evolution input is accepted SphericalMass Semantic State; the PointMass bundle is a checked manifestation and the Mass Field procedure is reconstructed from that Semantic State at commit. Startup Field procedures and explicit spherical-mass creations are also combined before classification/materialization. These are current POC policy constraints, not Core rules. The checklist keeps the independent evolution/classification and startup-provenance decisions open; no generic mechanism registry was added to disguise those choices.

The workbench's ordinary POC observation still constructs trajectory history, 64-step predictions, and ideal-orbit geometry before path visibility is applied. Focus/selection changes can invalidate the generic session cache despite not being read by current POC projection code. Separating optional diagnostics from accepted-state observation needs a deliberate host/content observation contract; a UI-only switch inside the POC would make the boundary worse. Provider layers may also issue identical sample requests separately. The renderer dataset no longer clones full Core trajectory snapshots: it keeps source identity and display metadata plus optional 3D positions, preserving invalid-point gaps while dropping unused timestamps and model/provenance strings. This removes one redundant projection copy but does not reduce the POC's eager trajectory computation.

View service runs before the active canvas publishes its current frame's new demand, so residency responds to the prior frame's demand and observation refreshes on the next service pass. This is a one-frame ordering property, not evidence of a correctness bug. Moving service after drawing would require another observation refresh in that frame to avoid showing stale residency; defer changes until an interactive trace shows the delay matters.

The authority audit found no clear workbench mutation bypass: edits flow through Core `RuntimeAccess::apply`, and the POC validates and publishes them. It did find the open POC boundary questions already tracked in `docs/usf-todo.md`: required orbital participation, fixed gravity-specific transition policy, Field-procedure/Phenomenon identity coupling, and separate scheduled-tick versus command publication paths. The current branch remains a single gravity/geometry POC, not a general authoring framework.

A separate POC source audit confirmed the scale-relation boundary is still mixed: the authored aggregate/detail relation is content, while `runtime/gravity_relations.rs` owns physical balance and tolerance checks used by runtime validation. The checklist now names that location so the eventual move or retention is an explicit ownership decision, not an accidental module-path inheritance. No code was moved because the correct owner depends on whether those checks are constitutive content law or POC-wide transition validation.

`PocUniverseDefinition::inventory()` now collects static type metadata from every authored gravity-scale bucket and the geometry bucket, merging repeated definition IDs. The previous “first gravity scale plus one special-case Kernel” path could miss any other scale-specific type. Conflicting static metadata under one ID fails fast. This does not capture per-scale configuration: for example, different `OrbitalClassifierDefinition.required_consecutive_observations` values can be authored for separate scale buckets while `ClassifierDefinition` remains the same static type description. The flat catalog also does not attach scale membership; whether this exchange should remain a unique-type catalog or expose configured instances by scope remains open. No Core contract or workbench behavior was changed.

## POC scenario authoring/runtime boundary — 30 December 2026

The development scenario catalog (`PocScenario`) lived under `src/usf_content/scenarios.rs` and constructed boxed `RuntimeAccess` values. That mixed authored scenario lookup with selecting and instantiating the POC runtime. The catalog and factory now live in `src/scenarios.rs`; the `usf-content/scenarios/*.scenario.rs` modules remain the authored definition units. `usf_poc::PocScenario` remains the crate-root entry used by the runtime workbench. This keeps scenario data editable as content while runtime creation stays with the POC host. It does not change scenario definitions, runtime behavior, simulation cadence, or composition extensibility. Authored scenario data remains in content; selector labels and instantiation are POC source responsibilities. Workspace compilation passes; no tests or interactive launch were run.

## Shared startup mass-procedure aggregation — 30 December 2026

`POC.validation::validate_scale_content` and `PocUniverseDefinition::initial_mass_procedures_at` independently assembled the same sequence from `PocFields::mass` and `PocPhenomena::spherical_mass_creations`. `PocGravityScaleContent::initial_mass_procedures` now owns that shared sequence, and both callers use it. This removes duplicated ordering/aggregation logic without changing what the sequence means: both sources still enter one initial classification path, and their provenance/lifecycle distinction remains unresolved as tracked in `docs/usf-todo.md` §0. This is a source-level cleanup, not a change to classification or authority.

## Cube view-service root lookup — source cleanup, 30 December 2026

Before testing whether the incoming view demand was unchanged, `CubeSurfaceResidency::service_view` separately scanned the ECS World for the canonical root realization and for its scale's Box Field. Those lookups now share one World traversal, while still checking root presence on every service call so removing the root clears its resident patches even if the camera demand did not change. The Field procedure is still resolved from that accepted Field. This removes a duplicate lookup path without changing view-demand, residency, simulation, or publication semantics; whole-frame performance remains unmeasured.

## Content bundle and scenario boundary — 30 December 2026

`Cubes.scenario.rs` had owned both the cosmic-cube preset and the reusable
`CubeContent`/`CubeRealizationDefinition` types consumed by `PocContent` and
the POC runtime. The types plus their inventory and validation now live in
`usf-content/Geometry.content.rs`; the scenario module constructs only the
named cube preset and its 71-scale chain. This is a path/ownership correction:
composition and runtime behavior are unchanged, and the geometry bucket is
still a closed concrete member of `PocContent`.

The Core view-demand comments also now distinguish temporary presentation
residency from stable scale-local Phenomenon realizations. Core leaves open
whether content may use demand to cause canonical realization work; it only
requires that servicing demand not advance simulation time. The current cube
path remains presentation-residency-only.

The checklist review's undated “latest cube” summary and installation summary
were stale: they described removed recursive face generation and claimed that
`UniverseComposition::install` omitted geometry. Those current-state claims
now match the source; older dated research entries remain historical records.
The installer still reaches geometry hosting through the internal
`runtime::cube_runtime` re-export; the removed forwarding function did not
remove that module façade. This is a small internal dependency path to revisit
only if a clearer owning module emerges, not evidence that installation has a
second public authority. The nested module also implements geometry handlers
that currently rely on private `PocUniverseState` fields. Moving it to a sibling
module would require a deliberate state interface or continued privileged
extension access; changing the module path alone is not a valid cleanup.

## Runtime observation contract enforcement — 30 December 2026

Core's `sample_field_batch` contract promises one result per input address in
the same order. The workbench provider previously paired those vectors with
`zip`, which silently omitted any unmatched tail if a host violated the
contract. It now checks cardinality first and surfaces a provider error for a
malformed host response. Conforming hosts are unaffected; this is defensive
enforcement of an existing exchange promise, not a new sampling policy.

## POC install and selection documentation cleanup — 30 December 2026

The POC composition installer had the same optional geometry installation
block in its geometry-only early return and normal gravity path. Both now call
one local operation; gravity-only and geometry-only behavior retain the same
ordering. A one-call `selected_cube_scale` forwarder was also removed in favor
of the state method it called. These are narrow deduplication changes; they do
not alter composition ownership or scale selection.

The December 24 camera/selection spec and plan stated that selection must stay
out of `ObservationContext`, while current viewport focus is mirrored there to
feed content observations and anchoring and per-page selections remain stored
separately. The older documents are now labeled historical so they no longer
read as current architecture guidance. The actual ownership question remains
open in the checklist.

## Acceptance priority correction — 30 December 2026

The measured sub-millisecond 36-body transition remains a useful performance
target, but the owner clarified that performance is secondary to correct,
coherent behavior in the current multi-scale work. The checklist now records
that timing as eventual and non-blocking, and the active acceptance sequence
does not require another timing run before the functional and visual proof.
This changes priority only; it does not change the simulation cadence or erase
the existing baseline.

## Scale observer transform root cause — 30 December 2026

The adjacent child/parent ratio is correct for exact coordinate conversion:
one parent-local unit is ten child-local units for the current decade scales.
The defect is in applying that conversion to persistent observer intent. The
finerward step already computes the ray/aperture intersection, but discards the
distance and inverse-transforms the full camera position, focus point, boom and
orthographic range. `ViewDemand` then publishes that transformed pose directly
to residency culling. Across 70 steps, the local camera offset can grow by
`10^70`; clipping limits would only mask the violation. Keep the exact mapping
for geometry, and define a separate bounded observer rebase around the entered
aperture. The source now uses the forward ray intersection (or forward exit
boundary when already inside), reframes the corresponding aperture in the
destination chart, and maps the current focus back to the parent on reverse.
This chooses aperture-relative semantic zoom; it does not preserve physical
camera distance or history. Orthographic framing follows the active plane and
viewport aspect, and a candidate pose is validated before it is committed.
Interactive validation must still cover repeated forward/reverse traversal,
aperture edges, and demand matching the visible patches. The orthographic XY,
XZ, and YZ projections remain fixed to chart world axes rather than following
an authored chart basis; a rotated aperture can therefore become edge-on in a
2D mode. That projection contract remains open and does not invalidate the
perspective rebase path.

## Accepted Mass Field gravity input and edit invalidation — 30 December 2026

The scheduled N-body Kernel previously reconstructed spherical source
procedures from PointMass projections of accepted Semantic State, even though
the transition had already captured the accepted Mass Field procedure list.
N-body now consumes those accepted procedures for both its direct evaluator and
the large-source Gravity Field path. Evolved target kinematics are carried into
matching procedure candidates for subsequent substeps and prediction; Field
radius/density and unmatched procedures remain unchanged. The Gravity Field
published by that transition is derived from the same source-procedure set.
This narrows the source-authority mismatch without deciding Field-only startup
or general Field/Semantic-State divergence: publication still enforces a
one-to-one identity set, and orbital classification/model selection plus the
Kepler evolution input remain PointMass-led under that invariant. The direct
small-source path still evaluates the procedures without sampling the derived
Field; direct-versus-indexed numerical equivalence remains an explicit open
question.

The change also exposed a command bug: when an accepted PointMass property was
edited during Kepler evolution, the coordinator retained the old fitted
elements and could replace the edit on the following tick. Physical participant
edits now invalidate the active Kepler fit before publishing the edit; explicit
orbital-element edits keep their dedicated path. The current source was
workspace-checked, but this pass intentionally adds no tests under the owner's
testing constraint.

## Runtime observation consistency — 30 December 2026

The cube inspector previously marked `SolidGeometry.center` and
`SolidGeometry.half_extent` editable even though the POC deliberately rejects
direct Semantic-State value commands; edits are routed through the owning Box
Field procedure. The snapshot now marks those values read-only, matching the
accepted command surface rather than offering controls that always fail.

The nested gravity path also exposed a trajectory mismatch. Accepted child
transitions receive interpolated and mapped parent Field procedures, a mapped
baseline, and a scale-local time step. The previous per-scale preview received
none of those and could classify a local pair as isolated when the accepted
transition included parent sources. The POC now omits future and ideal-orbit
paths for related child scales, retains recorded history, and reports that
future paths are unavailable. A lockstep multi-scale preview remains open; no
claim is made that the suppressed preview matches accepted child evolution.

## Runtime edit and view-contract cleanup — 30 December 2026

The PointMass command adapter previously ignored `realization_id`, so an
unsupported realization-scoped edit could silently become a logical
Phenomenon-wide edit. The POC now rejects that request; the cube path still
honors exact realization selection. Orbital-element edits previously prepared
and published through direct `App` access in the command module, while other
mass edits used `PocUniverseState`. Both now prepare through the state owner and
publish through one state-owned boundary, which records trajectory history
only after accepted publication.

The runtime workbench applied frame-submitted commands in order, but success
cleared the status of an earlier rejected command. A viewport edit in the same
frame could clear it too, and a rejected drag could resume a simulation that
had been running before the gesture. Frame command groups now preserve each
individual result, aggregate failures in session status, retain the prior
sequential/partial-application semantics, and resume after drag only on
successful application. Empty command groups leave the current status alone.

View-demand frustum clipping and depth-surface projection now share the same
near-plane constant, preventing residency culling and its rendered geometry
projection from drifting to different clipping planes. The separate large
grid-coordinate and view-far limits remain distinct because their roles differ.

Phenomenon property observations now expose distinct edit and creation
property-ID capabilities. The inspector uses the first to select editable
controls and the second when constructing Duplicate requests. This removes its
hardcoded exclusion of PointMass's derived `mass` property; displayed values
and type definitions are no longer treated as proof that an operation accepts
them. Current POC content advertises the same four basic properties for
PointMass edit/copy and center/extent for cube edit/copy. Broader per-operation
capabilities remain a workbench/Core contract question rather than an implicit
UI convention.

Definition validation previously built a local-only candidate while install
ran the related-scale Kernel as part of Field preparation. Validation and
runtime now share `Gravity.content::prepare_scale_fields`; the validator
supplies the same parent procedures, spacetime mappings, epoch, and startup
softening setting, then checks local samples on that candidate. Validation
and installation still prepare separate instances, so this guarantees one
composition algorithm and matching startup inputs, not object identity or
cached startup data. The separate all-bucket prepare-before-publish question
remains open: geometry installation still relies on validation to make its
publication path infallible. Existing PointMass/Semantic-State/Field authority
and orbital handoff questions are unchanged.

## Gravity Field procedure completeness — 30 December 2026

The POC Gravity Field exposes a typed list of baseline and spherical-source
procedures. Its sampling result also depends on the gravitational constant,
softening mode, and Barnes–Hut opening angle, which live on the Field
representation rather than in that procedure list. Current Field observation
projects the source procedures but not those settings. Therefore these
procedures are currently a source/contribution view, not a complete
reconstructable expression of the sampled Field. Whether those settings should
be represented as additional procedures or remain Field configuration is a
POC authoring decision; it should not be inferred from Core's access to both
samples and procedures. The runtime snapshot's flattened display values remain
an inspection projection, not the typed Field API.

`FieldInstance::replace_representation` likewise preserves only the logical
Field ID. It does not check compatible address/value types or equivalent
semantics; the caller owns that proof as part of the content-defined
transition. The method documentation now says this explicitly.

## Runtime preparation and observation shapes — 30 December 2026

Two internal positional result contracts were made explicit with named
members: the cube observation projection (Phenomena, geometry, Fields,
contributions, Semantic State) and depth-surface geometry preparation (packed
vertices, draw ranges, and depth encoding). Per-scale transition candidates
also have named scale, transition, and Field members, and the whole prepared
step names its scale candidates and next epoch. The cross-scale transition
calls the content-owned related-scale environment builder directly; a POC
runtime function that forwarded all arguments and the result unchanged was
removed. This is a readability and ownership clarification: Field/geometry
data and numerical behavior are unchanged, and the POC still owns when the
content Kernel output enters a transition. The paired prepared Field result
wrapper remains because it names the two Field candidates that publication
preflights together. The provider boundary parses a request's string Field ID
once, then carries `FieldId` through `RuntimeAccess`, the POC Field adapters,
and the ECS component comparison. Snapshot and command IDs remain strings
because they are currently part of display/command exchange shapes.

A POC/workbench lint pass also found repeated `iter().cloned().collect()`
copies of authored Box Field procedures, an unnecessary Field-ID string
round-trip at the POC adapter, redundant deref/borrow operations, a manual
default implementation, and source literals with inconsistent decimal digit
grouping. These were simplified without changing the domain algorithms. Solar
System ephemeris digits remain as published in the data table; the precision
lint is scoped off there rather than truncating source values to make the
warning disappear. High-arity transition/orbit and workbench composition
functions remain tracked for responsibility review: a number-of-arguments
lint alone is not a reason to create a catch-all context object.

The audit also found that the perspective aperture mask used an all-or-nothing
projection: one corner outside the parent near/far interval dropped the whole
mask, even though its triangles and LOD silhouette were clipped. Aperture
triangles now pass through the same depth-plane clipping used for surface
triangles before projection. This preserves the visible portion when a mapped
box crosses a clip plane and keeps its child aperture available during camera
entry/exit. No route, residency, LOD-threshold, or simulation policy changed.

A follow-up renderer review found that an empty pass-through chart could still
use the generic 0.1–1.1 perspective range for its descendants, clipping a
valid nested aperture outside that arbitrary interval. Empty groups now derive
their depth bounds from child aperture corners, while a chart with no usable
geometry or child aperture receives finite orthographic fallback bounds. This
keeps view-only chart transport numerically defined; it does not establish
full-traversal visual continuity or change simulation state.

The audit also traced unsupported view anchors: `service_view` leaves the last
valid cube residency in place if demand names a chart outside its retained
ancestry. This preserves the last usable representation during a failed route,
but cube observation still appends that residency in mixed-domain views. The
single-cube path is unaffected; whether inactive view-only residents stay
observable or are filtered per demand remains a presentation ownership choice.

## PointMass derived-mass consistency — 30 December 2026

The audit found that radius/density command edits changed the candidate body
inputs but retained its old `SphericalMass.total_mass`. Transition preparation
then classified those inputs and produced a matching Semantic State and Field
procedure, while related-scale preflight still read mass from the stale body
candidate. Candidate bodies are now normalized from classifier output before
relation validation and publication, and creation/edit parsing reuses the
Mass Field's checked total-mass calculation instead of duplicating its
equation. The invariant is specific to this POC's SphericalMass/PointMass
representation; it does not make Core responsible for derived domain values.

## Cube geometry rule is not a USF simulation Kernel — earlier checkpoint, superseded 30 December 2026

The cube's face/tile subdivision code was stored beside Gravity and evolution
Kernels, implemented Core's `Kernel` trait, and appeared in the authored Kernel
inventory. Its output, however, is temporary view-residency patch geometry;
it never proposes or publishes simulation state. That made the inventory's
mechanism meaning inaccurate and gave presentation preparation a USF Kernel
identity. At this checkpoint, the rule had been moved to `usf-content/geometry/`
as `CubeSurfacePartition`, and `CubeContent` no longer advertised it as a
simulation Kernel. That was followed by an incorrect placement in shared math.
The current correction is recorded in “Shared math versus authored content
math” below: Cube face identity and subdivision live with the authored Cube
unit, while runtime owns chart IDs and residency. The planar patch and its
finite mapping envelope remain distinct. This still does not establish
curved-surface partitioning or crack-free nested rendering.

## Canonical and resident chart identity ownership — 30 December 2026

The chart registry had one monotonically increasing allocator for both
canonical realization charts and temporary surface-patch charts. Since view
service allocated patch IDs from that registry, camera/frustum history could
change the ID assigned by a later canonical realization command. This crossed
presentation demand into canonical identity allocation even though patches
were not registered as canonical charts.

The POC now reserves the lower half of `SpatialChartId` for canonical
realizations and the upper half for view-resident patches. Authored root IDs
are checked against the canonical range; canonical allocation cannot cross
into the patch range. The patch allocator is owned by `CubeSurfaceResidency`,
keeps its high-water mark across residency replacement and clear, and prepares
candidate IDs locally before publishing the replacement residency. A full
Universe reset recreates both allocators, matching the existing run-local
identity lifetime. This removes view-service consumption of canonical IDs; it
does not make patch IDs stable across eviction, which remains a separate
inspection/persistence question in `docs/usf-todo.md`.

## Orbital Classifier input metadata — 30 December 2026

The generic mechanism-input audit also has a concrete orbital case.
`OrbitalClassifier::definition()` lists the Mass Field as an input, but the
classifier's executable input is a Field ID, a slice of `PointMassBody`
projections, and gravitational constant. It uses that Field ID to retain or
reset classification evidence; orbital calculations use the body projections
and constant, not a sampled or procedural Field value. This may mean the
metadata names provenance/association rather than a direct data dependency.
The contract currently does not distinguish those meanings, so no change to
the descriptor or execution signature is implied until that distinction is
settled. This is now called out beside the Mass Classifier and N-body
projection mismatch in `docs/usf-todo.md`.

## Single-realization creation path — 30 December 2026

The runtime's only cube creation caller wrapped one realization in a
`RealizationAddition`, a one-element vector, and a batch helper with no other
callers. That speculative batch path added three forwarding layers without
providing a second creation mode. It is now one `add_realization` operation:
resolve the Field and logical identity, prepare the realization and candidate
Field, then publish the accepted Field/Phenomenon/realization/Semantic-State
records. The preparation-before-publication order remains unchanged. This
removes the unsupported batch abstraction; a real multi-item authoring path
can introduce batching when its atomicity contract is defined.

## Validated scale order remains the tick order — 30 December 2026

The POC definition already stores validated scale domains in parent-before-
child order. Runtime installation copied that order into a resource, copied
the parent map again, and the tick sorted a second copy by recomputed ancestry
depth. The POC resource now names its list `gravity_scales` and keeps the
validated order; `transition_tick::prepare` consumes that slice directly.
This removes a duplicate topology snapshot and ordering implementation. It
does not redefine Universe scale ordering or generalize the POC's concrete
gravity transition.

## Observation follows the requested scale — 30 December 2026

The computed Field provider's `address: None` contract says “current
observation scale,” but the Default-selection path used a literal scale label
`0`. It now resolves from `UniverseSnapshot::selected_scale`, preserving an
explicit address and a `Specific` selection ahead of that fallback. Also,
`ScaleSelection::Specific` promises one exact label; the POC previously fell
back to its first domain when the label was malformed or unavailable. Such a
request now returns an empty snapshot with the requested label and an explicit
status instead of unrelated state. The gravity projection now receives the
resolved `PocScale` directly, so it cannot independently select a first-scale
fallback behind the observation owner.

View-only cube residency had the analogous stale-projection issue: a valid
demand whose chart anchor was outside the resident cube ancestry left old
patches visible. That path now clears those patches while keeping the
high-water mark for temporary patch IDs. These corrections keep observation
and presentation demand from silently substituting prior or first-scale data;
they do not affect accepted simulation state or tick cadence.

## POC transition errors describe the failed boundary — 30 December 2026

The POC-wide transition pipeline error was named `OrbitalTransitionError`,
although it also covered Field observation/publication, gravity-scale
relations, and the scheduled POC step. It is now `PocTransitionError` (the
module remains private, so this is not a public crate API change). More
importantly, invalid canonical/local time intervals, missing POC runtime state,
missing per-scale snapshot/transition/spacetime data, broken related-scale
constraints, actual candidate identity-set changes, and inconsistent accepted
participant values now report distinct causes instead of overloading
`CandidatePhenomenonSetChanged`. This preserves the existing prepare-then-
publish authority and changes failure diagnosis only. It does not resolve the
separate requirement that orbital Semantic State is currently mandatory for
the gravity transition.

The Core runtime method docs now call `sample_field` a numeric spatial
projection of a Field's address contract, rather than implying it accepts every
possible typed `Field::Address`. Field procedure snapshots are described as
the content-exposed inspection projection, not a promise that every typed
`Field::Procedures` is enumerable. No runtime exchange shape changed.

## Gravity content declarations and POC Field composition have separate owners — 30 December 2026

`Gravity.content.rs` declared the per-scale typed content buckets, but it also
contained the execution functions that instantiate the Mass Field, evaluate
the Gravity Field Kernel, and prepare a related-scale gravity environment.
Those functions now live in `src/runtime/transition_fields.rs`, where runtime
installation, definition validation, and transition preparation share one
composition path. `Gravity.content.rs` remains the owner of the authored
content types and their inventory. The Field and gravity Kernel equations did
not move, and no new registration layer was introduced. The content bucket is
still a closed gravity-specific POC composition; this change does not claim a
general composition contract.

## Accepted cube edit and creation atomicity — implementation update (30 December 2026)

Source review found two concrete mismatches at the accepted geometry boundary.
Editing a cube rebuilt its Box Field, Semantic State, and mesh but left the
matching `RuntimeCubeChart` bounds copied from the old procedure. Observation
and camera framing therefore described stale bounds after a valid edit. The
edit now prepares an updated topology candidate and publishes it alongside the
other accepted geometry values.

Cube creation previously incremented realization and chart allocators before
Field validation. A rejected creation could therefore consume hidden IDs and
change later accepted IDs. Creation now allocates and registers against a
private topology candidate; it publishes that candidate only after the next
Box Field is valid and the target representation is preflighted. This does
not alter the ID scheme or the canonical-versus-resident ID ranges.

The provider audit found a separate UI contract gap: generic Phenomenon point
and vector providers infer semantic roles from the order of observed 3D
properties, while Core snapshots expose no role metadata. The current POC
happens to serialize position before velocity. The workbench can let users
choose among observed properties, but its initial choice is not justified by
the Core contract. The checklist records this as an open metadata-versus-
explicit-selection decision; no Core API change was made.

## POC math ownership and first cross-domain uses — 30 December 2026

`usf-poc/src/math/` now owns its authoring types instead of re-exporting a
backend's vector/matrix API. Mathematical points and vectors are distinct:
geometry uses `Point3` for locations and `Vec3` for displacements, bounds,
mesh vertices, and chart positions; translation applies to points only. This
does not give a point a physical role or unit. Content still owns meanings
such as mass position, velocity, density, and gravity. The POC's
`src/spacetime.rs` remains its coordinate/kinematics integration contract and
uses the math-owned point type; authored scale mappings remain in content.

The framework's first non-shape consumers now include an affine scale mapping,
shared vector interpolation for related-scale procedure values, and a
bounded bisection routine used by Kepler content. The equation, valid domain,
bracket, and tolerances remain with the Kepler implementation. The
spherical-mass acceleration index also uses shared AABB point-distance logic;
its tree layout and gravity approximation remain content-owned. Matrix and
affine operations are authored APIs with no glam type leakage. These changes
demonstrate concrete breadth, not a finished math standard library: dimensions,
integration families, additional root solvers, spatial structures, and
function composition remain candidates pending real consumers.


## Shared math versus authored content math — boundary correction (30 December 2026)

`CubeSurfaceGrid` is cube-face topology and subdivision. Its geometric
calculations do not make it a general mathematical primitive, so it now lives
with the authored Cube unit at `usf-content/math/geometry/Cube.geometry.rs`.
Sphere's authored geometric unit sits beside it. The content module path makes
the distinction explicit: this is a family for concrete mathematical/content
models, not another list of physical-domain buckets.

The boundary is not “math versus geometry” or “abstract is reusable, concrete
is content.” `src/math` owns reusable numerical representations and operations
whose meaning does not depend on one authored object (points, vectors, bounds,
frusta, mesh data, and bounded grid addresses). `usf-content/math` owns named,
typed mathematical models and algorithms authored for a content concept, such
as Cube face identity and subdivision. A triangle, cube, or sphere is not
automatically foundational just because it has mathematical structure. Keep a
library item only when its operation is useful across concrete consumers; a
content model may use library primitives without being promoted into them.

This is a placement rule, not a call to build a broad math framework. The
current cube proof justifies shared bounds/frustum/mesh operations and the
Cube-specific surface address/refinement. Runtime still owns scale/chart
context, patch IDs, ancestry retention, and residency. The spherical-mass
index has its own mass-specific octree and aggregates. Do not unify these
structures until a concrete second consumer needs the same address, split,
traversal, or update semantics.

## Mesh capabilities expose geometry without turning partitions into Phenomena — 30 December 2026

The POC now has two focused authored units in `usf-content/capabilities/`.
`Mesh.capability.rs` defines a reusable `Mesh` ECS component wrapping the
math-owned `TriangleMesh3`; the vertices and index topology are no longer
duplicated in Cube-specific component storage. `MeshPartition.capability.rs`
defines an operation contract and `MeshPartition<Address>` result for finite,
addressable regions mapped into a parent chart. The authored Cube unit in
`usf-content/math/geometry/` implements that contract with Cube-face
subdivision and address rules; runtime supplies the frustum and adjacent scale
ratio, then owns chart identity and residency.

This gives `usf-content` meaningful reusable units without making it a copy of
the generic math inventory. A returned partition remains geometric data; it
does not imply a new Phenomenon, Semantic State, or durable subregion. Such a
meaning would require authored identity and lifecycle. The use of “capability”
here names an available representation/operation, while “mechanism” remains
an unresolved broader USF term; do not silently assume every capability is a
Kernel or that a capability must be an ECS entity. Sphere has geometric data
but no mesh-partition implementation yet, so the content inventory remains
deliberately evidence-based rather than padded with placeholder units.

## Scale charts are the digital spatial representation — correction (30 December 2026)

The current acceptance-gate wording under-described the reason for bounded
local coordinates. This is not primarily numerical hygiene. The scale-chart
structure is how this POC can represent a spatial extent whose full span has
no useful single-chart digital coordinate representation. Each chart gives
its values a local numeric meaning, while explicit region mappings connect
those values across scales. A finer chart encodes a bounded part of the parent
with finer representational room; it does not replace the parent's coverage.
The represented object is the coherent hierarchy of local values and mappings,
not an enormous coordinate that all charts share.

There is a second correction to the same cube design. Mesh subdivisions are
not automatically Phenomena, but a content-defined finer-scale subregion is a
new scale-local Phenomenon with its own ID and parent relation. The prior
statement that every patch reuses the one root Phenomenon was too broad. Cube
content must distinguish geometric tessellation from semantic region
structure. Frustum demand can request preparation/residency of known regions;
it must not choose whether those regions canonically exist. The S+35→S-35
proof therefore needs both a math representation path and a content-owned
region/identity path. The current root-plus-view-patches implementation does
not yet prove either end-to-end.

Current source evidence: `CubeSurfaceAddress` is a nested integer path of
face/row/column cells, so region identity can be represented without encoding
the whole cube in one ever-growing floating-point coordinate. `ScaleSpacetime`
supplies per-chart physical unit meaning. The runtime currently uses the
adjacent unit ratio and creates only demanded chart/mesh residency. That is a
plausible spatial encoding, but it does not yet carry a canonical scale-local
Phenomenon identity or parent relation for each meaningful region.

The common math/content boundary was tightened during the current migration:
`TriangleMesh3` remains a generic digital mesh value, while the eight-vertex,
twelve-triangle cuboid construction lives with `CubeGeometry` in
`usf-content/math/geometry/Cube.geometry.rs`. The common `Cuboid3` wrapper and
its one-consumer mesh constructor were removed. The current proof does not yet
justify a reusable box-solid abstraction; add one only when a second concrete
content consumer needs the same representation and operations.

One identity gap is now concrete. `CubeSurfaceAddress` can distinguish
arbitrarily deep face/tile paths, while Core `PhenomenonId` is a single `u64`.
Deriving IDs by hashing an address is not collision-free; allocating them as
regions are first observed makes IDs depend on frustum/service order. The
current implementation avoids both choices because patches are view residency,
not canonical region Phenomena. Before meaningful subregions become such
Phenomena, their stable identity must be represented by a collision-free
content key or supported by a revised Core identity contract. This pressure
comes directly from the cube proof; it is not a request for a general math or
registry framework.

`BoxProcedure` and accepted `SolidGeometry` keep exact `Aabb3` bounds; their
point addresses and vectors are typed separately. The cube proof's active
partition path is the authored Cube surface address/refinement plus shared
`Frustum3` and oriented-region operations. A generic volumetric `Grid3` was
prototyped, but removed because the cube's active surface path does not consume
it. Revisit that utility only when an authored content unit needs volumetric
partitioning. The current cube service still creates view-resident patch
charts rather than canonical scale-local Phenomena with authored region IDs.

This proof is spatial only. It does not show how temperature, pressure,
magnetic/electric values, or other quantities obtain a digital representation
whose useful range and resolution vary by scale. That is a later math
framework pressure, not a reason to stuff physical laws into the chart or
geometry layer. Likewise, the POC's local-time mapping is separate from
spatial encoding and must not silently alter Bevy's outer tick cadence.
