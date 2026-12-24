# USF POC invariants

This file records intended behavioral claims for the POC implementation. These
are POC choices, not general policies imposed by the USF Core. The statements
below explain design invariants; they do not claim independent verification.

## Authoring map

- `phenomena.rs` owns the PointMass Phenomenon state and its declaration;
  `fields/` owns Field types and their declarations; `kernels/gravity.rs` owns
  the gravity algorithm and Kernel declaration; the classifier modules own
  their classifier data and behavior; `orbital_semantics.rs` owns the orbital
  Semantic-State value and declaration.
- `definition.rs` is the pure Rust data for the authored gravity scene and its
  configuration. `definition/inventory.rs` only gathers the declarations made
  beside those concepts; it is not a second source of concept metadata.
- `bevy/gravity.rs` is the POC-to-host integration. It states, in executable
  Rust, how this content is installed and which evolution callback joins it.
  `usf-bevy-host` still owns the Bevy app and schedule.

Adding content should mean adding its Rust data/behavior and including its
declaration in the POC inventory where required. It should not require an
editor-only schema, generated registration, or UI-owned simulation logic.

## Phenomena, Fields, and Semantic State

- The gravity POC's authored `GravityDefinition` is held by `GravityPoc` and
  supplies its read-only inventory and runtime instantiation. The inventory is
  authored in this crate from the IDs and Rust types used by the concrete
  Phenomena, Fields, Kernels, Classifier, and Semantic State. It does not
  enumerate initial Phenomenon values or prove that implementation behavior
  matches the descriptive relationships. Runtime edits apply to an
  instantiated state and do not rewrite the authored definition.

- A live `PointMass` is a Phenomenon with uniform spherical extent. Its
  identity, radius, average density, position, and velocity belong to
  Phenomenon state. The POC's `mass_classifier::classify` function is the
  canonical derivation of total mass as `4/3 π r³ρ`, consumed by both
  Phenomenon state and Mass Field source data. The POC does not store
  Phenomena in a Field.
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
- A `MassSource` carries the sphere's center, radius, and average density as
  the procedural source description. `MassField` samples that description,
  while `GravityKernel` copies the same source definitions into the computed
  acceleration Field. The Kernel does not infer a procedure from sampled
  density values. This source-discovery contract is POC-specific and does not
  define a general Field-domain contract in Core.
- The POC authors Field-to-Phenomenon contribution membership separately from
  Phenomenon state. Relations use `FieldId` and stable `PhenomenonId`; Bevy
  entity handles are not the link. The initial `mass` Field membership comes
  from the `GravityDefinition`, and a runtime command can change membership in
  the instantiated state. Field sampling, Kernel discovery, N-body evolution,
  exact-orbit eligibility, and trajectory prediction all use that same
  membership set. Every live PointMass remains an evolution target even when
  it does not contribute to the mass Field.
- `GravityDefinition` exposes mass-Field contributor authoring and read-only
  membership inspection. Its internal relation collection is keyed by Field
  ID, but the gravity POC currently consumes only the `mass` Field; it cannot
  silently author operational-looking links for other Fields.
- A `GravityDefinition` is constructible only when its settings and initial
  PointMass Phenomena are valid and its authored mass membership can produce
  both initial Field representations. It samples the computed Gravity Field
  at every initial PointMass location before accepting the definition. This
  includes rejecting a non-finite coincident-source mass sum or initial
  acceleration. Replacing settings or Field contributors validates a
  candidate before updating the definition. Runtime installation therefore
  installs both Fields as one invariant of this POC definition; it does not
  silently omit a failed Field and defer the error until stepping. Later
  positions can still produce numerical sample errors and remain subject to
  runtime transition failure handling.
- Changing the `mass` Field contributor set invalidates the current orbital
  classification before the next evolution step. N-body motion then uses the
  newly authored source set. Zero-valued contributions remain valid Field
  samples, but do not count as gravitational influence for orbit eligibility.
  Kepler evolution applies to an active pair only when that pair is the
  complete set of positive-mass contributors; other live Phenomena remain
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
  changing the current coordinator. The POC integration system publishes
  those candidates only after preparation and identity validation succeed.
  The host stores Semantic State independently from the coordinator and
  installs the system against the explicitly selected Phenomenon and Semantic
  State scales. Trajectory history, prediction, and ideal orbit geometry
  remain in `GravityState` observation code. This is a local candidate/commit
  boundary, not a general classifier/evolution/authority protocol.
- The classifier's required number of consecutive observations is authored
  by `GravityDefinition` as an `OrbitalClassifierDefinition`. Runtime and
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
- The accepted active model is stored exactly once in `OrbitalSemanticState`.
  The classifier supplies a candidate observation; the selector decides a
  transition; the coordinator prepares it; and evolution consumes the
  accepted model from Semantic State. Classifier evidence, coordinator
  diagnostics, and trajectory provenance remain separate. Keeping the current
  regime in Semantic State lets it influence quantitative evolution without
  a competing regime value in the coordinator. This is the Gravity POC's
  current-state design, not a universal rule that all model choices are
  Semantic State.
- An orbital Semantic State is coherent only when trajectory mode has a
  Universe subject and no orbital elements, or Kepler mode has a pair subject
  and valid elliptic elements; barycenter values must be finite in either
  mode. Candidate preparation rejects incoherent input before evolution and
  rejects an incoherent result before final POC publication. This is the
  current orbital POC's validity rule, not a general Semantic-State lifecycle
  contract.
- The POC gravity Kernel consumes source definitions attached to a mass Field,
  not a Phenomenon state type. The current content defines one Phenomenon type,
  PointMass, and one `MassFieldContributors` set selecting which PointMass
  identities source the mass Field. Every live PointMass remains an evolution
  target; contributor membership controls Field sourcing and dependent
  gravity/orbit behavior.
