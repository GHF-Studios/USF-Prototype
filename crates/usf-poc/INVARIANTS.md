# USF POC invariants

These are content-specific rules for the POC's current Scale 0 scenarios. They
are not universal policies imposed by USF Core or USF ECS.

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
- The single currently authored POC scale is `POC_SCALE`; it applies to the
  whole composed Universe, not specifically to mass. The scale label is
  content-owned and is not an implicit Core range or a runtime loop index.
- A Mass procedure remains distinct from both its accepted SphericalMass
  Semantic State and its PointMass Phenomenon manifestation. For this POC, a
  logical Phenomenon identity is allocated when a procedure is authored, even
  if its entity has not yet been materialized. The same identity lets the
  classifier result and eventual manifestation stay linked; it does not mean
  that the Field contains a Phenomenon. A more general contribution identity
  and relation are deferred until content needs one procedure to have an
  independent or many-to-many lifecycle.
- The Mass Field and Gravity Field each expose their complete procedure set
  through the Core `Field` contract. Their root baselines are typed procedures,
  not hidden sampler configuration: zero-density for Mass and zero acceleration
  for Gravity. The POC Mass Classifier recognizes only `UniformSphere`
  procedures. The Gravity Kernel copies those spherical procedures and rejects
  a nonzero uniform-density baseline because this gravity model has no finite
  domain or rule for turning that background into gravitational influence.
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
- Core remains ECS-independent. POC uses `usf_ecs` and `usf_app`; the runtime
  workbench consumes Core observations and commands without authoring or
  advancing simulation state.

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
- The accepted SphericalMass Semantic State is the POC's source for the live
  spherical values. `PointMassBody` is a temporary algorithm/observation
  projection, not a second authoritative collection.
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
- The current POC supports one declared scale and its current gravity/orbit
  scenarios. The Solar System is one-scale data and dynamics evidence, not
  multiscale proof. It
  does not establish a universal rule that every Semantic State must be
  classification-shaped or that Classifiers are the only way Semantic State
  may arise.
- Content owns domain correctness and the choice of which procedures are
  recognized or materialized. Core provides identity, lifecycle, Field
  sampling, and backend-free runtime exchange contracts; it does not guarantee
  that content-authored relationships describe a coherent universe.

These statements record the invariants this implementation intends to keep.
They are not a request to add a test for every bullet.
