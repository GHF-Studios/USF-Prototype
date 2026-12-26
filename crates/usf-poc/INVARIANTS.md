# USF POC invariants

This file records intended behavioral claims for the POC implementation. These
are POC choices, not general policies imposed by the USF Core. The statements
below explain design invariants; they do not claim independent verification.

## Authoring map

- `usf-content/phenomena/PointMass.phenomenon.rs` owns PointMass Phenomenon
  state and its declaration; `fields/` owns Field types and declarations;
  `kernels/Gravity.kernel.rs` owns the gravity algorithm and Kernel declaration;
  `classifiers/` owns classifier data and behavior; and
  `semantic_states/Orbit.semantic_state.rs` owns orbital Semantic-State data.
- `usf-content/universes/POC.universe.rs` owns the POC's authored settings,
  initial Phenomena, Mass Field source relation, classifier configuration, and
  initial accepted Semantic State. `PocContent` groups these as typed
  categories; it is not a registry of every Rust definition or executable
  mechanism. `PocUniverseDefinition::inventory()` owns descriptions selected
  for that definition. `bevy_integration::install` separately installs
  concrete Bevy participants and the update system; the explicit paths can
  drift because no reflection verifies that every description is installed.
  Gravity remains authored content.
- The POC Universe Definition declares its own scale domain list through
  Core's generic `UniverseDefinition::Scale` contract. It currently declares
  only `SpatialScale(0)`; that is POC content, not a Core or generic-host
  default. The contract does not define scale meaning or execution order.
- `src/runtime/transition.rs` owns the POC's prepared transition state across
  accepted Semantic State, classifier evidence, evolution-model choice, and
  Mass Field source membership. `src/bevy_integration.rs` installs typed ECS
  participants and publishes candidate transitions. `PocTransitionState` is
  ordinary POC data; this module wraps it in `PocTransitionResource` only at
  the Bevy storage boundary. `usf-bevy-host` owns the Bevy app, World, and
  schedule, and exposes typed hosted participants plus one scale-schedule
  entry point. Its `BevyEcsRuntime` is that execution container;
  `PocUniverseState` is the content's Core lifecycle state and owns the host
  runtime without conflating the two meanings of Universe.
- Core identity and domain meaning remain USF-owned; a Bevy `Entity` is not a
  `PhenomenonId`. The current POC implementation exposes and uses Bevy as its
  computation substrate, while a more complete USF-owned authoring layer over
  Bevy remains under consideration. Neither path makes Bevy identity or
  hierarchy the Core ontology.
- Current host installation still stores each typed Phenomenon state as one
  `PhenomenonState<T>` component and exposes a narrow scale-update registration
  helper. POC definition code can access the underlying Bevy `App`, and runtime
  code can access it through `BevyEcsRuntime::app` / `app_mut`. These APIs are
  the current baseline, not a settled authoring decision. If a USF-owned layer
  is explored, it must preserve the Bevy facilities the POC needs and document
  wrapper identity, safety, and performance rather than hiding those costs.

Source-side collection modules expose typed Rust files from the sibling
`usf-content/` directory. Module inclusion means the Rust code is compiled; it
does not register every module into the Universe. Adding content means adding
its Rust data/behavior and explicitly connecting relevant values and
installation behavior to the POC Universe.
There are no legacy flat re-exports of the former `src/` modules.

Adding content should not require an editor-only schema, generated
registration, or UI-owned simulation logic.

## Requests, state transitions, and observation

- A `RuntimeCommand` is a request to change instantiated state. It grants no
  caller direct write authority. The POC validates requested identity,
  property, type, and relationship constraints, prepares a candidate transition,
  and only then publishes it through the POC-owned transition path.
- `RuntimeCommandOutcome` reports accepted commands; `RuntimeError` reports
  rejected requests. The next `UniverseSnapshot` is the authoritative read of
  accepted state. The current POC is synchronous and has no separate event or
  notification bus; adding one requires a real asynchronous or multi-consumer
  need, not a second copy of the command result.
- The gravity tick and user edits share the same preflight/publication path for
  Phenomena, orbital Semantic State, relation membership, and derived Fields.
  Validation occurs before the first participant write. A failed candidate
  leaves the preceding accepted participant state intact.
