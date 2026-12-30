# USF POC invariants

These are content-specific rules for the POC's current scenarios. They are not
universal policies imposed by USF Core or USF ECS.

## Authoring and representation

- The cube Field's `BoxProcedure` and accepted `SolidGeometry` Semantic State
  carry an `Aabb3` as the exact local representation. Their Field address is a
  chart-qualified `Point3`; displacement and half-size values use `Vec3`.
  Center/half-size arrays are produced only when the runtime observation
  boundary projects state into the current workbench snapshot format.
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
- The current spherical-mass transition requires one Mass Field procedure,
  one accepted SphericalMass Semantic State, and one PointMass manifestation
  per logical identity. `ecs_integration::publish::preflight` validates those
  sets before publication. This is a POC gravity invariant, not a Core Field
  cardinality rule; independent or multiple contributions remain unmodeled.
- Before any cross-scale relation validation, the candidate PointMass body
  state must use the Mass Classifier's accepted `SphericalMass` output,
  including its derived total mass. Radius/density edits and ordinary evolution
  therefore validate, publish, and rebuild the Mass Field from one normalized
  candidate value.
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
  workbench does not author POC definitions or advance the physics tick. For
  this geometry proof, view demand updates presentation residency only;
  observation itself is read-only.

## Current one-cube geometry proof

- The active geometry scenario contains one canonical cube at S+35 and a
  declared adjacent scale chain down through S-35. It does not author the
  former ordinary, fractal, or attached-cube scenarios.
- `usf_content::math::geometry::cube::CubeSurfaceGrid` divides each cube
  face into stable surface patches. The subdivision count is an input to the geometry
  algorithm; the runtime currently chooses 10×10 patches. The algorithm is
  not a USF simulation Kernel: its patches are neither Phenomena, Semantic
  States, nor Field procedures. Runtime maps selected patches into parent
  charts and never inserts them into accepted simulation state.
- Scale-chart mappings are the spatial digital representation, not merely a
  numeric safety technique: local geometry and explicit region mappings
  collectively encode the larger extent. The current runtime still has only
  one canonical Cube Phenomenon and surface-only view patches. A meaningful
  finer-scale subregion must become a new scale-local Phenomenon/Entity with
  authored parentage; current surface patches do not do that yet.
- The Bevy-owned `CubeSurfaceResidency` stores the active surface patch charts
  and their parent mappings. Servicing a valid frustum demand may update this
  presentation resource only. It cannot change canonical Phenomenon, Semantic
  State, or Field membership and does not advance the Universe tick. Patch
  geometry is derived from the accepted root Box procedure, so accepted edits
  are reflected; if the root realization or its procedure is removed, residency
  is cleared rather than showing stale geometry. An identical consecutive
  `ViewDemand` is a no-op; changed demand rebuilds only the active chart's
  retained ancestry plus demanded child patches, not a clone of the full old
  residency set.
- Only the root chart currently has a Box procedure. Other scale-local Box
  Fields are empty, and there is no detailed Field/Semantic-State/Phenomenon
  chain at every scale. The proof currently addresses nested geometric
  presentation, not general multi-scale physical world generation.
- The service prepares one adjacent finer chart layer for the active chart;
  it does not build the full possible surface tree. Resident chart mappings
  remain observable even when their geometry is below the selected scale floor,
  allowing the workbench to enter the next chart.
- Chart navigation and surface projection consume the same affine mapping. A
  perspective observer's position, heading, and up direction must all be
  expressed in the active chart; storing yaw and pitch alone loses roll when a
  face chart rotates its local axes. Cube face bases are right-handed
  (`u × v` points outward), and the workbench retains transformed up direction
  as camera roll. Repeatedly transforming an ever-growing offset is not a
  valid full-range navigation strategy: active-chart camera, demand, and cull
  coordinates must remain bounded while semantic zoom re-expresses observer
  intent at each aperture. Current navigation rebases around the entered
  aperture in each destination chart rather than repeatedly scaling the prior
  camera offset/range. This is the intended bounded-observer strategy; numeric
  bounds and interactive continuity across the complete 70-transition path
  remain unverified.
- A `SpatialExtent` carries the chart in which its center and radius are
  expressed. The POC does not combine extents from different charts. Composite
  camera tracking transforms a charted extent only along authored mappings;
  a scale-default extent without a mapping is not silently treated as a chart
  extent.
- Compilation does not prove that the current chart mappings render without
  cracks or that all 70 transitions work interactively. Those are still open
  acceptance checks. Patch mappings derive adjacent unit ratios from authored
  `ScaleSpacetime` values; the resulting transform still needs end-to-end
  validation through the renderer.
- After drawing a child aperture, the compositor must always clear that
  aperture's child-chart depth before drawing another sibling. Replaying parent
  geometry is conditional on the parent having triangles; clearing is not.
  Empty synthetic ancestor charts are valid in the current residency path, so
  returning early for an empty parent leaves depth values from one local chart
  in the shared attachment and lets them incorrectly depth-test another chart.
