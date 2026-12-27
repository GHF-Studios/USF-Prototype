# USF POC invariants

These are content-specific rules for the current two-body POC. They are not
universal policies imposed by USF Core or USF ECS. This document states the
current implementation; unresolved ontology is called out explicitly.

## Ownership and authoring

- `usf-content/phenomena/`, `fields/`, `semantic_states/`, `classifiers/`,
  `kernels/`, `relations/`, and `universes/` contain POC-authored simulation
  concepts and values. The POC Universe composition names the selected content
  and owns its initial settings and state.
- `PocUniverseDefinition` implements both Core's lifecycle definition and the
  USF ECS `UniverseComposition` installation contract. Its inventory describes
  content; its `install` implementation and the POC's explicit system
  registration make the selected content executable. There is no separate
  graph authoring format or editor-generated definition.
- Core remains ECS-independent. POC code uses `usf_ecs` and `usf_app` and has
  no direct Bevy dependency. Bevy entities are storage identities, not USF
  `PhenomenonId`s. The workbench UI consumes Core's `RuntimeAccess`, command,
  snapshot, and definition-description values; it does not install or advance
  POC simulation state itself.
- The Core contracts describe lifecycle, identity, sampling, mechanism
  evaluation, and tool exchange. They do not decide the meaning or correctness
  of POC relationships, classification, or physics.

## Current ECS representation

- A live PointMass Phenomenon is one entity with
  `Phenomenon<PointMass>`, `Position`, `Velocity`, `SphericalExtent`, and
  `AverageDensity` components. `PointMassBody` and `PointMassState` are
  content-side value records used by pure POC algorithms and the observation
  boundary; they are reconstructed from the accepted ECS components and are
  not the live storage model.
- Mass and Gravity are entities carrying typed
  `FieldRepresentation<MassField>` and
  `FieldRepresentation<GravitationalField>` components. Their representations
  are analytical procedures, not sampled grids. The same spherical procedure
  values feed Mass Field sampling and the derived Gravity Field. A
  `FieldRepresentation<R>` contains one `FieldInstance<R>`; field preparation
  already returns that complete instance, so installation and publication must
  not wrap it in another `FieldInstance`.
- The accepted orbital classification is an
  `AcceptedSemanticState<OrbitalClassification, OrbitalClassificationSubject>`
  component. Orbital classifier evidence, active evolution model, source
  relation, and diagnostic are POC working state in a separate ECS resource.
- `PocScale(0)` is the only scale currently declared by this content. Core
  assigns no spatial meaning, hierarchy, or iteration order to a scale value.

## Transition authority and publication

- `PocUniverseState` owns `usf_app::App`. Its `step` runs the POC's exclusive
  transition system in the USF `Update` schedule; reset reinstalls the authored
  composition and re-registers the same system.
- A transition reads the live PointMass components and accepted orbital
  Semantic State, prepares candidate Phenomena and mechanism state, prepares
  both dependent Field representations, then checks the target entity set and
  component types before the first simulation-state write.
- After successful preflight, one POC publication path writes the property
  components, Mass and Gravity representations, accepted Semantic State, and
  POC transition resource. Because this runs with exclusive world access,
  another system cannot invalidate the checked destinations between preflight
  and these writes. This is a POC-local rule, not a generic transaction
  guarantee supplied by Core or ECS.
- Tick and runtime edits use the same prepared-transition/publication path. A
  rejected command or failed candidate leaves accepted simulation participants
  unchanged; the POC may update its diagnostic resource to report the failure.
  Update count advances only after a successful scheduled transition.
- Field source membership is a POC-authored relation keyed by stable
  Phenomenon IDs. Every live PointMass is an evolution target, whether or not
  it is selected as a Mass Field source.

## Deliberate limits and unresolved model

- The current initial Mass Field procedures are built from initial PointMass
  records, and accepted transitions rebuild Fields from candidate PointMass
  records. The mass classifier derives total mass from radius and density but
  does not yet create persistent per-source Semantic State.
- Orbital Semantic State participates in model selection and survives as an
  accepted ECS component, but it does not mediate every physical interaction.
  The current POC therefore does not implement the proposed general
  Field-state → classification → Semantic State → Phenomenon materialization
  flow. It also does not establish whether every Semantic State must be
  classification-shaped or whether a classifier is the only way such state
  can be created.
- Current Kernel and Classifier integration is explicit POC Rust wiring inside
  the transition system. The POC does not yet provide a general mechanism
  composition protocol, generic relationship lifecycle, or universal
  coherence checker. Content remains responsible for domain correctness.
- The POC remains a Scale 0 gravity/orbit validation scene. That scenario does
  not define the identity or scope of the POC crate.

These statements document invariants worth preserving if implementation
changes. They are not an instruction to add a test for every bullet.