- A successful Phenomenon creation advances the runtime ID high-water mark;
  rejected creation does not. Reset rebuilds the initial Universe and resets
  that mark to one above the initial definition's largest Phenomenon ID, so a
  new run does not inherit identities allocated in the discarded run.

## Phenomena, Fields, and Semantic State

- The POC's `PocUniverseDefinition` creates the concrete `PocUniverseState`
  through Core's `UniverseDefinition` contract. The runtime adapter exposes
  the read-only inventory. Its descriptors are
  authored in this crate from the IDs and Rust types used by the concrete
  Phenomena, Fields, Kernels, Classifier, and Semantic State. It does not
  enumerate initial Phenomenon values or prove that implementation behavior
  matches the descriptive relationships. Runtime edits apply to an
  instantiated state and do not rewrite the authored definition.

- In the current implementation, `PointMass` is `Phenomenon<PointMassState>`
  and `PointMassState` packages radius, average density, position, and velocity.
  The POC's stateless `MassClassifier` derives total mass as `4/3 π r³ρ` and
  reports invalid/overflowing properties as no classification; no `NaN`
  sentinel is used for that semantic result. The
  POC does not store Phenomena in a Field. This aggregate state shape is current
  code, not a settled ontology: whether these properties should instead be
  independent ECS components/participants remains open.
- The live point-mass collection is the POC's source of truth for these actors.
  The workbench-facing hierarchy snapshot derives each actor's identity,
  PointMass type, display name, parent, and properties from that state. It is
  not a second mutable Phenomenon collection that must be synchronized after
  edits, creation, removal, evolution, or reset. This is a POC projection rule,
  not a claim that all USF Phenomena have PointMass-shaped state or a universal
  parent hierarchy.
- Phenomenon identity is exposed through `PhenomenonSnapshot.id`, not as an
  editable PointMass property. The inventory, observation projection, and
  command parser share the same authored IDs for radius, average density,
  position, and velocity; a create command cannot choose or replace identity.
- Orbital Semantic State's top-level property IDs and active-model display keys
  are authored beside its POC value type, then shared by inventory declaration,
  snapshot projection, diagnostics, and edit decoding. The nested
  `OrbitalElements` record's
  IDs are shared by projection and edit decoding; that nested schema is not
  separately represented in `DefinitionInventory`.
- The `mass` Field is a continuous scalar density: each source contributes its
  average density at every point inside its spherical extent, and overlapping
  contributions add. A zero density is valid and samples as zero. The Field is
  analytical and allocates no grid; this is a POC representation choice, not a
  storage requirement for Fields in general.
- A `MassContribution` carries a stable source Phenomenon ID plus the sphere's
  center, radius, and average density as procedural input. `MassField` samples
  these contributions, while `GravityKernel` copies the same contribution
  values into the computed acceleration Field. The Kernel does not infer a
  procedure from sampled density values. The POC currently allows one
  contribution per source Phenomenon; independent or multiple contribution
  identities remain open. The PointMass-to-contribution projection is shared
  by transition Field preparation and the gravity evolution helper, so both
  paths build the same sphere procedure. `Mass.field.rs` owns its own
  `MassFieldError`; it no longer depends on a gravity-specific error contract.
  `Gravity.kernel.rs` owns this POC's velocity-Verlet evolution, settings, and
  gravity failures. `src/fields/integration.rs` projects PointMass state into
  Mass Field inputs, and `src/math.rs` defines the deliberately minimal POC
  `Vec3`. That math type is not yet a resolved USF-facing vector contract.
  This source-discovery contract is POC-specific and does not define a general
  Field-domain contract in Core.
- The POC authors the Mass Field-to-Phenomenon source relation separately from
  Phenomenon state. Relations use `FieldId` and stable `PhenomenonId`; Bevy
  entity handles are not the link. The initial relation comes from the
  `PocUniverseDefinition`, and a runtime command can change it. Field sampling,
  Kernel procedure access, N-body evolution, exact-orbit eligibility, and
  trajectory prediction all use that same source selection. Every live
  PointMass remains an evolution target even when it supplies no Field
  contribution.
- `PocUniverseDefinition` exposes Mass Field source authoring and read-only
  relation inspection. Its internal relation collection is keyed by Field
  ID, but the gravity POC currently consumes only the `mass` Field; it cannot
  silently author operational-looking links for other Fields.
