# USF POC invariants

These are content-specific rules for the POC's current scenarios. They are not
universal policies imposed by USF Core or USF ECS.

## Authoring and representation

- `usf-content/` owns the POC's Field procedures, Classifiers, Semantic-State
  values, Phenomenon kinds, Kernels, and Universe composition. The Universe
  composes typed content groups; it does not store a parallel initial
  PointMass state collection.
- The default two-mass scenario's startup bodies are explicit
  `SphericalMassCreation` inputs. Each
  pairs authored Phenomenon metadata with a Mass Field procedure; the Mass
  Classifier derives accepted SphericalMass Semantic State from that
  procedure, and the POC materializes the Phenomenon from the accepted result.
  The procedure remains a Field representation, not a Phenomenon container.
- `PocFields::mass` can also contain Field-originating procedures without an
  explicit rich creation. The Mass Classifier works from the procedure, never
  from raster samples. This is the POC's chosen recognition input, not a
  prohibition on sampling-based classifiers elsewhere.
- Phenomenon names are authored metadata carried by `PhenomenonName`; they are
  not inferred from Field data or synthesized from the stable identity for
  named startup objects.
- `PocScenario` owns the typed scenario catalog. The two-mass demonstration
  remains the default; `SolarSystem` is a second POC-authored scenario, not a
  workbench fixture. The generic workbench receives factories, not POC body
  records.
- Each starting composition is authored in its own `*.scenario.rs` content
  module and explicitly calls `PocUniverseDefinition::from_content`. The
  Universe definition has no implicit `Default` scene or scenario-specific
  convenience constructor; scenario data and stable initial IDs belong to the
  scenario that owns them.
- The Solar System scenario stores 36 named spherical-mass creations from a
  pinned same-epoch JPL state-vector import. Its units are AU, days, and
  solar-mass ratios; the source/query and physical-value provenance are
  recorded in `docs/usf-solar-system-scenario.md`.
- The ordinary two-mass and Solar System scenarios each use `POC_SCALE`; the
  separate `NestedEarthMoon` scenario declares a parent and child scale. Scale
  labels are content-owned and are not an implicit Core range or runtime loop
  index.
- The nested Earth–Moon scenario's parent scale contains the Sun and one
  aggregate Phenomenon; the child scale contains Earth and Moon relative to
  the aggregate barycentre. The aggregate's identity and the child member set
  are one explicit `PocGravityScaleRelation` in `usf-content/relations/GravityScaleRelation.relation.rs`. Geometry relations are separate types. Definition construction rejects an
  aggregate whose total mass, child mass-weighted centre, or centre velocity
  disagrees with that relation. The runtime checks the same relation before
  publishing every candidate transition. Mass comparisons are relative to the
  compared group mass, not to an arbitrary unit-sized floor. This is a coarse
  mass representation, not a second copy of either child body.
- The nested scenario uses AU/day at the parent and km per local second at
  the child. The child's local clock is quadratic in canonical time: its rate
  starts at 2× after unit conversion and increases by 1% per 200 canonical
  days. Every host tick integrates two local substeps whose durations are
  evaluated from the clock map, rather than assuming a constant rate. The
  local gravity constant remains calibrated to ordinary seconds. This is an
  authored Newtonian coordinate-time mapping, not relativistic proper time or
  a claim about physical time dilation.
- The standalone H³ experiment represents a 3D point on the upper hyperboloid
  `-t² + x² + y² + z² = -L²`; four ambient coordinates do not mean four
  physical spatial dimensions. Velocities and accelerations must remain
  tangent to that surface. Its point-mass Field uses geodesic distance and the
  `Gm / (L² sinh²(d/L))` law, and its Kernel uses tangent kicks, an exponential
  map, and parallel transport. The exponential map reconstructs the upper
  sheet's time-like coordinate from spatial coordinates to remove roundoff
  drift from the hyperboloid constraint. The symmetric pair's circular
  solution is linearly stable only for `r/L < atanh(1/√3)` under this law.
  This experiment is not installed into the Bevy runtime, does not yet compose
  with the nested Euclidean domains, and does not provide an H³ classifier or
  workbench observation. Its Gravity Field rejects a non-finite or negative
  gravitational constant even when the procedure set is empty.
