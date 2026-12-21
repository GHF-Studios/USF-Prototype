# USF — Proposed Changeset

I'd formulate this as a **USF Core & POC architectural consolidation changeset**, rather than a feature expansion.

The objective is to make the existing concepts genuinely work together before introducing substantially more functionality.

I'd also distinguish between **requirements** (what must become true) and implementation decisions (how we achieve them). We shouldn't prematurely cement the latter.

## 1. Core boundaries

*Priority: Critical*

- [ ] Separate fundamental simulation contracts from composition, inspection, serialization and workbench integration contracts.
- [ ] Ensure that fundamental USF concepts can exist independently of any particular content implementation or application.
- [ ] Investigate whether Bevy ECS and relevant surrounding Bevy crates should constitute foundational dependencies of USF Core, rather than merely serving as external runtime implementation details.
- [ ] Eliminate unnecessary dependencies between fundamental modules without restricting meaningful, content-authored dependencies between their respective simulation participants.
- [ ] Introduce explicit integration boundaries wherever multiple fundamental concepts need to interact.
- [ ] Avoid introducing abstractions that have no meaningful behavioral or contractual purpose.
- [ ] Allow Fields, Phenomena, Kernels, Classifiers and Semantic State to interact with and depend on one another through dynamically established, content-authored relationships.
- [ ] Avoid prescribing a universal direction of dependency or information flow between these concepts.
- [ ] Allow Fields, Phenomena and Semantic State to encapsulate both internal state and functionality, rather than imposing a rigid architectural distinction between state-bearing and behavior-bearing concepts.

The Core should express what USF **is**, not primarily how applications interact with it.

### Foundational architectural consideration — ECS

Bevy ECS should be considered a potentially foundational part of USF itself, rather than merely an implementation detail of its runtime.

Consider the following tentative mapping:

| USF concept | Potential ECS foundation |
|---|---|
| Identity | Entities and persistent identifiers |
| Internal state | Components |
| Functionality | Systems and Observers |
| Communication | Events and Messages |
| Scale hierarchies | Entity relationships |
| Authority | Controlled state mutation |
| Dependencies | Queries and relationships |
| Evolution | Schedules and systems |

This is **not a prescribed implementation**. It is an observation that Bevy already provides mechanisms remarkably close to many of our requirements.

Perhaps the most interesting possibility is that Fields, Phenomena and Semantic State could all share a common underlying architectural nature, while retaining fundamentally different domain meanings.

They could all be stateful, functional, hierarchical participants in an ECS universe.

Their differences would arise from **what they represent and how they interact**, rather than necessarily from three fundamentally different technical infrastructures.

Actively investigate this possibility throughout the architectural consolidation. Its implications potentially extend across all ten sections of this changeset. Do not treat it as an optional integration task to revisit after establishing the Core architecture.

### Foundational architectural consideration — Domains and enforceable integration

Distinguish between two fundamental architectural categories:

- **Constituents of reality:** Fields, Phenomena and Semantic State.
- **Mechanisms of reality:** Kernels and Classifiers.

The former constitute three complementary domains of one reality, each with its own descending spatial scale hierarchy. Ordinarily, each domain should have its own ECS entities, connected through content-authored relationships, without categorically prohibiting multiple domain or hierarchy memberships.

Distinguish hierarchical, non-hierarchical intra-domain and inter-domain relationships. Domain membership establishes meaning, not isolation.

Kernels and Classifiers operate within and across these domains without necessarily belonging to them. They may themselves be stateful ECS entities. The distinction is ontological rather than technical.

**Freedom of implementation should not imply freedom of integration.**

- What a participant or mechanism **is** should be well-defined.
- How it **integrates** should be standardized and enforceable.
- How it **works internally** should remain flexible.

Investigate how Rust's type system, visibility rules and typed interfaces, alongside Bevy ECS, can enforce these principles without relying exclusively on conventions. Supplement compile-time enforcement with composition-time and runtime validation wherever appropriate.

Distinguish the ability to interact with or influence simulation state from the authority to perform actual state transitions.

Seek enforceable architectural contracts without unnecessarily prescribing internal implementations, enabling independently authored content to remain coherent as the codebase grows.

## 2. Phenomena

*Priority: Critical*

- [ ] Establish a unified logical identity for each Phenomenon, independent of its representation, classification, hierarchy and scale.
- [ ] Eliminate the need to manually synchronize separate quantitative and descriptive Phenomenon collections.
- [ ] Support arbitrary, independently authored Phenomenon types without modifying the Universe implementation.
- [ ] Separate Phenomenon identity, state, relationships and representation.
- [ ] Allow Phenomena to encapsulate internal state and content-authored functionality.
- [ ] Allow Phenomena to participate in multiple independent interactions simultaneously.
- [ ] Allow Phenomena to depend on, interact with and respond to other simulation participants through content-authored relationships.
- [ ] Organize Phenomena into a scale hierarchy, where nesting implies descending spatial scale.
- [ ] Ensure that changing a Phenomenon's representation does not inherently change its identity.

