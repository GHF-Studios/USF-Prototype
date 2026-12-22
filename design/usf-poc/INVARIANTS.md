# USF POC invariants

This file records the behavioral claims that the POC implementation and its
focused regression tests are expected to preserve. These are POC choices, not
general policies imposed by the USF Core.

## Phenomena, Fields, and Semantic State

- The gravity POC's authored `GravityDefinition` is held by `GravityPoc` and
  supplies both its read-only inventory projection and runtime instantiation.
  The inventory describes the authored content categories and Rust
  implementations; it does not enumerate initial Phenomenon values or claim
  to bind or validate the implementation relationships. Runtime edits apply
  to an instantiated state and do not rewrite the authored definition.

- A live `PointMass` is a Phenomenon. Its identity, mass, position, and
  velocity belong to Phenomenon state; the POC does not store a collection of
  point masses in a Field.
- The live point-mass collection is the POC's source of truth for these actors.
  The workbench-facing hierarchy snapshot derives each actor's identity,
  PointMass type, display name, parent, and properties from that state. It is
  not a second mutable Phenomenon collection that must be synchronized after
  edits, creation, removal, evolution, or reset. This is a POC projection rule,
  not a claim that all USF Phenomena have PointMass-shaped state or a universal
  parent hierarchy.
- Phenomenon identity is exposed through `PhenomenonSnapshot.id`, not as an
  editable PointMass property. The inventory, observation projection, and
  command parser share the same authored IDs for mass, position, and velocity;
  a create command cannot choose or replace its identity.
- Orbital Semantic State's top-level property IDs are shared by its inventory
  declaration and snapshot projection. The nested `OrbitalElements` record's
  IDs are shared by projection and edit decoding; that nested schema is not
  separately represented in `DefinitionInventory`.
- The `mass` Field is an exact point-source measure over finite positions and
  finite nonnegative contributions: it sums masses at the requested world
  position and returns zero elsewhere. A zero contribution is valid here;
  positive mass and identity uniqueness remain Phenomenon/physics validation.
  It is not a continuous density and does not imply a storage layout.
- The POC mass Field reports each distinct position with a contribution once.
  Gravity evaluation discovers its source positions from the same mass Field
  instance it samples, so Field data and Kernel source locations cannot diverge
  in the production adapter. This is a POC-specific discovery rule; it does
  not define Field-to-Phenomenon membership, dynamic relation changes, or a
  general contributor-enumeration contract in Core.
- `gravity-acceleration` is evaluated at the requested position by the gravity
  Kernel from scalar mass samples and a sequence of source locations. The
  Kernel does not depend on PointMass or a Field storage representation; the
  dedicated POC integration module projects PointMass values into the mass
  Field and passes source positions to the Kernel. The gravity Field module
  does not construct itself from Phenomena. No canonical grid is allocated.
  Missing input, an invalid sampled mass, and failed input sampling remain
  distinct errors.
- N-body velocity-Verlet advancement samples this computed `GravitationalField`
  at each body's current and candidate next position. Both acceleration stages
  therefore use the same MassField-to-Kernel path as direct field observation;
  the integrator publishes candidate Phenomenon state only after both field
  evaluations succeed. The exact isolated two-body semantic regime may instead
  use its separately authored Kepler evolution.
- Orbital Semantic State is derived from Phenomenon state through POC logic
  that consumes classification evidence. It is observed separately from
  Phenomena, Field samples, and the classifier's transient recognition result;
  a fallback to raw gravitational motion does not overwrite actor identity.
- The POC `OrbitalClassifier` owns only persistent recognition evidence and
  returns a typed observation. It does not choose an evolution model or
  advance Phenomena. `orbital_evolution` computes candidate N-body or Kepler
  states; the POC `OrbitalCoordinator::prepare_step` returns the next masses
  together with candidate Semantic State and model selection without changing
  the current coordinator. The POC system publishes both values after
  preparation succeeds. Trajectory history, prediction, and ideal orbit
  geometry remain in `GravityState` observation code. This is a local
  candidate/commit boundary, not a general classifier/evolution/authority
  protocol.