- The child's Gravity Field imports other parent mass procedures in child-local
  coordinates and retains their source scale in each related influence. It
  excludes the parent aggregate itself. The POC samples the imported parent
  field at the aggregate origin and at the related child members. Its
  comoving-frame baseline removes both the origin's bulk acceleration and the
  members' mass-weighted mean differential tide. Child members retain the
  differential tide around zero net group acceleration, so the detail
  barycentre remains on its declared parent relation. This is a first-order
  comoving approximation: it does not feed the finite-size group's tidal
  backreaction into the parent aggregate. These procedures are not inserted
  into the child's Mass Field or Phenomena.
- The child's detail frame has a content-authored, fixed, right-handed
  orthonormal basis relative to its aggregate. Parent sources are converted
  through that basis. This relation is still a rigid Euclidean chart: it has
  no spatial curvature, time-varying rotation, or nonlinear spatial map.
- The nonlinear child clock changes the rate at which the child Newtonian
  solver advances. Imported parent source positions and velocities are mapped
  at canonical substep times, but the POC does not transform accelerations
  through the full time-map chain rule or claim that both scales are
  coordinate descriptions of one exact physical trajectory. That stronger
  cross-scale dynamics contract remains open.
- After each child substep, the related member set is projected back onto its
  declared zero barycentre and barycentre velocity. The projection removes
  common translation and corrects accumulated floating-point drift; it does
  not alter relative member coordinates except for solving one anchor member
  from the others to close the weighted sum. Candidate publication still
  checks the mapped relation before any accepted state is written.
- The aggregate is represented by a spherical finite-radius procedure whose
  far-field behavior matches a monopole outside its orbital envelope. Samples
  inside that envelope are a coarse approximation, not the resolved Earth–Moon
  density distribution.
- A Mass procedure remains distinct from both its accepted SphericalMass
  Semantic State and its PointMass Phenomenon manifestation. For this POC, a
  logical Phenomenon identity is allocated when a procedure is authored, even
  if its entity has not yet been materialized. The same identity lets the
  classifier result and eventual manifestation stay linked; it does not mean
  that the Field contains a Phenomenon. A more general contribution identity
  and relation are deferred until content needs one procedure to have an
  independent or many-to-many lifecycle.
- The Core `Field` contract exposes sampling and a borrow of the Field's typed
  procedure representation as peer operations. Core does not require that
  representation to be a finite enumerable list. Current POC Fields use typed
  `Vec` procedure sets. The Mass Field and Gravity Field each expose their
  complete current procedure set. Their root baselines are typed procedures,
  not hidden sampler configuration: zero-density for Mass and zero acceleration
  for Gravity. The POC Mass Classifier recognizes only `UniformSphere`
  procedures. The Gravity Kernel copies those spherical procedures and rejects
  a nonzero uniform-density baseline because this gravity model has no finite
  domain or rule for turning that background into gravitational influence.
  For each current POC Field, the exposed procedure set is the
  canonical description of that Field's current content; `sample` evaluates
  those procedures directly or through an acceleration structure built from
  that same set. A derived index must be prepared from the candidate procedures
  before the matching Field representation is accepted. Any approximation is
  part of that Field's declared model: Mass density sampling remains exact,
  while Gravity sampling uses exact direct interactions through 64 spherical
  sources and Barnes–Hut aggregation for distant cells above that threshold.
  This is a POC content invariant, not a Core requirement that it understand or
  execute opaque procedure types.
