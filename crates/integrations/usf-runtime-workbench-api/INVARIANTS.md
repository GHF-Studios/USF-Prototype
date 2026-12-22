# Runtime API invariants

This crate is the integration seam between an authored Universe Definition,
its live State, and a generic runtime host. It is not USF Core and it does not
define POC simulation policy or UI rendering behavior.

- Inventory access does not instantiate or mutate live state.
- A `ClassifierDefinition` describes its classifier's Rust result type. It does
  not imply that the result is a Semantic State value or that the API binds the
  classifier to a Semantic State definition; content integration owns such
  interpretation and any resulting state transition.
- Content applies runtime commands and allocates new Phenomenon identities;
  hosts receive the allocated identity from a successful creation outcome.
- A Phenomenon snapshot owns projected property values. Those properties stay
  Phenomenon state and do not become stored Field entries as a side effect of
  observation.
- A Semantic State snapshot carries an instance identity separately from the
  authored definition ID that describes its value. Edit commands target the
  instance identity; the subject list remains content-validated observational
  context and does not imply ownership or authority.
- Field probes carry caller IDs. Each sample retains its own success or local
  evaluation error, regardless of response order.
- Reset, stepping, and command validation remain content responsibilities;
  this crate transports intent and reports outcomes.
- A downstream consumer can implement `UniverseDefinition` and `UniverseState`
  without Bevy while using a computed `FieldRead` whose addresses are unordered
  and whose values are local, non-thread-safe values. Bevy-specific storage
  bounds belong to an adapter, not these contracts.

The focused tests protect those host/content boundary behaviors and one
non-Bevy downstream consumer path. DTO variants, trajectory record
construction, or enum round-trips are not tested merely because a type exists.
The POC semantic edit path checks that a definition ID cannot be substituted
for an instance ID, and the workbench targets the observed instance.