- The definition inventory reports the classifier's actual result type,
  `ClassificationObservation`. The coordinator is the POC integration that
  interprets that evidence and prepares Semantic State; the inventory does
  not claim that the classifier directly produces that state.
- The Bevy POC adapter stores `OrbitalCoordinator` and the most recent step
  failure as `OrbitalTransitionError`, preserving whether preparation failed in
  gravity evolution, orbital mechanics, or because coordinator state was
  inconsistent. Conversion to display text occurs only at the runtime snapshot
  and command-error boundary. A scheduled evolution
  system receives mutable ECS access to both that resource and the selected
  Phenomenon collection. It prepares the full physical/semantic candidate
  before publishing either value; a failed preparation preserves both. This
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
- The orbital POC pairs its `OrbitalSemanticState` value with Core
  `SemanticStateId`, which is distinct from the authored semantic-state
  definition ID. The same instance identity persists as the active model
  changes between N-body and Kepler regimes; the content value changes with
  that regime. Its pair is POC-owned subject information, not a Core
  subject-association or authority contract.
- The POC installs PointMass Phenomenon state at its authored
  `POINT_MASS_SCALE` before registering evolution. The Bevy host follows that
  declared scale for access and updates instead of assuming Scale 0 internally;
  this gravity content currently selects Scale 0. Installation rejects scales
  outside the one-time configured traversal so a collection cannot become
  silently inert. Unrelated map-backed Fields keep their own state.
- Core `Phenomenon<T>` carries a stable `PhenomenonId` separately from typed
  content state `T`. POC PointMass ECS state uses `PointMassState`, which has no
  embedded ID; the solver's `PointMass` values are temporary projections. A
  state replacement preserves the logical ID, while the host rejects scheduled
  candidates that change the installed ID set. IDs remain unique per installed
  typed domain only; one logical ID can appear in more than one typed domain,
  but there is no cross-domain registry or relationship contract.
- Mass A and Mass B are permanent in this POC. Other accepted Phenomena get
  monotonically increasing identities. Reset restores the authored scene but
  does not rewind the identity high-water mark.
- Accepted edits update physical state and the dependent orbital
  classification/history together. A failed physics step does not partially
  publish new Phenomenon state or advance the observed update count.

## Regression Coverage

- `field_contracts::exact_mass_measure_sums_coincident_sources_and_is_zero_elsewhere`
  fixes the POC's point-source meaning.
- `field_contracts::mass_field_source_contract_contains_only_mass_and_position`
  protects the POC Field/Phenomenon seam: `MassField` accepts projected
  `MassSource` data and does not depend on Phenomenon identity or velocity.
  `mass_field_rejects_invalid_contribution_values` rejects non-finite or
  negative mass and non-finite positions, while preserving zero as a valid
  contribution. Positive body mass and identity uniqueness remain outside the
  Field input contract.
- `field::tests::field_identity_is_separate_from_sampling_representation`
  protects the Core `FieldInstance` contract: two instances of one sampling
  representation can have distinct logical `FieldId`s, sampling delegates to
  the representation, and replacing that representation retains the ID. The
  non-Bevy consumer target also uses the public wrapper and ID.
- `phenomenon::tests::replacing_typed_state_preserves_logical_phenomenon_identity`
  protects the Core identity/state contract across typed state replacement.
  The POC host tests additionally preserve the identity set and existing ECS
  entities when publishing changed state, and permit one ID to participate in
  two typed domains. The independent non-Bevy consumer also constructs and
  reads a Core Phenomenon value.