- The current POC has no temporary, unbacked runtime Field input. A
  `UniformSphere` procedure is accepted state synchronized with its
  `SphericalMass` Semantic State and PointMass manifestation; its removal is
  accepted through the same POC transition. The Gravity Field's spherical
  procedures are derived from that accepted Mass procedure set and rebuilt
  with each prepared Field representation. Temporary influence lifetimes
  remain an open requirement for future content, not an implicit property of
  the current procedures.
- Gravity consumes Mass Field procedures and derives a continuous acceleration
  Field. No visualization grid is simulation state or an input to its physics.
- The POC exposes distinct authored gravity mechanisms for distinct jobs:
  `GravityKernel` derives the acceleration Field, `NBodyGravityKernel` prepares
  softened Newtonian velocity-Verlet candidates, and
  `KeplerPairEvolutionKernel` advances an accepted elliptic pair analytically;
  `ScaleGravityKernel` maps parent-scale procedures into a detail Gravity
  Field's local chart. The orbital coordinator decides whether the pair regime
  still applies; these Kernels prepare results and never publish accepted
  state. Their settings and assumptions are not one universal gravity model.
  Initial Field derivation reads the coordinator's initial active model, so
  startup and later candidate preparation use the same selected-regime source.
  Shared `GravitySettings` and `GravityError` are owned by the POC's
  `Gravity.model.rs` content unit, not by `GravityKernel`; `Gravity.field.rs`
  and the other mechanisms can use that domain contract without depending on
  one particular mechanism module. Related-scale frame sampling stays beside
  `ScaleGravityKernel`, which is its only consumer.
  Each `PocGravityScaleContent` also owns the typed `PocGravityKernels` used
  by its transition and Field preparation. The coordinator may select among
  those composed evolution mechanisms from classification and source-set
  evidence, but descriptors in `DefinitionInventory` are not themselves a
  runtime selection or an authority to publish. Runtime observations expose
  the selected evolution Kernel definition ID separately from that inventory.
  The current scheduled gravity transition is still orbital-specific: every
  gravity scale requires an `OrbitalSemanticStateInstance`, and
  `PocTransitionState` owns an `OrbitalCoordinator`. N-body evolution cannot
  currently run as an independent gravity mechanism without that orbital
  state. The POC therefore has authored Kernel values but not yet a general
  mechanism-composition/transition contract.
- Core remains ECS-independent. POC uses `usf_ecs` and `usf_app`; the runtime
  workbench does not author POC definitions or advance the physics tick, but
  its view demand may request POC-owned materialization of accepted Phenomena,
  Semantic State, Field procedures, relationships, and mappings. Observation
  itself is read-only; view servicing is a separate state-changing request.

## Geometry generation and presentation in the POC Universe

- The POC has one `PocUniverseDefinition`, `PocUniverseState`, and Bevy `App`.
  `PocContent.scale_domains` owns shared scale ancestry and spacetime mappings;
  `PocContent.gravity_scale_relations` names gravity aggregate/detail mappings;
  its optional `geometry: CubeContent` bucket owns cube realizations, geometry
  relations, chart mappings, and recursive generation rules. Geometry-only
  scales do not install gravity transition resources or gravity schedules.
  This composition is closed and POC-specific: `PocContent` has concrete
  gravity and geometry fields, and validation/runtime installation branch on
  them. Adding another independent domain currently requires changing the
  composition and its POC integration paths; the module layout alone does not
  provide open-ended content registration.
- A view demand supplies a local chart anchor and frustum planes. The POC host
  maps those planes into each parent realization's chart; the authored
  `CubeFaceGenerationKernel` first defines the complete six-face candidate set,
  then its separate domain query decides which regions intersect that demand.
  The host owns work budgeting, deterministic identity, and ECS materialization.
  The frustum is input to a content mechanism, not a universal Core or
  workbench generation rule. Materialization still changes accepted ECS state;
  this does not establish view-independent recursive Field truth.
- A non-composite observation resolves one POC scale for all authored content
  buckets. The reported spatial extent encloses all participating content in
  that scale's local chart; an All-scales observation does not merge extents
  across distinct charts.
