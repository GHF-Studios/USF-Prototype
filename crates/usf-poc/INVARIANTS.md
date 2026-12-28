# USF POC invariants

These are content-specific rules for the current Scale 0 scene. They are not
universal policies imposed by USF Core or USF ECS.

## Authoring and representation

- `usf-content/` owns the POC's Field procedures, Classifiers, Semantic-State
  values, Phenomenon kinds, Kernels, and Universe composition. The Universe
  composes typed content groups; it does not author initial PointMass records.
- The initial Mass Field is authoritative quantitative input. Its two
  identified sphere procedures are validated and classified directly. The
  Mass Classifier does not infer a sphere from raster samples. This is the
  POC's chosen recognition input, not a prohibition on sampling-based
  classifiers elsewhere.
- A Mass procedure remains distinct from both its accepted SphericalMass
  Semantic State and its PointMass Phenomenon manifestation. A shared logical
  identity connects them; the Field does not contain Phenomena.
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
- When a runtime command edits a PointMass property, the POC resolves the edit
  through the associated accepted SphericalMass value and publishes all
  resulting representations together. Removing a non-permanent Phenomenon
  removes its matching procedure and Semantic State in that same transition.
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
- The current POC supports one declared scale and the gravity/orbit scene. It
  does not establish a universal rule that every Semantic State must be
  classification-shaped or that Classifiers are the only way Semantic State
  may arise.
- Content owns domain correctness and the choice of which procedures are
  recognized or materialized. Core provides identity, lifecycle, Field
  sampling, and backend-free runtime exchange contracts; it does not guarantee
  that content-authored relationships describe a coherent universe.

These statements record the invariants this implementation intends to keep.
They are not a request to add a test for every bullet.
