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
- The Solar System scenario stores 36 named spherical-mass creations from a
  pinned same-epoch JPL state-vector import. Its units are AU, days, and
  solar-mass ratios; the source/query and physical-value provenance are
  recorded in `docs/usf-solar-system-scenario.md`.
- A Mass procedure remains distinct from both its accepted SphericalMass
  Semantic State and its PointMass Phenomenon manifestation. For this POC, a
  logical Phenomenon identity is allocated when a procedure is authored, even
  if its entity has not yet been materialized. The same identity lets the
  classifier result and eventual manifestation stay linked; it does not mean
  that the Field contains a Phenomenon. A more general contribution identity
  and relation are deferred until content needs one procedure to have an
  independent or many-to-many lifecycle.
- The Mass Field has a durable zero-density root baseline. The Gravity Field
  has a durable zero-acceleration root baseline. Empty procedure sets therefore
  remain valid Fields with defined samples.
- Gravity consumes Mass Field procedures and derives a continuous acceleration
  Field. No visualization grid is simulation state or an input to its physics.
- Core remains ECS-independent. POC uses `usf_ecs` and `usf_app`; the runtime
  workbench consumes Core observations and commands without authoring or
  advancing simulation state.

## Accepted state and authority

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
  exclusive World access. The derived Field rebuilds a spatial octree from the
  accepted procedures. Nearby interactions are evaluated against exact sphere
  procedures; distant cells use a Barnes–Hut monopole approximation. Thus a
  tick does not directly sum every source for every target in ordinary spatial
  distributions. Two-body and crowded local leaves still use direct evaluation,
  and degenerate distributions can degrade toward a full scan.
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