- `semantic_state::tests::replacing_typed_state_preserves_semantic_state_identity`
  protects the Core Semantic State identity/value contract through typed
  replacement. The non-Bevy consumer exercises that contract without Bevy
  bounds. `orbital::tests::semantic_state_is_distinct_from_classifier_evidence_diagnostics_and_provenance`
  checks the POC semantic-state identity alongside classification and regime
  changes; it does not establish a general subject or authority policy.
- `field_contracts::typed_kernel_reads_unique_positions_from_a_non_map_field`
  checks the storage-independent input contract and one sample per unique
  source position.
- `field_contracts::kernel_distinguishes_absent_mass_sample_from_failed_sample`
  protects the error distinction at the Kernel boundary.
- `field_contracts::kernel_does_not_report_invalid_mass_values_as_arithmetic_overflow`
  ensures negative and non-finite mass values from an otherwise successful
  Field sample report invalid input rather than numerical overflow.
- `field_contracts::runtime_properties_create_remove_and_reset_preserve_identity_and_atomicity`
  covers property projection/editing, rejected-command atomicity, protected
  actors, removal, reset, and non-reused identities.
- `gravity_poc::tests::phenomenon_hierarchy_is_projected_from_authoritative_point_mass_state`
  verifies that the observed actor hierarchy follows the live PointMass state
  through creation and removal without a parallel mutable identity list.
- `field_contracts::malformed_actor_commands_leave_state_and_next_identity_unchanged`
  covers malformed property payloads, rejection of caller-supplied identity,
  and the allocator's failure atomicity.
- `gravity_poc::tests::exhausted_identity_space_rejects_creation_without_mutation`
  covers the allocator boundary that ordinary malformed payloads cannot reach.
- `field_contracts::every_probe_has_distinct_scalar_and_vector_results_with_local_errors`
  covers distinct probe identities, direct/Field provenance, and local errors.
- `field_contracts::mass_field_reports_overflow_and_kernel_propagates_it`
  covers overflow when individually valid coincident masses are summed.
- `definition::tests::inventory_declares_exact_content_categories_and_resolves_all_references`
  checks concrete Rust types, Kernel wiring, and Phenomenon/Field/classifier
  inputs/result type in one place, and fixes the inspected PointMass property
  set.
- `tests/authored_phenomenon.rs::one_authored_gravity_definition_drives_inventory_and_runtime_initial_state`
  checks that one non-default public POC definition supplies the inspected
  content inventory, instantiated PointMass Phenomena, and sampled gravity
  settings. It does not imply that the inventory validates implementation
  wiring or describes runtime instance values.
- `gravity_poc::tests::observation_separates_semantic_state_from_stored_and_computed_fields`
  checks that the top-level Semantic State inventory matches the fields actually
  emitted by the POC observation projection.
- `definition::tests::host_update_moves_bodies_only_at_scale_zero` and
  `composition::tests::generated_composition_installs_phenomena_before_registering_evolution`
  protect scale-local evolution and ensure generated setup installs initial
  Phenomena before registering their evolution.
- `runtime::tests::typed_phenomenon_state_and_evolution_use_the_content_selected_scale`
  ensures the host stores separately authored Phenomenon types and updates
  each at its content-selected scale, including a nonzero scale.
- `tests/authored_phenomenon.rs::external_content_can_define_and_evolve_its_own_phenomenon_type`
  compiles as a separate consumer crate and verifies that content can define
  its own `Phenomenon` type, install it at a selected scale, register typed
  evolution, advance the host, and read the resulting value without modifying
  `Universe` or exposing Bevy entity handles.
- `runtime::tests::phenomenon_installation_rejects_scales_the_host_never_visits`
  ensures content cannot install an inert Phenomenon collection outside the
  configured traversal.
- `gravity_poc::tests::failed_host_step_preserves_phenomena_semantics_time_and_history`
  protects failed-step atomicity; diagnostics may still report the failure.
- `runtime::tests::phenomenon_evolution_can_update_its_integration_resource_together`
  protects the POC host adapter's typed mutable access to Phenomenon state and
  one Bevy integration resource from the same scheduled system.
