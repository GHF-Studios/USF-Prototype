# USF consolidation — discovery checkpoint

**Status:** working evidence and options, not an approved architecture.

**Source requirements:** [`USF-Proposed-Changeset.md`](USF-Proposed-Changeset.md).

**Repository checkpoint:** `main`, 22 December 2026. Production Core and POC source have changed substantially during consolidation. This note describes the current implementation; the bounded ECS example below remains a separate historical experiment and is not the only evidence for the current host structure.

**Requirement tracking:** [`USF-Changeset-Checklist-Review.md`](USF-Changeset-Checklist-Review.md) tracks all 82 checkboxes from the proposed changeset, the uncheckboxed domain/integration principles, the staged scenarios, and repeated cross-checks against this living research map. Revisit that checklist whenever source evidence changes; it is not a one-off summary or an instruction to create one abstraction per row.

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

- `usf-core` is a small, backend-neutral crate. It defines `FieldRead`, logical `FieldId`/`FieldInstance<R>`, `PhenomenonId`/`Phenomenon<T>`, `SemanticStateId`/`SemanticState<T, Subject>`, and separate typed `Kernel<Inputs>`/`Classifier<Inputs>` behavior contracts.
- `FieldRead` distinguishes an absent address (`Ok(None)`) from a failed sample (`Err`) and accepts both stored and computed representations. The map-backed `Field<K>` is only one implementation and has narrower address/value requirements.
- Core identity wrappers keep logical identity outside content state or representation. Semantic State additionally keeps its subject separate from its value; Core does not define uniqueness scope, subject ontology, hierarchies, lifecycle, persistence, validity, or state authority.
- Definition inventory and runtime inspection contracts remain in `usf-runtime-workbench-api`, outside Core. POC inventory describes executable content but does not bind every declared dependency/effect to a Rust signature.

### POC

- The POC stores each `Phenomenon<PointMassState>` as a private Bevy entity with stable `PhenomenonId`; entity handles do not escape the POC. The workbench hierarchy is projected from this live state, not synchronized with a second mutable actor collection.
- The authored mass-Field contributor relation is stored separately from Phenomenon state and uses stable `FieldId`/`PhenomenonId`. Field sampling and source discovery consume a shared typed Field representation; this is one POC relation kind, not a Core relationship system.
- Orbital recognition, candidate evolution, model coordination, semantic value, inspection projection, and trajectory projection now have separate POC modules. The gravity Kernel and orbital Classifier implement the distinct Core contracts, but one gravity scenario still supplies all production integration; behavior is not yet independently composed across multiple mechanisms.
- Orbital Semantic State is a typed Core `SemanticState<OrbitalSemanticState, OrbitalSemanticSubject>` value held within POC coordinator state. Its content-defined subject is the Universe in trajectory mode and the recognized pair in orbit mode. It is not a separate Bevy entity or an independently scheduled domain participant.
- `usf-bevy-host` owns generic Bevy scheduling and typed storage. `GravityState` remains the POC content adapter for commands, snapshots, Field probes, and trajectory history. Some responsibilities have dedicated integration modules, but the boundary merits a direct complexity review rather than assuming module separation is sufficient.
- Scale 0 and the 0–35 traversal remain POC schedule/content choices, not three domain hierarchies or a multiscale reality model.

These observations identify what the current architecture demonstrates and what remains open. They do not prove Bevy belongs in Core. In particular, the three constituent domains currently share identity-wrapper patterns but do not yet share an ECS lifecycle or integration contract. The two mechanism contracts provide typed evaluation/recognition seams, not participant composition, scheduling, authority, or a lifecycle model. Any further unification must preserve the distinction between identity, state, relationships, and representation; it must not merely place every fact into one larger participant struct.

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

### Living research-map constraint

The latest living-map checkpoint contains an explicit user-endorsed principle: **P46 says the USF defines canonical reality and its topology, while Bevy/ECS is a computational backend, not the public ontology.** R28.5 further says canonical positions, topology, and representation selection must not depend on public Bevy Transform or ECS concepts. B08 additionally calls for a reference-backend/Bevy-adapter comparison and a non-Bevy consumer of the backend-neutral runtime API. Together these constrain, but do not settle, the changeset's foundational-ECS question: private Bevy substrate is still possible, but stable public USF contracts and a practical non-Bevy path must remain. “Bevy in Core” and “Bevy is the ontology” are not equivalent.