- Computed Field sampling carries an optional spatial-chart identity. The
  geometry Box Field requires an exact chart and only evaluates procedures in
  that chart; equal local coordinates in other charts do not contribute.
  Mass and Gravity Fields use scale-local coordinates that do not currently
  require a separate chart identity.
- A chart anchor identifies a declared spatial chart and need not identify a
  physical realization. Chart definitions own optional local bounds, and chart
  mappings own coordinate conversion independently of geometry. If a chart is
  removed, workbench reconciliation must choose a surviving chart and reframe
  before publishing another demand; it must not reinterpret stale planes in a
  different chart. Composite chart anchors are only published for All scales.
- Every generated realization is exactly one authored adjacent-scale step
  below its parent and carries a mapping into that parent's local chart. In
  Ordinary Fractal, S+35…S+1 currently provide chart/mapping ancestry above
  the S0 generation root; they do not have pass-through Phenomenon, Field,
  Semantic-State, or generation steps. Recursive generation proceeds from S0
  toward finer scales. Chart ancestry is therefore present, but a top-down
  pass-through world-generation chain is not yet demonstrated.
- Canonical generated-world identity/history and view-specific service/cache
  state are separate ECS resources. The former owns accepted generated paths,
  suppression, and edits; the latter owns the visible-set projection, pending
  view sweep, and scheduling cursor. View servicing does not advance the
  simulation tick. Invalid demand is ignored without changing the last
  accepted visible set. Once materialized,
  Phenomena, Semantic State, Field procedures, relationships, and mappings are
  accepted run-local POC state and remain present when they leave the view;
  moving the camera cannot delete them. However, the current Field and
  Semantic-State projections contain only branches already materialized by
  prior view demand. An unvisited region is therefore not yet represented in
  those ECS facts, and the total generation ceiling makes visitation order
  affect which branches can materialize. The recursive Kernel defines a
  deterministic recipe, but this is not yet a camera-history-independent
  query over the complete procedural Field. Reset returns to the authored
  initial definition; generated state is not persisted across reset or process
  restart.
- A repeated, identical view demand with unchanged POC generation and
  presentation state is a no-op after its visible generation work settles.
  Accepted edits and visible-set changes invalidate that no-op condition. This avoids rebuilding
  the observation and rescanning a settled view on every repaint. The service
  cache check precedes construction of its temporary ECS lookup index. When a
  pass budget truncates visible work, round-robin scheduling gives later
  expandable parents a turn on a subsequent service pass. A demand keeps
  per-demand sweep progress until one complete expandable-inventory pass has
  been considered; otherwise a no-op view larger than the budget could never
  settle after the cursor wrapped.
- Expandable parents are durable work inventory, not queue entries competing
  with their child tasks for a fixed number of frontier slots. The content's
  generated-realization limit bounds canonical generated realizations for the
  run. Candidate
  parent tasks are selected from the expandable inventory by a round-robin
  cursor before view transformation and child planning; a new demand starts at
  its nearest expandable chart ancestor so unrelated earlier IDs do not delay
  the active view's direct refinement. The pass budget bounds parent tasks.
  Per-demand progress records the number of unvisited inventory entries, so a
  no-op view can settle after one complete sweep even when the inventory is
  larger than one budget. Building the temporary ECS
  index still scales with generated content. If the run's generation limit is
  full, demanded children remain ungenerated and the limit does not free when
  they leave view. The unchanged view may cache that no-op result because
  accepted generation or visible-set changes invalidate the key.
  A saturated unchanged view may be cached immediately because no remaining
  run-local generation slot can admit children. Otherwise, an unchanged view is
  cached only after its complete inventory sweep has been considered.
- An explicit runtime removal of generated content removes that canonical
  subtree and records a run-local suppression so the parent recipe does not
  silently undo the user's command. Reset rebuilds generation state and clears
  these runtime suppressions along with other run-local mutations. Seed-derived
  IDs remain associated with their parent/scale/face path for the run; if
  another path hashes to an issued identity, materialization fails instead of
  silently reusing identity.