- A `PocUniverseDefinition` is constructible only when its settings and initial
  PointMass Phenomena are valid and its authored mass membership can produce
  both initial Field representations. Every source ID must resolve to one of
  those initial Phenomena, regardless of whether the relation is supplied via
  a convenience setter or as a complete `PocContent` value. It samples the
  computed Gravity Field at every initial PointMass location before accepting
  the definition. This includes rejecting a non-finite coincident-source mass
  sum or initial
  acceleration. Replacing settings or Field sources validates a
  candidate before updating the definition. Runtime installation therefore
  installs both Fields as one invariant of this POC definition; it does not
  silently omit a failed Field and defer the error until stepping. Later
  positions can still produce numerical sample errors and remain subject to
  runtime transition failure handling.
- Changing the `mass` Field source relation invalidates the current orbital
  classification before the next evolution step. N-body motion then uses the
  newly authored source set. Zero-valued contributions remain valid Field
  samples, but do not count as gravitational influence for orbit eligibility.
  Kepler evolution applies to an active pair only when that pair is the
  complete set of positive-mass Field sources; other live Phenomena remain
  targets and evolve under the pair's computed gravity Field without
  contributing back to it. This transition is a POC policy, not a Core
  authority contract.
- `gravity-acceleration` is computed by the Gravity Kernel from spherical
  source definitions supplied by the Mass Field. Outside each sphere the
  acceleration follows the inverse-square law; inside a uniform sphere it is
  linear with distance from that sphere's center. Contributions superpose.
  Optional softening modifies the N-body Field, while exact orbital evolution
  is only eligible for a non-overlapping isolated pair, where both bodies are
  in the external inverse-square region. The Field is evaluated at arbitrary
  positions and no canonical grid is allocated.
- N-body velocity-Verlet advancement samples this computed `GravitationalField`
  at each body's current and candidate next position. Both acceleration stages
  therefore use the same MassField-to-Kernel path as direct field observation;
  the integrator publishes candidate Phenomenon state only after both field
  evaluations succeed. The drifted target and its initial acceleration travel
  together as one candidate, so force data cannot become misaligned with
  Phenomenon state. Passive targets in the exact isolated two-body regime reuse
  this Field-sampling integration path while the pair uses its separately
  authored Kepler evolution.
- Orbital Semantic State is a separate, scale-associated participant in the
  Bevy host, with its own Core `SemanticStateId` and content-defined value and
  subject types. It is derived from Phenomenon state through POC logic that
  consumes classification evidence. It is observed separately from
  Phenomena, Field samples, and the classifier's transient recognition result;
  a fallback to raw gravitational motion does not overwrite actor identity.
- The POC `OrbitalClassifier` owns only persistent recognition evidence and
  returns a typed observation. It does not choose an evolution model or
  advance Phenomena. `orbital_evolution` computes candidate N-body or Kepler
  states; the POC `OrbitalCoordinator::prepare_step` returns candidate
  Phenomena and Semantic State values together with model selection without
  changing the current coordinator. One exclusive POC Bevy system prepares
  Phenomena, Semantic State, both dependent Fields, and coordinator state,
  validates the complete candidate, then publishes them together.
  The host stores Semantic State independently from the coordinator and
  installs the system against the explicitly selected Phenomenon and Semantic
  State scales. Trajectory history, prediction, and ideal orbit geometry
  remain in POC Universe observation code. This is a local candidate/commit
  boundary, not a general classifier/evolution/authority protocol.
- The classifier's required number of consecutive observations is authored
  by `PocUniverseDefinition` as an `OrbitalClassifierDefinition`. Runtime and
  direct reference execution construct the classifier from that same value;
  neither host supplies a private threshold. A valid candidate must persist
  for the configured number of calls for one unchanged Field/pair before the
  classifier reports it ready. Invalid candidates clear the evidence, and a
  changed Field or pair starts a new evidence run. This setting configures
  recognition only; it does not select an evolution model or authorize a
  transition.
- `orbital_model_selection` consumes classification observations and the
  current Field/Phenomenon source relation to return typed N-body or Kepler
  decisions. It does not evaluate physics, mutate Semantic State, or publish
  a transition. `OrbitalCoordinator` integrates those decisions with
  `orbital_evolution`, computes the complete candidate, and remains the POC
  publication boundary. Selection criteria are still specific to this
  gravity POC and are not an extensible registry or Core contract.