A Phenomenon should be an irreducible logical actor, not necessarily an irreducible Rust object or storage unit.

## 3. Fields

*Priority: Critical*

- [ ] Preserve the existing storage-independent sampling contract.
- [ ] Establish a distinction between a Field's logical identity and its underlying representation.
- [ ] Support discovering relevant Field domains and contributions, rather than exclusively sampling known addresses.
- [ ] Allow multiple independently authored sources to contribute to the same Field.
- [ ] Allow Fields to derive their values from Phenomena, other Fields, Semantic State or other relevant simulation participants, including combinations thereof.
- [ ] Allow these dependencies to be required, optional, conditional or dynamically established according to content-authored rules.
- [ ] Allow Fields to encapsulate internal state and content-authored functionality beyond sampling and storage.
- [ ] Organize Fields into a scale hierarchy, where nesting implies descending spatial scale.
- [ ] Ensure that Kernels do not unnecessarily depend on concrete Field storage or source representations.
- [ ] Establish explicit semantics for absent, zero, unavailable and invalid Field values.

Fields should be meaningful simulation entities regardless of whether they are stored, computed, analytical, discretized or aggregated.

## 4. Kernels

*Priority: Critical*

- [ ] Establish what constitutes a Kernel beyond its designation in definition metadata.
- [ ] Make Kernel dependencies and effects explicitly expressible.
- [ ] Allow Kernel dependencies, applicability and interactions to be dynamically established and content-authored, rather than prescribed by the framework.
- [ ] Allow Kernels to depend on and interact with Fields, Phenomena, Semantic State and other relevant simulation participants.
- [ ] Support multiple Kernels operating on overlapping domains.
- [ ] Separate interaction evaluation from authoritative state advancement.
- [ ] Allow alternative Kernels to represent the same underlying physical process.
- [ ] Allow Kernels to be independently authored, composed and substituted.
- [ ] Prevent Kernel implementations from assuming exclusive ownership of participating Phenomena.

A gravity Kernel should not need to understand everything that a mass-bearing Phenomenon is or does.

## 5. Classifiers

*Priority: High*

- [ ] Separate classification from numerical evolution, model selection and trajectory management.
- [ ] Allow classification to operate on arbitrary relevant subsets of the Universe.
- [ ] Allow Classifiers to consume and interact with any relevant simulation participants through content-authored dependencies.
- [ ] Support persistent classification evidence and hysteresis.
- [ ] Allow multiple classifications to coexist for the same Phenomenon or collection of Phenomena.
- [ ] Make classification results available to other simulation mechanisms.
- [ ] Allow classifications to be established, invalidated and revised independently.

Recognizing an orbit and evolving an orbit should be distinct responsibilities, even when tightly integrated.

## 6. Semantic State

*Priority: High*

- [ ] Establish Semantic State as a first-class form of simulation state.
- [ ] Support Semantic State associated with individual Phenomena, relationships, collections and regions.
- [ ] Allow Semantic State to be derived from quantitative state.
- [ ] Allow Semantic State to influence quantitative state.
- [ ] Allow Semantic State to encapsulate internal state and content-authored functionality.
- [ ] Allow Semantic State to depend on, interact with and respond to other simulation participants through content-authored relationships.
- [ ] Organize Semantic State into a scale hierarchy, where nesting implies descending spatial scale.
- [ ] Establish explicit validity and invalidation semantics.
- [ ] Preserve relevant Semantic State across changes in representation and simulation regime.
- [ ] Distinguish authoritative Semantic State from purely descriptive or diagnostic information.

Semantic State must not be reduced to cached inspection metadata.

## 7. Authority and ownership

*Priority: Critical*

- [ ] Establish explicit authority over the evolution of simulation state.
- [ ] Prevent competing mechanisms from independently advancing the same underlying state inconsistently.
- [ ] Allow multiple mechanisms to contribute to an authoritative state transition.
- [ ] Distinguish the ability to initiate, request or influence a state transition from the authority to actually perform that transition.
- [ ] Allow independently authored simulation participants to communicate, request actions, respond to requests and react to changes without requiring unrestricted access to one another's internal state.
- [ ] Investigate Bevy ECS Events, Messages, Observers, Systems and related mechanisms as potential foundations for these interactions and authority boundaries.
- [ ] Support transferring authority between alternative simulation models.
- [ ] Ensure that authority transfers preserve identity and relevant state.
- [ ] Establish consistent failure semantics for incomplete or unsuccessful state transitions.

I would deliberately leave the precise granularity of ownership unresolved for now. This is a requirement to satisfy, not necessarily a new type or module to implement.

The objective is to permit broadly unrestricted, content-authored interaction between simulation participants while maintaining clear responsibilities and authority over actual changes to the Universe.

## 8. Scale

*Priority: High*