- A geometry edit stages the final edited Box Field, mesh, and classified
  Semantic State before publishing. Editing a parent invalidates its generated
  descendants so the authored recipe can rebuild them from the new geometry;
  the edit is rejected if a descendant has its own accepted runtime edit. This
  is an explicit content mutation, distinct from leaving the viewport.
- One parent expansion stages all admitted child procedures and rebuilds its
  scale's Box Field once before publishing the matching Phenomena, realizations,
  and accepted geometry Semantic States. Child relationships and chart mappings
  are added in the same exclusive POC transition. Face-child placement is
  relative to the parent's current local center so an accepted parent-center
  edit does not regenerate its children around the chart origin. The authored
  Kernel owns the placement and intersection rule; the runtime owns allocation,
  preflight, and publication.
- Mutable geometry relations and spatial chart mappings are owned by the POC
  ECS `CubeRuntimeTopology` resource. Logical Phenomenon identity allocation
  belongs to the single `PocUniverseState` and starts after all authored POC
  Phenomena; realization identity allocation remains in geometry topology.
  These records are POC data in a resource, not `usf_ecs::Relationship`
  components between their participating entities; consistency and cleanup
  are performed by POC transition code.
  Authored `CubeContent` is startup/reset input; runtime edits do not mutate
  that content. Initial installation and live realization creation share
  one preparation path for classification, accepted geometry Semantic State,
  realization component, debug name, and mesh.
- View demand is published only when a visible visualization provider declares
  that it needs spatial realization. A coordinate frame by itself does not
  trigger cube generation. The provider declaration is a workbench request
  capability; the cube POC still interprets the frustum against its own recipe.
- A runtime-created cube is an independent authored placement for the active
  run. It does not silently become a recursive-generation root; recursive
  expansion is rooted in the content-declared `CubeGenerationConfig` entry.
- All-scales navigation enters a finer chart only when the viewport center ray
  intersects a direct child mapping. If no region lies on that ray, a zoom
  request leaves the observer in the current chart rather than picking an
  unrelated nearest child.
- This is a cube-specific, bounded generation demonstration. It is not yet a
  general spatial index, generic chunk loader, persistent world-state contract,
  or fully Bevy-system-owned transition. The POC host still prepares candidate
  children and applies accepted entity/relation/Field changes after Bevy
  schedule selection.

## Accepted state and authority

- The POC's mass-state projection is deliberate: accepted `SphericalMass`
  Semantic State is the source used by gravity evolution. `PointMass` ECS
  components and the analytical Mass/Gravity Field representations are
  materialized from accepted semantic values in the same prepared transition;
  they are not independent writers of mass state.
  A temporary probe after 1,000 Solar System transitions found exact agreement
  for all 36 identities' position, velocity, radius, and density across the
  accepted semantic values, Mass procedures, and exposed PointMass values.
  This is evidence for the current one-writer POC path, not a Core-wide
  guarantee.
- The current source-to-result paths preserve different information:

  | Origin | Accepted path | Preserved | Not inferred |
  | --- | --- | --- | --- |
  | Rich `SphericalMassCreation` | Mass procedure → Mass Classifier → accepted `SphericalMass` → PointMass manifestation and Fields | Authored name, logical ID, position, velocity, radius, density; total mass is derived | Other objects, relationships, or identity from sampled values |
  | Field-originating mass procedure | Procedure → Mass Classifier → accepted `SphericalMass` → PointMass manifestation and Fields | Preallocated logical ID and procedure values | Canonical name or history; a generic display label is only a fallback |
  | PointMass property command | Candidate Phenomenon values → Mass Classifier → one accepted transition | Logical ID and existing authored name; accepted physical values are synchronized to procedure and Field representations | Any untouched property or external relation |
  | Orbital Semantic-State edit or evolution | Orbital coordinator/kernel → candidate spherical-mass Semantic State → PointMass and Fields | PointMass identities; radius/density and name remain with each body while positions/velocities evolve | A fitted orbit is never treated as measured physical truth |
  | PointMass removal | POC transition → matching procedure and spherical-mass Semantic State removal | Unrelated bodies and the durable Field baseline | Any retained object identity after removal |
  | Scenario reset | Selected `PocUniverseDefinition` → fresh installation | Authored startup state and scenario names | Runtime edits or removals made after installation |