- The accepted orbital Semantic State value is an `OrbitalClassification`:
  either `GravitationalTrajectory` for Universe scope or `EllipticPair` for a
  pair-plus-source-Field subject. The classifier's candidate and persistence
  evidence are mechanism output, not accepted Semantic State. An accepted
  classification is the durable, typed semantic result consumed by POC
  mechanisms and exposed by observation.
- The active evolution model is separate coordinator state. Classification
  and model selection are distinct responsibilities, even though this POC's
  current policy maps `EllipticPair` to Kepler evolution and
  `GravitationalTrajectory` to softened N-body evolution. `OrbitalCoordinator`
  checks that local policy invariant before and after preparation, and the POC
  publication path checks it again before the first write. This coupling is a
  Gravity POC decision, not a USF rule.
- Entering an elliptic classification updates its subject, typed classification,
  selected model, candidate Phenomena, and dependent Fields in one prepared
  transition. Leaving it restores the Universe-scoped trajectory
  classification and N-body selection in that same candidate. The coordinator
  is cloned during preparation, so classifier evidence, diagnostics, model
  selection, and provenance advance only if the POC publishes the complete
  candidate. A failed preparation or preflight leaves all accepted values and
  coordinator memory unchanged.
- An `EllipticPair` classification is coherent only with a pair subject,
  valid elliptic elements, and finite barycenter values. A
  `GravitationalTrajectory` classification is coherent only with a Universe
  subject. This is the current orbital POC's validity rule, not a general
  Semantic-State lifecycle contract.
- The Gravity Kernel's field evaluator consumes source definitions attached to
  a mass Field, not a Phenomenon state type. Its evolution operation accepts
  PointMass targets and sources, with POC integration projecting the selected
  sources into the Mass Field before evaluation. The current content defines
  one Phenomenon type, PointMass, and one `MassFieldSources` relation selecting
  which PointMass identities source the mass Field. Every live PointMass
  remains an evolution target; the Mass Field source relation controls which
  identified procedures enter Field sampling and dependent gravity/orbit behavior.
- `ClassificationObservation` represents either no candidate with a reason or
  a candidate paired with positive consecutive-observation evidence and its
  nonzero required threshold. A confirmed candidate is derived from those
  counts; callers cannot construct an observation with readiness but no
  candidate, or a candidate with zero evidence.
- The definition inventory reports the classifier's actual result type,
  `ClassificationObservation`. The coordinator is the POC integration that
  interprets that evidence and prepares Semantic State; the inventory does
  not claim that the classifier directly produces that state.
- The runtime snapshot exposes the Orbital Classifier's actual retained
  candidate pair, source Field, and consecutive-observation counts. The Mass
  Classifier and Gravity Kernel are stateless functions and do not receive
  fabricated persistent state. The snapshot does not report invocation counts.
- Orbital recognition receives both its selected Phenomenon values and the
  logical identity of the Field whose authored relation selected them. Entry
  evidence is keyed to the Field and pair together. The resulting Semantic
  State subject retains both, and Kepler continuation requires that same Field
  identity and source Phenomenon pair. A changed Field identity prepares an N-body
  fallback before the old orbit subject is replaced. This is the gravity POC's
  concrete integration rule, not a Core-wide dependency or authority protocol.
- Orbital semantic data, its runtime inspection projection, and the POC
  coordinator are separate modules. `OrbitalClassifier` produces evidence;
  `OrbitalCoordinator` integrates that evidence with model selection and
  candidate evolution, but does not own the Semantic State instance. The
  inspection projection adapts the hosted semantic value to the host runtime
  and does not participate in simulation.
- The Bevy POC adapter stores `OrbitalCoordinator` and the most recent step
  failure as `OrbitalTransitionError`, preserving whether preparation failed in
  gravity evolution, orbital mechanics, or because coordinator state was
  inconsistent. Conversion to display text occurs only at the runtime snapshot
  and command-error boundary. A scheduled evolution
  system receives mutable ECS access to both that resource and the selected
  Phenomenon collection. It prepares the full physical/semantic candidate,
  checks that the candidate Phenomenon identity set exactly matches the live
  set, and only then publishes both. Preparation or identity validation failure
  preserves physical and coordinator state and reports a typed error. This
  resource and registration helper are POC integration details, not Core
  contracts or a general communication/authority protocol.
