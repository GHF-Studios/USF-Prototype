# Runtime workbench protocol invariants

This app-owned module connects a statically linked Universe Definition to its live State and the runtime workbench. It is not USF Core, POC domain policy, or UI rendering. The protocol is shaped by this app's inspection and state-editing needs; its current placement does not claim to be a reusable external host API or prove a non-Bevy consumer path.

- Inventory access does not instantiate or mutate live state.
- A `ClassifierDefinition` describes its classifier's Rust result type. It does not imply that the result is a Semantic State value or bind the classifier to a Semantic State definition; content integration owns such interpretation and any resulting transition.
- Content applies runtime commands and allocates new Phenomenon identities; the workbench receives the allocated identity from a successful creation outcome.
- A Phenomenon snapshot owns projected property values. Those properties stay Phenomenon state and do not become stored Field entries as a side effect of observation.
- A Semantic State snapshot carries an instance identity separately from the authored definition ID that describes its value. Edit commands target the instance identity; the subject list remains content-validated observational context and does not imply ownership or authority.
- Observation snapshots do not trigger Field evaluation. A view requests a Field value at an address through `UniverseState::sample_field`; any address layout belongs to that view's representation.
- Reset, stepping, and command validation remain content responsibilities; this module transports intent and reports outcomes.
- Current protocol types and the app's POC implementation compile together in the runtime-workbench package. Their separation is by module responsibility, not an asserted backend portability boundary.

The POC semantic edit path checks that a definition ID cannot be substituted for an instance ID, and the workbench targets the observed instance. DTO variants and enum round-trips are not invariants merely because a type exists.