- [ ] Separate Scale from iteration order and scheduling.
- [ ] Eliminate hardcoded Scale 0 assumptions from generic runtime infrastructure.
- [ ] Allow simulation mechanisms to declare their applicable scale domains.
- [ ] Allow Phenomena and Fields to have meaningful representations across multiple scales.
- [ ] Establish Fields, Phenomena and Semantic State as three respective scale hierarchies, where nesting implies descending spatial scale.
- [ ] Allow meaningful, content-authored relationships within and between these hierarchies without requiring them to be structurally identical.
- [ ] Establish relationships between representations of the same underlying reality.
- [ ] Prevent independent scale representations from evolving into contradictory realities.
- [ ] Avoid prematurely restricting Scale to spatial magnitude.

Traversing 36 integer indices does not, by itself, constitute multiscale simulation.

## 9. Composition and execution

*Priority: High*

- [ ] Generalize the POC runtime so that it does not explicitly depend on particular Phenomenon types.
- [ ] Support composition of simulation behavior, not merely initialization.
- [ ] Distinguish data dependencies, execution dependencies and state-access requirements.
- [ ] Make execution ordering explicit wherever it affects correctness.
- [ ] Establish a common mechanism through which independently authored simulation processes interact.
- [ ] Support dynamically established, content-authored interactions rather than requiring every relationship to be statically prescribed by the framework.
- [ ] Investigate and make appropriate use of the capabilities already provided by Bevy ECS and its surrounding ecosystem, particularly scheduling, systems, queries, relationships, events, messages, observers and application lifecycle management.
- [ ] Avoid unnecessarily recreating infrastructure that Bevy already provides.
- [ ] Minimize manually maintained duplication between Rust implementations and definition metadata.
- [ ] Keep execution infrastructure replaceable independently of domain definitions wherever doing so is meaningful and does not undermine the benefits of foundational ECS integration.

## 10. POC validation

*Priority: Progressive*

The POC should demonstrate the architecture through a small number of deliberately chosen scenarios.

These scenarios constitute a progressively more ambitious validation pipeline, not a collection of immediate implementation goals. Architectural consolidation should precede unnecessary content expansion.

### Scenario A — Gravitational interaction

Independent Phenomena contribute to Fields, which participate in Kernel-driven evolution.

**Scope:** Improve and consolidate the existing gravitational content. No new simulation domain is required.

### Scenario B — Semantic optimization

Orbital classification enables alternative evolution without changing Phenomenon identity or introducing conflicting authority.

**Scope:** Improve and consolidate the existing orbital and semantic content. No new simulation domain is required.

### Scenario C — Independent interaction

Gravity and electrostatics coexist, affect shared Phenomena and compose without domain-specific runtime modifications.

**Scope:** A subsequent validation stage requiring additional content. Attempt this once the preceding architectural consolidation and validation stages provide a sufficiently coherent foundation.

### Scenario D — Multiscale representation

A collection of Phenomena has a meaningful coarser representation without becoming a second, independently evolving reality.

**Scope:** A considerably more ambitious subsequent validation stage. Attempt this only once the preceding stages establish sufficient architectural confidence.

These should serve as architectural acceptance tests, not merely visual demonstrations.

Do not prematurely implement the infrastructure anticipated by later scenarios merely to satisfy hypothetical future requirements. Equally, do not knowingly introduce architectural restrictions that would unnecessarily prevent those scenarios from becoming achievable.

---

## Implementation approach

The ordering of the ten preceding sections provides a reasonable initial orientation, but it does not prescribe a rigid implementation sequence.

Exercise independent engineering judgment regarding the ordering, decomposition and execution of individual tasks. Explore, prototype, review, refactor and revisit earlier decisions wherever doing so improves the resulting architecture.

Prioritize the quality, coherence, understandability, changeability and extensibility of the resulting code over adherence to any predetermined implementation process.

Treat the requirements as expressions of architectural intent rather than isolated checkboxes to maximize. Where requirements interact, overlap or appear to conflict, investigate their underlying intent and seek a coherent resolution.

Keep the primary focus on USF Core and USF POC. Workbench changes should primarily follow from improvements to the underlying architecture, rather than drive or constrain it unnecessarily.

## Overarching architectural guidance

Approach the architecture with an open mind. Neither the number of abstractions nor the number of lines of code is an objective in itself.

Introduce, consolidate, restructure or remove traits, types, registries, managers, descriptors, modules and integration mechanisms according to their actual architectural value.

Favor coherent, understandable solutions whose complexity is justified by the responsibilities they fulfill. Explore the capabilities of Rust, Bevy ECS and the surrounding ecosystem before committing to bespoke mechanisms, but do not assume that existing mechanisms are necessarily sufficient or appropriate for every requirement.

Seek architectural simplicity without sacrificing expressiveness, and expressiveness without introducing unnecessary complexity.

Otherwise, we'll end up with an Enterprise Java Universe™.

This is a tentative requirements draft, not an approved specification. I've deliberately left storage, scheduling, ownership granularity, trait design and module organization open. Electrostatics is my proposed validation domain, not an inherent USF requirement.