- Field sampling is an observation of a value at an address. It does not
  reveal which procedures produced that value, the procedure identities, or
  names. This POC's mass classifier consumes typed procedures directly; the
  viewport's sampling or rendering does not construct them.
- A batch Field observation resolves one installed Field representation and
  samples every validated address from that accepted representation. Unknown
  Fields and unavailable Field instances are errors; a known Field may still
  return `None` for an address with no value.
- Orbital classification may revise from `EllipticPair` to
  `GravitationalTrajectory` when the selected pair ceases to be isolated. The
  coordinator first computes the replacement N-body state, then publishes the
  new classification with it. Invalid required mass work is an error; an
  explicit remove is a valid accepted retraction that deletes the linked
  procedure, Semantic State, and Phenomenon together. Required bootstrap or
  scheduled work cannot silently remain pending across ticks.
- Initial recognition, accepted SphericalMass Semantic-State installation, and
  PointMass materialization complete during Universe installation. No required
  bootstrap recognition is deferred across ticks. An invalid required scene
  fails installation, and an invalid scheduled transition panics rather than
  leaving a silently stalled simulation.
- Gravity Universe installation prepares every scale's classifications and
  Field instances, including related-scale gravity, before inserting resources
  or spawning entities. Geometry installation is not yet covered by that
  guarantee: `host_install::install` registers resources, spawns logical
  Phenomena, then classifies realizations and installs each Box Field while
  mutating the fresh private App. Its current classifier is infallible, and a
  failed `create_runtime` does not return the App, but this is not a
  prepare-all-domains-before-publish contract. Parent-scale gravity lookup
  reads authored procedures, not partially installed ECS state.
- The public `UniverseComposition::install` implementation for
  `PocUniverseDefinition` only installs gravity content. The actual
  `PocUniverseState::create_runtime` path must separately call geometry
  installation afterward. A geometry-only caller of the public composition
  contract receives a World with the seed but without its authored geometry;
  therefore the public trait contract and the complete POC host-construction
  path are not equivalent today.
- The accepted SphericalMass Semantic State is the POC's source for the live
  spherical values. `PointMassBody` is a temporary algorithm/observation
  projection, not a second authoritative collection.
- At tick start, accepted mass Semantic State, orbital Semantic State, and
  Mass Field procedures are gathered in one read-only ECS pass. The transition
  passes those snapshots to `runtime::transition_tick::prepare`, which works
  only with POC data and prepares the complete cross-scale candidate set
  without access to the ECS World. The schedule adapter publishes none of the
  candidates until the existing POC publication path has validated the whole
  transition. The ECS composition resource stores only scale topology and
  spacetime metadata needed by execution; it does not retain a second clone of
  the authored per-scale content. Command-driven edits still have a separate
  preparation path and must preserve the same cross-scale invariants.
- One POC transition prepares per-identity mass Upsert/Remove changes. Each
  Upsert carries its accepted Semantic-State value and matching Field
  procedure; the Phenomenon bundle is derived from that accepted value. The
  transition applies those changes to the accepted Field procedure set, checks
  target entities and components before the first write, then publishes under
  exclusive World access. Up to 64 spherical procedures use exact direct
  evaluation: for this size, source preparation and batch sampling avoid the
  setup and traversal cost of an octree. When the evolving Phenomena are also
  the complete source set and their spheres do not overlap, the gravity Kernel
  evaluates each unordered pair once and applies the resulting mass-scaled
  accelerations to both bodies. Overlapping spheres or distinct source/target
  sets use the directed exact sphere law. Larger sets use a spatial octree,
  with exact sphere procedures for nearby interactions and Barnes–Hut
  monopoles for distant cells. Crowded local leaves still use direct
  evaluation, and degenerate distributions can degrade toward a full scan.
  The 64-source crossover is POC implementation tuning, not a Core contract.