- The standalone `ecs_entity_gravity` example computes the full relationship-
  selected candidate before writing any entity state. Its invalid-settings
  probe verifies that the ECS system reports `GravityError::InvalidSettings`
  and that every Phenomenon's identity and physical state, including an
  unrelated entity, remains unchanged. This is failure atomicity for that
  example adapter and solver call; it does not establish a general authority
  contract or cover arbitrary ECS systems and side effects.

## Runtime State Changes

- Runtime commands validate a candidate change before publishing it. A
  rejected edit, create, or removal leaves the observable state unchanged.
  `runtime/commands.rs` decodes shared host interaction payloads and routes them into
  POC-owned typed validation and state transitions; runtime DTO types do not
  enter the gravity solver or Field implementations. Runtime creation and
  removal currently cover the POC's PointMass type. This is not a general
  Phenomenon lifecycle contract.
- The previous host callback API that cloned a Phenomenon slice and staged
  selected resources/Semantic State was removed. The POC now writes through
  ordinary Bevy systems over typed hosted components, and lifecycle commands
  enter the same POC publication function as evolution. This removes one
  hidden host-side publication convention; it does not define a general
  participant communication or authority contract.
- Runtime Field edits use `SetFieldValue`; edits to semantic values use the
  separate `SetSemanticStateValue` command and identify the observed subjects.
  The POC rejects semantic edits whose subject identities no longer match the
  active orbital pair. An orbital semantic value is never routed through a
  Field ID.
- Orbital Semantic State inspection includes the source Field identity in its
  typed value projection. Its subject is projected by the POC runtime adapter;
  authored Semantic State code does not construct host observation DTOs. The
  subject preserves pair identities and the source Field as a relationship.
- `SetFieldContribution` mutates the POC's `MassFieldSources` relation in live
  Universe State. The adapter checks the requested Field ID and Phenomenon
  identity; the POC-owned relation stores only Phenomenon IDs because this content
  has one contributing Field. An empty set means no mass sources. Changing the
  set resets orbital semantics, while reset restores the authored Definition.
  The runtime snapshot exposes the set as mass-Field membership.
- Phenomenon create, removal, and property edits prepare a candidate together
  with the next Mass Field source relation before replacing the live ECS
  manifestations. Orbital continuity is evaluated from the actual mass Field
  sources and active pair: changing a non-contributing Phenomenon preserves an
  unchanged isolated pair and its classifier evidence in either regime, while
  a changed pair invalidates orbital semantics and new external mass
  sources force the prepared N-body regime. Non-source targets remain
  present across a Kepler step and move under the pair Field. This is the
  gravity POC's content-specific transition policy, not a Core authority
  contract.
- The orbital POC pairs its `OrbitalClassification` value with Core
  `SemanticStateId` and a content-defined `OrbitalClassificationSubject`,
  which is distinct from the authored classification definition ID. The
  subject is the Universe for the general gravitational-trajectory
  classification and the active Phenomenon pair plus source Field for an
  elliptic-pair classification.
  The same instance identity persists as the subject and value change between
  regimes; the prepared transition publishes them together. Core accepts the
  content-defined association but does not define its ontology, validity, or
  authority.
- `OrbitalElements` owns the six editable scalar property IDs, their canonical
  order, and conversion to/from those values. Runtime inspection, edit
  decoding, and inventory descriptions consume this POC declaration rather
  than maintaining separate field-name lists. This is a schema for one
  authored semantic value, not general reflection or a universal property
  registry.
- Third-body differential influence during a Kepler-to-N-body handoff is
  evaluated from the external Phenomena through the same POC mass Field and
  gravity Kernel used by ordinary Field sampling. The coordinator owns the
  orbital reference acceleration and regime decision, but it does not carry a
  second Newtonian point-source formula. If either Field sample is invalid,
  the diagnostic ratio is infinite and the handoff still selects the already
  prepared N-body candidate.