- Perspective aperture-mask triangles are clipped against the same near/far
  interval used for depth-surface triangles before projection. A mapped box
  crossing either plane remains partially visible; one out-of-range corner
  must not discard the entire aperture and its child chart.
- Canonical realization charts and temporary surface-patch charts use
  disjoint halves of the opaque `SpatialChartId` range. Canonical IDs occupy
  the lower half; view-only patch IDs occupy the upper half and their
  high-water mark survives residency replacement and clear. View servicing
  therefore cannot consume an ID later assigned to a canonical realization.
  A full Universe reset restarts both run-local allocators. Patch IDs may
  change after eviction; stable face/tile addresses, not patch IDs, identify
  patch content. A patch's local mesh and chart bounds are derived from the
  same parent-space partition region divided by the authored unit ratio;
  recursive patch partitions use that child chart's local XY plane and bounds.
  Field sampling may address a currently resident patch chart, but an empty
  scale-local Box Field still returns no sample there.

## Accepted state and authority

- The current gravity transition has a deliberately narrow one-to-one
  invariant: each accepted spherical Mass Field contribution has one matching
  `SphericalMass` Semantic State and one PointMass manifestation with the same
  logical identity. PointMass target state is projected from accepted
  Semantic State. N-body force evaluation consumes the accepted Mass Field
  procedures directly; candidate procedure kinematics follow matching evolved
  targets, while radius/density and unmatched procedures remain Field-owned.
  The derived Gravity Field is built from that same procedure set. These are
  coordinated inputs to one POC transition, not independent writers.
  A temporary probe after 1,000 Solar System transitions found exact agreement
  for all 36 identities' position, velocity, radius, and density across the
  accepted semantic values, Mass procedures, and exposed PointMass values.
  This is evidence for the current one-writer POC path, not a Core-wide
  guarantee. Orbital classification and Kepler model selection still inspect
  PointMass projections; publish preflight currently enforces the one-to-one
  identity set that makes this coherent. Field-only sources and divergent
  Field/Phenomenon state are not supported by this POC transition yet.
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
- A physical PointMass property edit while Kepler evolution is active invalidates
  the old fitted orbital classification and model before publication. The next
  scheduled transition therefore starts from the edited accepted state under
  N-body evolution instead of propagating stale orbital elements over it.
- A related-scale child does not publish an isolated-scale future trajectory
  preview. Until previews advance parent and child candidates with the same
  mapped forcing used by the accepted tick, the observation keeps history only
  and says the future path is unavailable. The live transition is unaffected.
- Box `SolidGeometry` Semantic State is observational and read-only in the
  current POC. Geometry edits go through the owning Box Field procedure
  command, which prepares the linked Semantic State and Phenomenon changes.
- Initial recognition, accepted SphericalMass Semantic-State installation, and
  PointMass materialization complete during Universe installation. No required
  bootstrap recognition is deferred across ticks. An invalid required scene
  fails installation, and an invalid scheduled transition panics rather than
  leaving a silently stalled simulation.
- `UniverseComposition::install` for `PocUniverseDefinition` installs every
  currently authored content bucket into the supplied World, including
  geometry-only definitions. The host no longer has a second geometry-install
  step after composition installation. Gravity classifications and Fields are
  prepared before writes; geometry realization and Box Field construction are
  still performed inline during publication. Their current classifier is
  infallible and invalid Box procedures are rejected during definition
  validation, but a general prepare-all-buckets-before-publish guarantee is
  still open if installation gains fallible content.
- Parent-scale gravity lookup reads authored procedures, not partially
  installed ECS state.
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
  resulting representations together. PointMass commands currently support
  logical Phenomenon identity plus scale, not realization-scoped edits; reject
  a supplied realization ID instead of silently widening its scope. Mass and
  orbital-element command candidates both publish through the POC state owner,
  which records the accepted post-edit state for trajectory history.
- Field procedure inspection is read-only. The Core runtime contract exposes
  procedure identities and values; it does not encode source-Phenomenon
  membership or let the workbench independently toggle Field membership.
- One POC observation path owns `UniverseSnapshot` metadata. Gravity and
  geometry append domain data into it; All-scales observation builds the
  shared scale labels and clock contexts once, then appends each selected
  gravity domain. It must not build and merge a complete Universe snapshot per
  scale. Spatial extents remain chart-qualified and are not unioned across
  unrelated local frames.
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

- `ScaleSelection::All` reports declared domains separately from domains with observed canonical content. A view-resident cube patch may add geometry and chart mappings to a snapshot, but it does not materialize a Field procedure, Semantic State, or Phenomenon.
- The current cube's time mapping is identity and its root is static. Its scale range exercises spatial chart presentation only; temporal scaling belongs to the separate nested-domain scenario.
- Definition IDs identify one static type-metadata record across POC content buckets. The flattened inspection inventory merges repeated IDs, and conflicting metadata for an ID is a malformed composition. Scale-local mechanism configuration is separate from this metadata and is not represented by the flat inventory; equal IDs do not imply equal runtime configuration.
