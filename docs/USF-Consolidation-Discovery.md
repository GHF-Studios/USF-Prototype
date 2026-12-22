# USF consolidation — discovery checkpoint

**Status:** working evidence and options, not an approved architecture.

**Source requirements:** [`USF-Proposed-Changeset.md`](USF-Proposed-Changeset.md).

**Repository checkpoint:** `main` at `66d4c4f` on 22 December 2026. No source changes have been made for this workstream yet.

## Framing

This work is an architectural consolidation of the existing USF Core and gravity POC. Its goal is to make the named concepts cooperate under meaningful contracts before adding new simulation domains. The proposed changeset is a requirements draft: ECS placement, state ownership granularity, participant types, relationship model, storage, and execution architecture remain open.

The changeset distinguishes:

- **Constituents of reality:** Fields, Phenomena, and Semantic State. Each may contain state and functionality, form its own scale hierarchy, and participate in authored relationships.
- **Mechanisms of reality:** Kernels and Classifiers. They can act within or across constituent domains, possibly with their own persistent state.
- **Integration:** shared, enforceable contracts for how participants and mechanisms connect.
- **Authority:** the right to commit state changes, distinct from the ability to observe, request, calculate, or influence them.

The intended combination is flexible internal implementation with coherent and enforceable integration. No single direction of dependency or flow is assumed. The POC progresses from gravitational interaction and orbital semantic behavior; electrostatics and meaningful multiscale representation are later validation stages.

## Current implementation evidence

### Core

- `usf` depends on Serde and contains `FieldRead`, map-backed `Field<K>`, `PhenomenonId`, an ID-only `Phenomenon` trait, and descriptive definition inventory records.
- `FieldRead` keeps storage independent and distinguishes `Ok(None)` from an evaluation error. The map-backed Field has a stricter address bound and clones values when returning owned samples; neither is universal to computed Fields.
- Definition inventory relates concepts using string IDs and Rust type-name strings. It describes authored content but does not bind those descriptions to executable implementations or enforce their declared relationships.
- Runtime transport and graph tooling were moved outside Core in commit `db12baa`. The draft explicitly reopens the foundational ECS question, so these current package boundaries are implementation evidence rather than a settled ontology.

### POC

- Bevy currently hosts one `Resource<Vec<PointMass>>` plus one resource per typed map Field. The runtime has no USF entities/components, domain relationships, Bevy Messages, or Observers. Scale updates are manually traversed integer indices.
- Quantitative PointMass state and descriptive Phenomenon hierarchy are authored and stored separately, both contain identity, and are repeatedly joined/synchronized by Phenomenon ID.
- `GravityState` combines runtime command application, validation/parsing, observations, field probing, semantic-state projection, and trajectory history/prediction.
- `OrbitalClassifier::step` recognizes regimes, stores hysteresis/diagnostics, chooses and advances the active model, and performs handoff. The classifier is therefore also a model controller/evolution owner.
- `RuntimeCommand::SetFieldValue` handles edits to orbital Semantic State. This is an observable vocabulary leak between Fields and Semantic State.
- Scale 0 is hardcoded in generic-seeming POC runtime paths. The current integer range and reverse traversal demonstrate schedule policy, not three domain hierarchies or a multiscale reality model.

These observations identify real coupling; they do not prove which of it belongs in Core, POC, or Bevy. In particular, unifying duplicated records must preserve the distinction between identity, state, relationships, and representation; it must not merely place every fact into one larger Phenomenon struct.

## Bevy ECS evidence

The workspace currently uses Bevy ECS 0.20.1. Official documentation supports these points:

- Components and Messages require `Send + Sync + 'static`; making Bevy component storage a universal Core representation would constrain stored participant data.
- `Entity` is a World-scoped handle, not a stable cross-World logical identity. The docs recommend a separate identifier where synchronization or persistence requires identity.
- Bevy relationships provide typed links and maintained relationship targets. The canonical `ChildOf` relationship is one parent per source; separate relationship types or another structure are needed for independent hierarchies and multiple memberships.
- Queries and system parameters are typed Rust interfaces. They work well for independently authored, statically compiled systems, but dynamic component IDs alone do not provide arbitrary dynamically authored Rust behavior.
- Messages are buffered for schedule-based readers. Observer-triggered Events are reactive. Neither mechanism itself defines USF state-transition authority; Bevy documents observer ordering for observers of the same event as arbitrary.
- Schedules provide declared ordering and access-conflict management. Those mechanisms prevent unsafe concurrent data access, but do not alone define which competing model is semantically authorized to advance a fact.