- The nested scenario prepares candidates for both scales before publishing
  either. It checks aggregate/member total mass and that the mapped child
  barycentre and barycentric velocity remain at the parent-relative origin at
  the shared canonical epoch. A relation-breaking live edit is rejected before
  accepted state changes. A parent-source edit rebuilds the dependent child
  Gravity Field in the same command path; a later tick must not be relied on
  to repair a stale cross-scale Field.
- Parent trajectories are linearly interpolated between their accepted start
  and candidate end for child substep forcing. The related-scale Kernel
  subtracts the mass-weighted mean external differential acceleration of the
  declared members, not only acceleration at the aggregate origin; otherwise
  tidal forcing would move the child barycentre and cause its relation check
  to reject an otherwise valid transition. This is the current bounded
  coupling approximation; it is not a high-accuracy arbitrary-frame or
  arbitrary-scale integrator.
- Any accepted PointMass, including one initially authored by the scenario,
  can be removed. Removing it also removes its matching procedure and
  Semantic State in that same transition; scenario membership is not
  permanence.
- Reset recreates the active scenario's definition. Selecting another
  scenario replaces the host state with a newly constructed POC state and
  clears scenario-local workbench selection; it does not mutate the loaded
  scenario definition.
- When a runtime command edits a PointMass property, the POC resolves the edit
  through the associated accepted SphericalMass value and publishes all
  resulting representations together.
- Field procedure inspection is read-only. The Core runtime contract exposes
  procedure identities and values; it does not encode source-Phenomenon
  membership or let the workbench independently toggle Field membership.
- Orbital classification remains separate from physical evolution. Entering or
  leaving an orbital model must preserve the current accepted position and
  velocity rather than snapping bodies to fitted geometry.
  The accepted orbital classification is the Semantic State; classifier
  diagnostics and simulation-segment provenance stay in coordinator state.
  A perturbation ratio is present only after the POC evaluates it for a pair;
  a multi-body trajectory with no selected pair reports the metric as not
  evaluated rather than claiming a measured zero.
  A temporary probe of the default two-mass scenario observed an accepted pair
  classification on tick 3; over the first 100 transitions, the largest
  per-step position-coordinate change was `0.005` and velocity-coordinate
  change was `0.002499612`. These are observed values for this scenario, not
  general tolerances.

## Deliberate limits

- This Mass Classifier recognizes the POC's typed uniform-sphere procedure in
  one transition. It does not claim general recognition of arbitrary scalar
  Fields, and the POC does not yet define a general procedure-composition or
  mechanism scheduling protocol.
- The current POC has a bounded two-scale nested Newtonian/time-mapping proof
  in addition to the one-scale two-mass and Solar System scenarios. Its child
  clock is nonlinear in canonical time, while its spatial relation remains a
  fixed Euclidean chart and its gravity remains Newtonian. It does not provide
  non-Euclidean metric geometry, nonlinear spatial maps, or fine-scale
  catch-up. It also
  does not establish a universal rule that every Semantic State must be
  classification-shaped or that Classifiers are the only way Semantic State
  may arise.
- Content owns domain correctness and the choice of which procedures are
  recognized or materialized. Core provides identity values, the outer
  Universe instantiate/step/reset contract, Field sampling, and backend-free
  runtime exchange. It does not define participant-level creation, revision,
  invalidation, or removal lifecycle, and it does not guarantee that
  content-authored relationships describe a coherent Universe.

These statements record the invariants this implementation intends to keep.
They are not a request to add a test for every bullet.