- `runtime::tests::invalid_phenomenon_identity_candidate_does_not_commit_its_resource`
  protects the host adapter's candidate boundary: when evolution violates its
  fixed identity set, neither Phenomenon values nor the cloned integration
  resource are published. This guarantee assumes both `T::clone` and the
  resource's `Clone` produce independent candidate state; shared interior
  mutability can bypass candidate isolation.
- `runtime::tests::replacing_phenomena_preserves_ecs_entities_for_stable_ids`
  protects the POC's private logical-ID-to-Bevy-entity mapping: each live
  Phenomenon is an entity, retained IDs keep their entity and unrelated
  components across a complete candidate replacement, removed IDs disappear,
  and newly added IDs get their own entity. Bevy `Entity` is not the USF
  identity. This host adapter clones the typed domain into ID order before
  evolution; candidate isolation depends on content types cloning independent
  state. It does not establish cross-domain relationships or a performance
  target.
- `gravity_poc::tests::bevy_gravity_host_matches_reference_for_phenomena_semantics_and_field_samples`
  compares the Bevy-hosted POC against a plain Rust transition loop for eight
  ticks, including the N-body to Kepler handoff. Each tick checks Phenomenon
  identities/properties, projected Semantic State, and a sampled gravity Field.
  The reference reuses the POC coordinator and numerical algorithms, so this
  protects host integration/projection consistency, not independent backend
  equivalence or shared-Definition portability.
- `tests/authored_phenomenon.rs::one_authored_definition_drives_bevy_and_plain_reference_paths`
  creates one experiment-local oscillator Definition value containing stable
  identity, initial state, and timestep. The Bevy POC host and a plain Rust
  reference path derive initial state and perform twelve transitions from that
  same value; identity and state are compared after every tick. The Definition
  is test-local and its step function is intentionally shared, so this checks
  host application of common model data, not independent numerical
  implementations or a backend-neutral `UniverseDefinition` contract. The
  adapter glue is still duplicated: the test separately installs and schedules
  the model in Bevy and manually advances the reference state.
- `examples/ecs_entity_gravity.rs` runs the separate entity/relationship host
  for eight ticks, compares the relation-selected stable identities and
  physical states with a plain Rust gravity reference, samples three
  world-space points from both computed gravity Fields after every tick, and
  confirms the unconnected Phenomenon is unchanged. Before those ticks, it
  injects invalid settings through the ECS resource and asserts that the
  reported typed failure leaves all entity state unchanged. This is adapter
  evidence for selected source composition and local failure atomicity; the
  example reuses the POC gravity algorithm and does not compare the full
  orbital Definition or establish Core ontology.
- `gravity_poc::tests::live_element_edit_updates_physical_state_and_failed_edit_is_atomic`
  protects coordinated orbital/physical edits and rejected-edit atomicity.
- `gravity_poc::tests::stable_binary_enters_orbit_mode_and_exposes_distinct_world_space_paths`
  protects the runtime projection of recorded history, short predictions, and
  ideal Kepler geometry as separate trajectory kinds, including segment and
  model provenance across the N-body-to-Kepler transition. These observations
  are produced from current POC state and do not own or advance it.
- Existing numerical/orbital regression tests additionally cover two-body
  evolution, orbital handoff, and fallback. These remain valuable behavioral
  checks after changing where physical state is owned.
- `orbital::tests::semantic_state_is_distinct_from_classifier_evidence_diagnostics_and_provenance`
  protects the independent recognition evidence, Semantic State, diagnostics,
  and provenance values across the three-tick entry hysteresis; it also checks
  that preparing a transition leaves the current coordinator unchanged.
- `orbital::tests::third_body_handoff_uses_full_n_body_candidate_on_next_tick`
  protects ready-candidate handoff to full N-body evolution without dropping
  identities or publishing a Kepler step for a three-body state.