- `ClassificationObservation` represents either no candidate with a reason or
  a candidate paired with positive consecutive-observation evidence and its
  nonzero required threshold. A confirmed candidate is derived from those
  counts; callers cannot construct an observation with readiness but no
  candidate, or a candidate with zero evidence.
- The definition inventory reports the classifier's actual result type,
  `ClassificationObservation`. The coordinator is the POC integration that
  interprets that evidence and prepares Semantic State; the inventory does
  not claim that the classifier directly produces that state.
- Orbital recognition receives both its selected Phenomenon values and the
  logical identity of the Field whose authored relation selected them. Entry
  evidence is keyed to the Field and pair together. The resulting Semantic
  State subject retains both, and Kepler continuation requires that same Field
  identity and contributor pair. A changed Field identity prepares an N-body
  fallback before the old orbit subject is replaced. This is the gravity POC's
  concrete integration rule, not a Core-wide dependency or authority protocol.
- Orbital semantic data, its runtime inspection projection, and the POC
  coordinator are separate modules. `OrbitalClassifier` produces evidence;
  `OrbitalCoordinator` integrates that evidence with model selection and
  candidate evolution, but does not own the Semantic State instance. The
  inspection projection adapts the hosted semantic value to the runtime API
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
  `gravity_poc_commands` decodes runtime API payloads and routes them into
  POC-owned typed validation and state transitions; runtime DTO types do not
  enter the gravity solver or Field implementations. Runtime creation and
  removal currently cover the POC's PointMass type. This is not a general
  Phenomenon lifecycle contract.
- Content evolution callbacks receive a mutable slice of the ID-ordered,
  cloned Phenomenon candidate. This lets content change Phenomenon state but
  prevents adding or removing values through the callback; those lifecycle
  changes stay on the runtime command path. The host still checks candidate
  identity uniqueness and equality with the installed identity set before
  publication, since a callback can replace an element's ID. This is a POC
  host boundary, not a Core evolution contract.
- Runtime Field edits use `SetFieldValue`; edits to semantic values use the
  separate `SetSemanticStateValue` command and identify the observed subjects.
  The POC rejects semantic edits whose subject identities no longer match the
  active orbital pair. An orbital semantic value is never routed through a
  Field ID.
- Orbital Semantic State inspection includes the source Field identity in its
  typed value projection. The Phenomenon pair remains a separate subject list;
  the Field is a domain relation, not another Phenomenon subject.
- `SetFieldContributor` mutates the POC's `MassFieldContributors` set in live
  Universe State. The adapter checks the requested Field ID and Phenomenon
  identity; the POC-owned set stores only Phenomenon IDs because this content
  has one contributing Field. An empty set means no mass sources. Changing the
  set resets orbital semantics, while reset restores the authored Definition.
  The runtime snapshot exposes the set as mass-Field membership.
- Phenomenon create, removal, and property edits prepare a candidate together
  with the next mass-contributor set before replacing the live ECS
  manifestations. Orbital continuity is evaluated from the actual mass Field
  sources and active pair: changing a non-contributing Phenomenon preserves an
  unchanged isolated pair and its classifier evidence in either regime, while
  a changed pair invalidates orbital semantics and new external mass
  contributors force the prepared N-body regime. Non-source targets remain
  present across a Kepler step and move under the pair Field. This is the
  gravity POC's content-specific transition policy, not a Core authority
  contract.
- The orbital POC pairs its `OrbitalSemanticState` value with Core
  `SemanticStateId` and a content-defined `OrbitalSemanticSubject`, which is
  distinct from the authored semantic-state definition ID. The subject is the
  Universe in trajectory mode and the active Phenomenon pair in orbit mode.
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
- The `kernels::gravity::evaluate` function accepts a typed Field instance and
  rejects it unless its logical ID is the authored mass Field ID. Successful evaluation returns a
  `FieldInstance<GravitationalField>` with the gravity Field's stable ID, so
  callers cannot accidentally label this Kernel's result as another Field.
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
  duplicates its ID and physical values. The Bevy adapter stores ID and state
  separately as ECS components and reconstructs the same typed Core value at
  the content boundary. A state replacement preserves the logical ID, while
  the host rejects scheduled candidates that change the installed ID set. IDs
  remain unique per installed typed domain only; one logical ID can appear in
  more than one typed domain, but there is no cross-domain registry or
  relationship contract.
- The Bevy host stores each typed manifestation's `PhenomenonId` and
  `PhenomenonState<T>` in separate components. State publication retains the
  identity component. No representation conversion is currently defined by
  the POC; PointMass is its only authored Phenomenon type.
- Mass A and Mass B are permanent in this POC. Other accepted PointMass
  Phenomena get monotonically increasing identities through the runtime
  command path. Reset restores the authored scene but does not rewind the
  identity high-water mark.
- Accepted edits update physical state and the dependent orbital
  classification/history together. A failed physics step does not partially
  publish new Phenomenon state or advance the observed update count.
- The Bevy host owns the `World` and schedule and hosts `GravityRuntime` as a
  resource. Scheduled evolution stages candidate PointMass Phenomena,
  Semantic State, and GravityRuntime together through the host's candidate
  system. The POC's `bevy::gravity` integration installs the authored Fields,
  Semantic State, Phenomena, runtime resource, and evolution callback in one
  readable Rust function. It also prepares and publishes the dependent Field
  representations after scheduled evolution. Runtime Phenomenon and Semantic
  State edits use POC transition preparation and host publication APIs; the
  POC does not own a second `World` or schedule. Field publication is a
  separate host operation after scheduled evolution, so this is not a general
  atomic transaction across arbitrary domains. It remains a concrete POC
  boundary, not a general USF Core authority contract.