Primary sources: [Bevy ECS 0.20.1](https://docs.rs/bevy_ecs/0.20.1/bevy_ecs/), [Component](https://docs.rs/bevy_ecs/0.20.1/bevy_ecs/component/trait.Component.html), [Entity](https://docs.rs/bevy_ecs/0.20.1/bevy_ecs/entity/struct.Entity.html), [Relationship](https://docs.rs/bevy_ecs/0.20.1/bevy_ecs/relationship/trait.Relationship.html), [Message](https://docs.rs/bevy_ecs/0.20.1/bevy_ecs/message/trait.Message.html), [Observer](https://docs.rs/bevy_ecs/0.20.1/bevy_ecs/observer/struct.Observer.html), and [System](https://docs.rs/bevy_ecs/0.20.1/bevy_ecs/system/trait.System.html).

## Architecture paths still open

### A. Bevy is foundational in `usf`

Core-facing contracts and domain participants use Bevy ECS types directly. One ECS basis could support Field, Phenomenon, and Semantic-State participants while preserving distinct domain meaning through typed components and relationships. This makes the dependency real and can support enforced integration through Bevy's typed access model.

Costs to investigate: component bounds, World-scoped entity handles versus persistent logical identity, the difference between static system type wiring and dynamic authored relationships, multi-hierarchy semantics, and how Core avoids becoming a host/runtime application API.

### B. Core stays backend-neutral; the POC becomes entity-based

Core keeps semantic contracts such as storage-independent Field access, while the POC gives USF concepts real entities, components, relationships, and systems inside Bevy. This retains Core's current generic value flexibility and still tests whether one ECS substrate can express the three domains.

Costs to investigate: whether Core can provide meaningful, enforceable integration contracts without ECS, and whether the boundary recreates the current split between a vocabulary inventory and executable behavior.

### C. Compare both on the same two-mass case

Implement a deliberately small, reversible comparison: the existing Resource-based baseline, an entity/component/relationship variant under a backend-neutral Core, and only the minimal Core-facing Bevy contracts required by a foundational variant. Judge both against the same gravity scenario and explicit invariants, not LOC or general ECS preference. Then recommend the Core boundary from evidence.

This is the current recommended investigation path because the user asked us to actively consider ECS but did not prescribe its placement. No architecture decision has been made yet.

## Research-map connections

- **R02 / P03–P04:** Fields provide shared, potentially causal interaction and must handle heterogeneous information.
- **R03 / P01, P05:** identity and representations must remain coherent; phenomena may have multiple aspects/representations.
- **R04 / Q08, Q24:** ownership, overlap, and authority are distinct and unresolved.
- **R05 / P06, P10, P17, P25:** scale is not just schedule traversal; cross-scale coordination and temporal cadence have separate responsibilities.
- **R06 / Q12:** kernel applicability/selection is not identical to kernel evaluation.
- **R09 / P12–P14, Q21–Q24:** quantitative and semantic state may feed back; persistent semantics and recomputable classification must be distinguished.
- **R10 / Q25–Q26:** phenomenological parentage and multiple memberships remain open.
- **R13 / Q29–Q30:** lifecycle and identity through transformations are domain-sensitive.
- **R14 / P15, P19, Q31:** shared framework responsibilities must be earned and distinguished from domain meaning.
- **R17 / Q39:** execution ordering must preserve causal guarantees.
- **R24 / Q59:** first validation should integrate indispensable responsibilities, with fidelity kept deliberately small.

The broadest unresolved pressure is the relationship among **entity identity, domain identity, representation identity, hierarchy membership, and state-transition authority**. Those must not collapse into one Bevy Entity or one all-purpose USF participant trait by default.