### A. Bevy is foundational in `usf-core`

Bevy ECS participates in foundational implementation and integration, while the public Core still presents USF-defined identity, location, topology, and representation contracts rather than exposing Bevy ontology. One ECS basis could support Field, Phenomenon, and Semantic-State participants while preserving distinct domain meaning through typed components and relationships. This makes the dependency real and can support enforced integration through Bevy's typed access model.

Costs to investigate: component bounds, World-scoped entity handles versus persistent logical identity, the difference between static system type wiring and dynamic authored relationships, multi-hierarchy semantics, how Core avoids becoming a host/runtime application API, and how backend ECS concepts remain absent from the public ontology.

### B. Core stays backend-neutral; the POC becomes entity-based

Core keeps semantic contracts such as storage-independent Field access, while the POC gives USF concepts real entities, components, relationships, and systems inside Bevy. This retains Core's current generic value flexibility and still tests whether one ECS substrate can express the three domains.

Costs to investigate: whether Core can provide meaningful, enforceable integration contracts without ECS, and whether the boundary recreates the current split between a vocabulary inventory and executable behavior.

### C. Compare both on the same two-mass case

Implement a deliberately small, reversible comparison: the existing Resource-based baseline, an entity/component/relationship variant under a backend-neutral Core, and only the minimal Core-facing Bevy contracts required by a foundational variant. Judge both against the same gravity scenario and explicit invariants, not LOC or general ECS preference. Then recommend the Core boundary from evidence.

This is the current recommended investigation path because the user asked us to actively consider ECS but did not prescribe its placement. No architecture decision has been made yet.

## Bounded ECS entity comparison — 22 December 2026

An experimental POC example, `crates/content/usf-poc/examples/ecs_entity_gravity.rs`, expresses the two-mass case with separate typed ECS components for stable Phenomenon identity and physical state. The mass Field has its own entity, stable example-local `FieldId`, and a typed Bevy relationship whose target maintains the contributing entity set. One scheduled system snapshots related participants into the existing POC `PointMass` input, calls the existing gravity stepping implementation, and commits the results by stable Phenomenon ID. One additional valid zero-mass body is intentionally left unconnected; it would accelerate under the gravity algorithm if it were admitted to the source snapshot. It remains unchanged, so the relationship now has an observable effect.

This verifies a useful fact, not an architecture verdict: Bevy can represent a Field contribution relationship dynamically while the existing numerical Field/Kernel path remains untouched. It also makes several boundary costs concrete:

- ECS identity is still distinct from a stable domain ID. The example uses an example-local `FieldId`; it does not establish a general Field identity contract.
- The algorithm does not operate directly on ECS entities. It consumes an owned `Vec<PointMass>` snapshot and returns another, followed by a stable-ID join to commit results.
- The relationship is one target per contributing entity for this relationship type. The single-mass-Field example does not validate general many-to-many Field contribution semantics.
- The Bevy relationship stores the inverse contributor list as a maintained target component. That makes source discovery convenient, but does not decide whether a participant belongs to one shared ECS population or several domain-specific populations.
- The example adds no Semantic State, classifier, competing Kernel, or authority policy. It therefore cannot validate the hardest cross-domain requirements in the changeset.

The current Core remains unchanged and backend-neutral in this comparison. The POC still uses Bevy for app scheduling and ECS structure, while the domain algorithm receives ordinary Rust data. This supports keeping the public Core boundary open while comparing a second, more ECS-native POC variant only if it can avoid accidental identity and authority conflation. The living-map P46/R28.5 boundary rules out public Bevy ontology; B08 requires a broader portability comparison; whether Bevy should be a private Core implementation dependency remains open. This comparison does not demonstrate that the existing `FieldRead` seam is sufficient as the long-term integration contract.

Validation used Vapor Rust 1.97.0 and Bevy ECS 0.20.1. The example ran one update, printed all three states before and after, and its executable assertions confirmed finite positions, inward x displacement for the two connected masses, and unchanged position and velocity for the off-axis unconnected body. Scoped formatting and whitespace checks passed. This is a removable comparison artifact, not production architecture.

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