- The authored `GravityKernel` implements Core `Kernel` for its typed input,
  accepts a typed Field instance, and rejects it unless its logical ID is the
  authored mass Field ID. Successful evaluation returns a
  `FieldInstance<GravitationalField>` with the gravity Field's stable ID, so
  callers cannot accidentally label this Kernel's result as another Field.
  This evaluated Field is still a candidate value; the POC transition owner
  controls whether it is published with the rest of an accepted transition.
  Its input selects positive softening or unsoftened sphere gravity. These
  are configurations of one authored POC Kernel and one output Field, not
  separate Kernel definitions. Inventory dependencies are authored beside the
  algorithm and the catalogue lists the function. ID validation remains
  runtime validation, and evaluation does not grant authority to publish the
  output into Universe state.
- The POC installs PointMass Phenomenon state at its authored
  `POINT_MASS_SCALE` (currently Scale 0) before registering evolution through
  `usf-bevy-host`; its runtime traversal currently contains only Scale 0.
  The Bevy host follows that declared scale for access and updates instead of
  assuming Scale 0 internally;
  this gravity content currently selects Scale 0. Installation rejects scales
  outside the one-time configured traversal so a collection cannot become
  silently inert. The traversal is an explicit ordered list from coarser to
  finer; numeric scale values do not determine visitation order or adjacency.
  POC Field systems declare nonempty applicable scale sets, and registration
  rejects scales absent from the traversal. Unrelated map-backed Fields keep
  their own state.
- Core `Phenomenon<T>` carries a stable `PhenomenonId` separately from typed
  content state `T`. The gravity and orbit algorithms use the POC's
  `Phenomenon<PointMassState>` directly; there is no second solver record that
  duplicates its ID and physical values. The Bevy host stores ID and state
  separately as typed ECS components and reconstructs the same typed Core
  value at the content boundary. A state replacement preserves the logical
  ID. The POC's scheduled transition compares its complete typed participant
  set with its prepared candidate before publication. IDs remain unique per
  installed typed domain only; one logical ID can appear in more than one
  typed domain, but there is no cross-domain registry or relationship
  contract.
- The Bevy host stores each typed manifestation's `PhenomenonId` and
  `PhenomenonState<T>` in separate components. State publication retains the
  identity component. No representation conversion is currently defined by
  the POC; PointMass is its only authored Phenomenon type.
- Mass A and Mass B are permanent in this POC. Other accepted PointMass
  Phenomena get monotonically increasing identities through the runtime
  command path. Reset restores the authored scene and reinitializes the
  identity high-water mark above the initial definition's IDs.
- Accepted edits update physical state and the dependent orbital
  classification/history together. A failed physics step does not partially
  publish new Phenomenon state or advance the observed update count.
- The Bevy host owns the `World` and schedule and hosts `PocTransitionState` as a
  resource. `POC.universe.rs` installs typed participants and registers one
  composed Bevy system configuration. For the ordinary tick, that exclusive
  system computes candidate PointMass Phenomena, orbital Semantic State, Mass
  and Gravity Field instances, and coordinator state before its first
  authoritative write. Tick, Phenomenon/source edits, and orbital-element
  edits each produce the same POC-owned prepared-transition value before the
  shared preflight/publication path. A preparation or participant-preflight
  error records a POC diagnostic while leaving those simulation participants
  and coordinator state at their prior accepted values. Runtime edits call the
  same POC-owned preflight/publication function; the workbench no longer sequences participant
  writes or rebuilds Fields after a tick. The host supplies ECS storage,
  scheduling, and a typed runtime interaction interface; it does not define
  this POC's multi-participant transaction semantics. This concrete POC
  boundary does not establish a general USF Core authority contract.

## Open design questions

- The current `PointMassState` aggregate is convenient for the POC algorithms, but it does not establish that position, velocity, extent, or density are intrinsic properties stored directly on a PointMass. Component/entity modeling and how content authoring expresses those reusable properties remain active design work.
- A `FieldContribution` is currently generated from one selected source Phenomenon and carries that Phenomenon's identity. The POC has not yet established whether contribution identity is independent, whether a Phenomenon may provide several procedures to one Field, or how persistent procedures are edited/observed as first-class participants.
- `PocContent` groups initial values and configuration by type category; executable concept activation and runtime description still use direct POC Rust wiring. The structure is not an automatic registry.
