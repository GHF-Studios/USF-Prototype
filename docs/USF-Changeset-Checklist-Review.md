# USF Proposed Changeset — checklist review

**Review state:** first evidence pass, 22 December 2026. This is a working traceability record, not an approved architecture or a claim that every absent item should become a Core abstraction.

**Checklist:** [`USF-Proposed-Changeset.md`](USF-Proposed-Changeset.md)  
**Research source and constraint:** [`USF-Living-Research-Map.md`](USF-Living-Research-Map.md), especially P46, R28.5, B08, and the proposed Stage 1 decisions.  
**Source review:** current `design/usf`, `design/usf-poc`, and `design/usf-runtime-api`; experimental ECS example is identified separately from production code.

## Status key

- **Met:** current code satisfies the stated behavior at the scope claimed.
- **Partial:** a meaningful part exists, but an explicit part of the requirement is not met or is only implicit.
- **Missing:** current Core and POC do not provide the required behavior or contract.
- **Staged:** the draft explicitly places this scenario in a later validation stage.

“Met” is deliberately narrow. It does not imply a general USF solution when the evidence is only the gravity POC. A status describes the code today, not the priority or eventual home of the requirement.

## Summary

The Core has real but narrow contracts: stable Phenomenon identity and storage-independent Field sampling. The gravity POC has real Phenomena, computed mass and gravity Fields, executable Kernel code, orbital classification, and a fallback model. The gap is primarily how these pieces integrate: many relationships are hard-coded in one content path; runtime-API inventory describes Rust types but does not bind or enforce them; Phenomenon identity remains co-located with its POC physical state; and classification evidence is interpreted by a POC coordinator that also handles evolution-model handoff.

The living research map constrains the ECS question, but does not answer every part of it. P46 says Bevy/ECS is a computational backend, not the public ontology. R28.5 protects canonical position, topology, and representation selection from depending on public ECS/Transform concepts. B08 asks for both a reference backend and Bevy adapter, plus a consumer that uses the backend-neutral runtime API without Bevy. So Bevy as public ontology is out of bounds; a private foundational Bevy substrate is still an option to investigate, provided stable USF contracts and a backend-neutral path remain real and useful. A private Bevy `Entity` could internally back or map to a stable `PhenomenonId`; it must not become that public identity or define canonical topology.

### ECS/Core comparison required by checklist item 1.3

| Path | What it means | Evidence and advantages | Costs and unresolved checks | Current disposition |
|---|---|---|---|---|
| Bevy as public ontology | Bevy `Entity`, relationships, or transforms become the public meaning of USF identity/topology/representation. | Typed ECS relations and queries offer convenient runtime composition. | Conflicts with P46/R28.5. World-scoped handles do not by themselves establish persistent USF identity. | **Reject this interpretation** unless the research map is deliberately revised by the user. |
| ECS as private foundational substrate | Core or a foundational Core layer uses Bevy storage/scheduling internally, while public USF identity, topology, and representation remain USF-defined. Private Bevy handles may back/map to stable USF IDs. | Could standardize integration and execution contracts; ECS components and relations may host domain-authored state and memberships. | `Component` payloads inherit `Send + Sync + 'static`; users may still need Bevy authoring APIs. Static system typing and dynamic runtime relations are different. ECS access conflicts do not define semantic authority. Multiple distinct domain hierarchies need more than `ChildOf`. Need prove independent backend-neutral contracts remain practical. | **Viable question, not proven.** The current spike demonstrates only one adapter shape and does not test this option. |
| Backend-neutral Core plus Bevy adapter | Core defines USF contracts; POC/runtime maps authored state and relationships into Bevy. | Preserves `FieldRead` and stable backend-neutral `PhenomenonId`; current POC already uses Bevy as host. The package boundary and source types remain Bevy-free, but no surviving independent non-Bevy consumer demonstrates their use. | Typed integration may remain POC-owned; full B08 still needs a reference backend, a second authored model, and a runtime behavior comparison. A reusable contract must avoid turning into descriptive string metadata or repetitive adapter plumbing. | **Provisional working direction**, supported by package/source boundaries only; not the final ECS decision. |

The path of Bevy as public ontology is excluded by current research evidence. The provisional working baseline is backend-neutral Core contracts plus Bevy as a POC adapter, based on the package boundary and P46/R28.5. Treat this as a reversible choice, not a completed comparison. The same gravity and orbit scenarios must still compare a reference backend with Bevy for integration quality, state authority, identity stability, and the cost of independently authored content. B08's non-Bevy consumer check is not yet demonstrated; the first ECS example does not decide the boundary.

## 1. Core boundaries — Critical

Evidence: `design/usf/src/{lib.rs,field.rs,phenomenon.rs}`; inspection contract in `design/usf-runtime-api/src/definition.rs`; POC adapters in `design/usf-poc/src/{runtime.rs,composition.rs}`.

| ID | Checklist item | Status | Evidence and remaining gap |
|---|---|---|---|
| 1.1 | Separate simulation from composition, inspection, serialization, and workbench contracts | **Met (package boundary)** | Descriptive content inventory and runtime inspection/exchange contracts live in `usf-runtime-api`; Rust graph composition lives in `usf-composition-graph`; Core retains Field sampling/identity and Phenomenon/Semantic-State identity/value contracts and has no Serde dependency. The generic ordered-map Field implementation belongs to the POC runtime because it is a storage choice. This does not claim that cross-concept simulation integration is already broad or enforceable. |
| 1.2 | Concepts independent of content/application | Partial | `FieldRead`, `FieldId`, `Phenomenon<T>`, and `SemanticState<T>` are backend-neutral Core contracts. Semantic State now has stable identity paired with content-defined typed value, but no Core behavior, subject association, derivation, invalidation, or authority contract. Kernel and Classifier still have no general Core behavior contracts. |
| 1.3 | Investigate Bevy as a possible Core foundation | Partial / open | Production POC Phenomena have private Bevy entities; stable `PhenomenonId` remains logical identity. The surviving `ecs_entity_gravity` example compares a relationship-selected source set against a plain Rust reference over eight ticks, samples the computed gravity Field, checks an unrelated Phenomenon remains unchanged, and checks one invalid-settings failure leaves the entity states unchanged. The POC host and Kernel code provide no current non-Bevy consumer or second host; earlier POC/reference and oscillator comparisons and the non-Bevy consumer were test targets removed in commit `911cc5d`. These historical results do not prove Bevy belongs in Core. Apply the P46/R28.5 constraint and source-grounded comparison in the Living Research Map; one authored Definition running on independent hosts remains unproven. |
| 1.4 | Remove needless coupling without blocking authored dependencies | Partial | Core Field and Phenomenon modules are independent. Both POC Fields and the gravity Kernel avoid a `PointMass` constructor path: a dedicated POC integration module projects PointMass values into `MassSource` and source positions. Runtime Field observation and gravity evaluation now use the same mass-Field projection helper. Other participant combinations remain unproven. |
| 1.5 | Explicit integration boundaries | Partial | `FieldRead` is a real Field-to-consumer boundary; `MassSource` is a concrete POC Field input separated from Phenomenon storage; `gravity_field_integration` owns PointMass-to-Field/Kernel assembly; public typed installation/evolution forms a narrow content-to-host boundary. `SemanticState<T>` separates logical semantic-state identity from its authored value. Broader cross-concept integration remains POC-specific. |
| 1.6 | No abstractions without behavioral/contract value | Partial | `FieldRead` has semantics. The POC's public typed `GravityDefinition` now supplies both inventory projection and runtime instantiation through one `GravityPoc` value, avoiding two independently reconstructed defaults. Inventory string IDs and Rust type-name strings still do not bind or validate implementations. |
| 1.7 | Dynamically authored relations among all five concepts | Partial | Production POC now stores Field-to-Phenomenon membership by `FieldId`/`PhenomenonId`; the mass Field relation is configurable in `GravityDefinition` and mutable in instantiated state through `SetFieldContributor`. It changes field samples and evolution source selection. No equivalent links for Semantic State, Kernel, Classifier, or other Field combinations exist, and it is not a Core integration model. |
| 1.8 | No universal direction of information flow | Partial | Field sampling itself is producer-neutral; gravity and orbital evolution currently form one fixed direction of flow. |
| 1.9 | Fields, Phenomena, and Semantic State may each carry state and functionality | Missing | PointMass Phenomena carry physical state while POC systems evolve them; Fields sample; the stateful classifier carries recognition evidence; and the coordinator carries Semantic State. No shared or independently authored participant integration demonstrates the requirement. |

The changeset also has an uncheckboxed but foundational block under §1. It is included here because it must shape the checklist answers above, rather than disappear between checkboxes:

| ID | Foundational prose requirement | Status | Evidence and remaining gap |
|---|---|---|---|
| 1.F1 | Fields, Phenomena, and Semantic State are three complementary constituent domains with their own descending scale hierarchies | Missing | Only a Phenomenon grouping tree exists; no three domain structures or semantics. |
| 1.F2 | Domain entities are ordinarily separate and linked through authored relations; multiple domain/hierarchy memberships are not categorically forbidden | Partial | Production now has one Field-to-Phenomenon membership relation kind keyed by logical IDs. There are no separate Field, Semantic-State, or hierarchy memberships and no general relationship contract. |
| 1.F3 | Distinguish hierarchical, non-hierarchical intra-domain, and inter-domain relations; domain meaning does not imply isolation | Missing | Current tree and direct function inputs do not express these distinctions. |
| 1.F4 | Kernels and Classifiers are mechanisms that can cross domains without belonging to them, and may themselves be stateful participants | Missing | Gravity Kernel is a Rust value; classifier is one POC-owned object. Neither has a general domain-independent integration contract. |
| 1.F5 | What a participant/mechanism is, how it integrates, and how it works internally are separate questions; integration should be enforceable | Partial | The POC exposes its authored `GravityDefinition` separately from concrete implementations and keeps inventory as a projection of that definition. Its Field-to-Phenomenon membership is now an executable relation, also mutable in instantiated state. Inventory strings still do not bind implementations, and no integration-validation contract spans independently authored pieces. |
| 1.F6 | Interaction/influence is distinct from authority to perform state transitions | Partial | POC command validation and candidate publication form a local authority boundary; participant-to-participant requests and competing mechanisms are not modeled. |

## 2. Phenomena — Critical

Evidence: `design/usf/src/phenomenon.rs`; `design/usf-poc/src/phenomena.rs`; `design/usf-poc/src/gravity_poc_phenomenon_integration.rs`; `design/usf-poc/src/runtime/phenomena.rs`.

| ID | Checklist item | Status | Evidence and remaining gap |
|---|---|---|---|
| 2.1 | One logical identity independent of other aspects | Partial | Core `Phenomenon<T>` pairs an immutable `PhenomenonId` with independently typed state. The gravity POC stores `Phenomenon<PointMassState>` in its private ECS manifestation; `PointMassState` has no ID field, and solver `PointMass` values are temporary projections. Identity is retained when the typed state is replaced in the Core value, and the POC's model switch leaves the live Phenomenon identities in place. The former multi-domain identity regression was removed; current production code has no relationship contract that resolves separate typed memberships as one actor, and no alternate representation/scale transition is implemented. |
| 2.2 | No synchronized quantitative/descriptive collections | **Met (gravity POC)** | The authored definition now stores only initial PointMass state; live runtime snapshots derive hierarchy/type/name/properties from current IDs. No parallel mutable Phenomenon-instance list exists. This closes the concrete gravity POC duplication, not arbitrary authored Phenomenon types (2.3) or general hierarchy membership. |
| 2.3 | Arbitrary authored types without editing Universe implementation | Partial | `DefinitionContext::install_phenomena<T>` and `add_phenomenon_system<T>` are generic over typed Phenomenon state, so the POC host API is not syntactically tied to PointMass. The former external `Charge` and oscillator consumers were test targets and were removed; no surviving independent content consumer exercises this surface. Gravity POC commands and inspection remain PointMass-specific. |
| 2.4 | Separate identity, state, relationships, representation | Partial | Core `Phenomenon<T>` keeps identity outside content state. POC `FieldPhenomenonRelations` stores Field membership by stable `FieldId` and `PhenomenonId`, separately from state and Bevy handles. This is one POC relation kind, not a standardized cross-domain relationship contract. There is still one typed payload per host domain and no alternate representation model; hierarchy remains a derived projection. |
| 2.5 | Phenomena may encapsulate state and authored functionality | Partial | Core `Phenomenon<T>` privately carries content-defined typed state, and the POC defines `PointMassState` as that payload. Evolution remains registered as separate POC systems; no content-authored behavior is encapsulated on the Phenomenon value itself. |
| 2.6 | Multiple independent interactions at once | Partial | Masses affect mass/gravity Fields and orbital classification, but only through fixed POC wiring. Per-Phenomenon entities can carry additional components without changing `PhenomenonId`, but no second independently authored interaction is currently composed. |
| 2.7 | Authored dependencies, interactions, and responses | Partial | The mass Field's authored contributor set determines which PointMass Phenomena affect all targets, and runtime membership changes take effect on subsequent steps. Other Phenomenon-to-participant relationships and response mechanisms remain absent. Preserving unrelated ECS components is not counted as authored interaction behavior. |
| 2.8 | Phenomenon scale hierarchy with descending spatial meaning | Missing | Parent links are a POC presentation grouping; integer scale context is separate scheduling. |
| 2.9 | Representation changes preserve identity | Partial | `Phenomenon::replace_state` retains identity even when the typed state changes, and POC state updates preserve entity identity. The POC has not yet implemented or exercised a true alternate representation transition. |

## 3. Fields — Critical

Evidence: `design/usf/src/field.rs`; `design/usf-poc/src/fields/{mass.rs,gravity.rs}`; `design/usf-poc/src/kernels/gravity.rs`.

| ID | Checklist item | Status | Evidence and remaining gap |
|---|---|---|---|
| 3.1 | Preserve storage-independent sampling | **Met** | Core `FieldRead` supports stored or computed Fields; the POC's ordered-map storage implements it locally, and the POC Kernel is generic over the contract. |
| 3.2 | Separate Field identity from representation | **Met (Core contract + POC use)** | Core `FieldId` and `FieldInstance<R>` pair one logical identity with a content-owned sampling representation. The wrapper delegates `FieldRead` and preserves its ID when the representation is replaced. The POC's mass and computed-gravity values use those wrappers and their IDs feed runtime Field samples. The former replacement regression was removed; current evidence is the implementation plus workspace compilation, not a live behavioral regression. |
| 3.3 | Discover Field domains and contributions | Partial | Production `MassField` reports each distinct contributed position through `MassSourceField`, while POC `FieldPhenomenonRelations` discovers selected Phenomenon contributors by Field ID. The Kernel discovers and samples addresses from the same Field representation. Discovery remains limited to the POC mass Field and its point-source input; no general Field-domain protocol exists. |
| 3.4 | Multiple independently authored sources contribute | Partial | Multiple independently identified PointMass Phenomena can contribute to one Field, and their inclusion can change in live POC state. Source types and contribution projection are still PointMass-specific. |
| 3.5 | Derive Fields from any relevant participant combinations | Partial | The POC projects the authored mass-Field contributor set into Field-owned `MassSource` values; the Kernel samples and discovers sources from the same Field instance. Runtime Field observation, gravity evolution, and the orbital coordinator's third-body differential-influence calculation use the shared mass-Field/Kernel path. Semantic State, other Fields, and heterogeneous contributor combinations remain unsupported. |
| 3.6 | Required, optional, conditional, and dynamic dependencies | Partial | Membership in the mass Field can be changed through POC definition authoring and a runtime command; removing the final contributor yields an empty source domain and zero gravitational acceleration. The gravity Kernel's mass-Field input itself remains required, and no general dependency policy exists. |
| 3.7 | Field state/functionality beyond sampling/storage | Partial | Computed mass and gravitational Fields own the source data needed for their sampling behavior; there is no general Field participant contract or authored lifecycle. |
| 3.8 | Field scale hierarchy | Missing | No Field parent/child hierarchy exists. |
| 3.9 | Kernels avoid storage/source representation coupling | **Met (gravity POC Kernel)** | `GravityKernel` consumes a `MassSourceField`, which combines the storage-independent sampling contract with source-address discovery; it no longer takes PointMass values, concrete storage, or a separately assembled address iterator. Its 3D location type and gravity output remain content-specific. |
| 3.10 | Semantics for absent, zero, unavailable, invalid | Partial | The Core `FieldRead` contract states that `Some(0)` is present, `None` is absence, and `Err` means sampling failed. The POC gravity Kernel distinguishes a missing sample (`None`), invalid sampled mass (negative/non-finite), and upstream sample error; the mass Field returns zero away from sources. Typed gravity/orbit causes now survive POC transition preparation and resource storage, then become strings at the runtime boundary. Runtime Field observations still expose textual errors, missing-scale behavior remains local, and there is no shared outcome taxonomy. |

## 4. Kernels — Critical

Evidence: `design/usf-poc/src/kernels/gravity.rs`; `design/usf-poc/src/gravity.rs`; `design/usf-poc/src/orbital.rs`.

| ID | Checklist item | Status | Evidence and remaining gap |
|---|---|---|---|
| 4.1 | Kernel meaning beyond metadata | Partial | `GravityKernel` executes; the runtime-API Kernel description is descriptive only, with no general behavioral contract. |
| 4.2 | Express dependencies and effects | Partial | The Rust signature consumes the mass Field through `MassSourceField` and returns a computed gravity Field; the concrete Kernel type declares its input/output Field IDs, and the inventory projects those declarations. Authoritative state effects remain outside this Kernel evaluation contract. |
| 4.3 | Dynamic authored dependencies/applicability/interactions | Partial | Runtime-authored mass Field contributor membership changes which Phenomena supply gravity and invalidates the current orbit regime. Kernel identity, field dependency, and applicability remain fixed; there is no general dynamic Kernel composition. |
| 4.4 | Interact with Fields, Phenomena, Semantic State, others | Partial | Gravity evaluates from the mass Field; POC integration derives that Field from the Field-to-Phenomenon relation. The orbital coordinator's third-body influence evidence now samples the same unsoftened mass Field through the gravity Kernel, then changes Semantic State/model when membership makes an isolated orbit invalid. This is a concrete gravity POC path, not a general Kernel interaction contract. |
| 4.5 | Multiple Kernels on overlapping domains | Missing | Softened/exact variants are methods, not independently composed overlapping Kernel participants. |
| 4.6 | Evaluation separate from authoritative advancement | Partial | Gravity Field evaluation and integration are separate; orbit recognition and candidate evolution are separate POC implementations. `OrbitalCoordinator::prepare_step` returns candidate physical and semantic state without mutation, and the POC system publishes both after preparation succeeds. Typed gravity, orbit, and invalid-coordinator-state errors survive candidate preparation. No general Kernel evaluation/authority contract is established. |
| 4.7 | Alternative Kernels for one physical process | Partial | Kepler and softened N-body alternatives exist; they are not independent Kernel implementations or selection contracts. |
| 4.8 | Independent authoring, composition, substitution | Missing | POC behavior is fixed; no Kernel substitution contract exists. |
| 4.9 | No exclusive Phenomenon ownership assumption | Partial | Gravity returns candidate state for its input set, but the wider authority/composition contract is absent. |

## 5. Classifiers — High

Evidence: `design/usf-poc/src/orbital.rs`; trajectory projection in `design/usf-poc/src/gravity_poc.rs`.

| ID | Checklist item | Status | Evidence and remaining gap |
|---|---|---|---|
| 5.1 | Separate classification, evolution, selection, trajectory management | **Partial** | `OrbitalClassifier::observe` returns `ClassificationObservation`; `orbital_evolution` computes N-body/Kepler candidates; `orbital_coordinator` interprets evidence and proposes model/Semantic-State transitions without mutating current state. `orbital_semantics` owns the typed semantic value, while `orbital_inspection` projects it to the runtime API and does not participate in simulation. The `gravity_poc_trajectory` integration module projects recorded history, short predictions, and ideal Kepler geometry as separate runtime trajectory kinds. History ownership and model selection remain in `GravityState`/the POC coordinator, so these roles are clearer but not independently composable. The inventory describes the classifier's actual result type rather than claiming that it directly produces Semantic State. |
| 5.2 | Classify arbitrary relevant subsets | Partial | Takes a slice, but only recognizes exactly two bodies and has no authored subset selection. |
| 5.3 | Consume/interact with arbitrary authored participants | Missing | Input is only point masses/settings. |
| 5.4 | Persistent evidence and hysteresis | Partial | Three-tick entry evidence persists within runtime; no broader persistence policy. |
| 5.5 | Coexisting classifications | Missing | One active pair/model state is represented. |
| 5.6 | Make results available to other mechanisms | Partial | `ClassificationObservation` is consumed by the POC coordinator, which prepares Semantic State and model transitions; this remains one fixed integration path, not a general mechanism interface. |
| 5.7 | Independently establish/invalidate/revise results | Missing | Classification is changed during stepping/handoff; no independent lifecycle contract. |

## 6. Semantic State — High

Evidence: `design/usf-poc/src/orbital.rs`; semantic snapshots in `design/usf-poc/src/gravity_poc.rs`.

| ID | Checklist item | Status | Evidence and remaining gap |
|---|---|---|---|
| 6.1 | First-class simulation state | Partial | Core `SemanticState<T>` pairs stable instance `SemanticStateId` with a typed authored value, and the orbital POC uses it for the value that affects active evolution. Runtime snapshots and edit commands distinguish this instance ID from the authored semantic-state definition ID. Classifier evidence, diagnostics, and provenance remain distinct. The semantic value now has its own POC module and is separate from the classifier/evolution integration coordinator and the runtime inspection projection. The wrapper still does not define subjects, derivation, invalidation, persistence, or authority, and there is no general runtime participant contract. |
| 6.2 | Associate with actors, relations, collections, regions | Partial | Current snapshot associates one state with a pair; other scopes do not exist. |
| 6.3 | Derive from quantitative state | **Met (POC case)** | Orbital elements/classification derive from the next physical state. |
| 6.4 | Influence quantitative state | **Met (POC case)** | Active orbital/N-body model controls evolution; typed `SetSemanticStateValue` requests update physical state through POC validation and a prepared transition. This is local content behavior, not a Core authority contract. |
| 6.5 | Carry internal state and authored functionality | Partial | Semantic data exists; transition behavior is on the `OrbitalCoordinator` rather than an independently authored semantic participant. |
| 6.6 | Authored dependencies and responses | Missing | Classifier only consumes PointMass slice/settings. |
| 6.7 | Semantic-state scale hierarchy | Missing | Snapshot subject IDs are not hierarchical semantic state. |
| 6.8 | Validity/invalidation semantics | Partial | Clearing active orbit state on handoff encodes local invalidation; no explicit general validity lifecycle. |
| 6.9 | Preserve relevant state through representation/regime changes | Partial | Core `SemanticStateId` remains stable as the POC value changes between N-body and Kepler regimes, while model-specific pair/elements are cleared on fallback. Phenomenon IDs and trajectory history also persist through the existing handoff. No general transfer policy identifies which semantic details must survive. |
| 6.10 | Distinguish authoritative state from diagnostics | Partial | Diagnostics/provenance are separate structs; active model is both semantic state and evolution control. |

## 7. Authority and ownership — Critical

Evidence: `design/usf-poc/src/definition/gravity.rs`; POC candidate validation/publication; Bevy backend usage.

| ID | Checklist item | Status | Evidence and remaining gap |
|---|---|---|---|
| 7.1 | Explicit state-evolution authority | Partial | One scheduled POC system gets typed query access to Phenomenon instances and mutable `GravityTransitionState`, reads an ID-ordered candidate, then publishes the prepared candidate and coordinator. The write path is explicit in this POC, but there is no general authority contract. |
| 7.2 | Prevent conflicting state advances | Partial | Typed Bevy query/resource access constrains conflicting writes within the scale schedule; candidate publication checks the fixed Phenomenon identity set before committing the retained entity components or staged integration resource. The host's outer scale traversal is an exclusive `&mut World` system, and no policy resolves competing mechanisms or multiple contributions. |
| 7.3 | Multiple mechanisms contribute one transition | Missing | Gravity/orbit produce complete alternative next-state vectors, not coordinated contributions. |
| 7.4 | Separate request/influence from authority | Partial | Runtime commands request Phenomenon and Field membership edits; the POC validates IDs and performs the state transition, including invalidating orbital semantics. This is still a host command boundary, not a participant authority model. |
| 7.5 | Communicate without unrestricted internal access | Missing | No general request/response/change communication contract. The POC evolution system receives a typed Phenomenon query and typed mutable `GravityTransitionState` resource; this is a local integration boundary, not a standardized participant communication contract. |
| 7.6 | Investigate Bevy communication/systems as foundations | Partial / in progress | Systems/queries/resources are used and ECS APIs researched; Messages/Observers are not used. None alone defines semantic authority. |
| 7.7 | Transfer authority between models | Partial | N-body↔Kepler handoff is coordinated by one POC `OrbitalCoordinator`; no independent authority-transfer protocol exists. |
| 7.8 | Preserve identity/state across handoff | Partial | Phenomenon IDs, the semantic-state instance ID, and some trajectory history survive N-body↔Kepler handoff; model-specific pair/elements are recalculated or cleared. This is a POC-local transition rule, not a general authority-transfer guarantee. |
| 7.9 | Consistent failed transition semantics | **Met (existing POC boundary)** | Production POC commands and evolution prepare/validate candidates before publishing them. The surviving executable ECS relationship example injects invalid settings and compares every entity's identity and physical state before and after the rejected update. This is scoped POC/example behavior, not a general USF rule; no automated test currently exercises the production transition boundary. |

## 8. Scale — High

Evidence: `design/usf-poc/src/runtime.rs`; `design/usf-poc/src/definition.rs`.

| ID | Checklist item | Status | Evidence and remaining gap |
|---|---|---|---|
| 8.1 | Separate Scale from iteration/scheduling | Missing | Integer `SpatialScale` is traversed as schedule order. |
| 8.2 | Remove generic Scale 0 assumptions | **Met (POC host boundary)** | PointMass installation now records its content-selected scale; the host's read and evolution paths match that value rather than checking index zero. Installation rejects scales outside the one-time configured traversal, preventing silently inert collections. Gravity content still explicitly selects Scale 0, and the POC's exact-pair policy is tied to that authored scale. This does not define general multi-scale Phenomenon behavior. |
| 8.3 | Mechanisms declare applicable scale domains | Partial | Generic Field systems accept ranges and PointMass content declares its state scale; there is no general mechanism applicability contract. |
| 8.4 | Multi-scale Phenomenon and Field representations | Missing | No such representations exist. |
| 8.5 | Three respective descending hierarchies | Missing | Only a grouping tree exists for Phenomena; no three domain hierarchies. |
| 8.6 | Authored within/across-hierarchy relations | Missing | Neither hierarchy structure nor cross-hierarchy relations exist. |
| 8.7 | Relate representations of the same reality | Missing | No alternate/coarse representations. |
| 8.8 | Prevent contradictory scale realities | Missing | The current integer schedule is not multiple represented realities, so there is no mechanism to prevent contradictions if alternate representations are introduced. |
| 8.9 | Do not restrict Scale prematurely to spatial magnitude | Missing | The current type is explicitly `SpatialScale(i32)`; non-spatial meaning is not modeled. |

## 9. Composition and execution — High

Evidence: `design/usf-poc/src/{composition.rs,definition.rs,runtime.rs}` and `design/usf-composition-graph`.

| ID | Checklist item | Status | Evidence and remaining gap |
|---|---|---|---|
| 9.1 | Runtime independent of particular Phenomenon types | Partial | The host's storage, access, replacement, and evolution registration are generic over `Clone + Phenomenon + Send + Sync + 'static`; each installed instance has a private ECS entity and ID-sorted snapshots. Evolution callbacks receive a mutable slice and retain runtime ID-set validation. Candidate isolation depends on independent `Clone` semantics; shared interior mutability can bypass it. No surviving independent content consumer exercises the generic host surface: the former `Charge` and oscillator consumers were test targets and were removed. The POC host also requires Bevy-compatible types and is not a backend-neutral Core integration contract. |
| 9.2 | Compose behavior, not only initialization | Partial | The generic host accepts content-authored typed evolution callbacks, and graph-generated Rust registers the production POC's setup/evolution. The former oscillator experiment shared one model Definition value between the Bevy host and a plain reference loop, but that test target was removed. Current source does not demonstrate one shared Core/runtime Definition consumed by independent backends, independent processes, or interchangeable behavior. Evolution callbacks mutate a fixed-size slice of candidate Phenomena alongside their content behavior. |
| 9.3 | Separate data, execution, and state-access dependencies | Partial | Typed graph values and Field-use declarations exist; general effects/state authority are not represented. |
| 9.4 | Explicit correctness-relevant ordering | Partial | Graph establishes installation before evolution registration; no general multi-system ordering contract. |
| 9.5 | Common interaction mechanism for independent processes | Missing | Beyond FieldRead and typed graph glue, content is directly wired. |
| 9.6 | Dynamic authored runtime interactions | Partial | Production POC relations allow runtime changes to the mass Field contributor set, and evolution, Kernel input, Field observation, and trajectory prediction all consume the same membership. The command exists in runtime API, but the workbench does not yet expose or display contributor links; only this Field/Phenomenon relation kind is supported. |
| 9.7 | Use appropriate Bevy capabilities | Partial / in progress | App, schedules, resources, and per-Phenomenon entities provide the POC host and state-access boundary; a separate example uses a relationship to select Field contributors and matches their multi-tick state/Field results against a plain reference. Messages, Observers, and lifecycle facilities lack a direct comparison, and no Bevy facility alone defines semantic authority. |
| 9.8 | Avoid rebuilding Bevy infrastructure | Partial | Bevy supplies App, schedules, systems, and resource access. The POC now stores its coordinator/error channel as a resource instead of sharing them through `Arc<Mutex<_>>`; custom scale traversal and host adapters remain local choices that need justification. |
| 9.9 | Reduce Rust/metadata duplication | Partial | Inventory Rust type names come from concrete Rust types, and the classifier declaration reports `ClassificationObservation` rather than a false Semantic State output link. Field, Kernel, and Classifier definition IDs are constants on their executable POC types and the inventory reads those constants; the computed gravity Field and gravity Kernel also own their concrete Field dependency IDs, while the orbital Classifier owns its Phenomenon input type ID. PointMass property IDs are shared across inventory, snapshot projection, and command parsing; top-level orbital Semantic State IDs are shared across inventory/projection, and nested `OrbitalElements` IDs across projection/edit decoding. The public POC `GravityDefinition` is the one authored value held by `GravityPoc` for both inventory and instantiation. The former non-default-definition integration regression was removed; this is now source-level wiring evidence only. Descriptions and typed property conversions remain content-authored separately; the inventory does not declare the nested `OrbitalElements` schema or validate implementation wiring, and there is no general metadata binding/validation contract. |
| 9.10 | Keep execution replaceable where meaningful | Partial | Pure numerical modules avoid Bevy; POC runtime and content registration depend on Bevy-specific context. |

## 10. Progressive validation scenarios

| Scenario | Status | Evidence and remaining gap |
|---|---|---|
| A — gravity interaction | Partial | The N-body velocity-Verlet step samples a computed `GravitationalField` built through the MassField and GravityKernel at both acceleration stages; a POC-authored Field-to-Phenomenon relation chooses sources independently from evolved targets. Changing membership invalidates orbital semantics, and trajectory prediction uses the same source set. Composition remains PointMass-specific, with no general participant composition or visible workbench relationship editor. |
| B — semantic optimization | Partial | Orbit and softened N-body alternatives preserve IDs, but classifier, selection, evolution, and trajectory provenance are coupled; authority is implicit. |
| C — gravity plus electrostatics | Staged | Explicitly deferred until A/B architecture is coherent. |
| D — meaningful coarse representation | Staged | Explicitly deferred as a more ambitious later test. |

## Second-pass reflections before changing production architecture

The checklist is not a request to add 82 Core types. Re-reading it against the current code produces several cross-cutting constraints that any implementation must respect:

1. **Public ontology and private substrate are different decisions.** P46/R28.5 rule out Bevy Entity/Transform as public USF ontology for identity, topology, and representation. They do not categorically rule out an internal Bevy mapping or dependency. B08 requires that any such choice be tested against a backend-neutral consumer and reference backend.
2. **Identity cannot be repaired by merging records blindly.** The duplicate point-mass and hierarchy records are a real defect, but one large Phenomenon struct would conflate domain identity, internal physical state, hierarchy, and representation. Domain records may live on different ECS entities while sharing a stable logical ID and authored links.
3. **Sampling and contribution are separate contracts.** `FieldRead` is a strong, small sampling contract. Source discovery, contributions, and participant relationships are not sampling addresses and should not be crammed into it by default.
4. **Classification is not model ownership.** The orbit path remains the clearest responsibility pressure point. Classification evidence and observation now live in `OrbitalClassifier`; candidate physical advancement lives in `orbital_evolution`; model selection, semantic transition and segment/time provenance remain in the POC's `OrbitalCoordinator`. Results are available without the classifier advancing physical state, but no general integration or authority contract follows from this split.
5. **Bevy scheduling is not semantic authority.** Query access tracking and a single writer make a current transition safe; they do not decide whether overlapping Kernels may contribute, who commits, or how failed/competing transitions resolve.
6. **Scale hierarchy is not a 36-step schedule.** Current scale integers neither represent nested reality nor establish relationships among Field, Phenomenon, and Semantic-State hierarchies. Avoid naming schedule refactors “multiscale.”
7. **Inventory is not implementation binding.** Rust type-name strings now derive from concrete Rust types, but property names and runtime projection are still duplicated declarations. Before adding a metadata generation/registry layer, prove which relationships must be inspected or validated and whether Rust types/traits can eliminate that duplication directly.
8. **A/B are the immediate architecture tests.** The draft explicitly stages C/D. Use them as foresight constraints, not reasons to build electrostatics or coarse-graining infrastructure now.

### Prose requirements that are not checkbox rows

The checklist above accounts for every checkbox in §1–§9. The draft also makes important uncheckboxed claims; these remain live constraints and are not silently downgraded:

- §2: a Phenomenon is an irreducible logical actor, not necessarily one Rust object or storage unit.
- §3: a Field remains meaningful whether stored, computed, analytical, discretized, or aggregated.
- §4: a gravity Kernel should not need to understand everything a mass-bearing Phenomenon is or does.
- §5: recognizing an orbit and evolving it are distinct responsibilities even when integrated.
- §6: Semantic State is not merely cached inspection metadata.
- §7: ownership granularity is intentionally unresolved; the requirement is clear authority with broad authored interaction.
- §8: integer traversal is not multiscale simulation; Scale must not be prematurely narrowed to spatial magnitude.
- §9 and implementation approach: order/decomposition are open; avoid both speculative later-stage infrastructure and restrictions that block C/D; prioritize coherent code and integrated evidence over checkbox-counting.
- §10: A/B consolidate existing content first; C electrostatics and D coarse representation are later validation stages, not immediate feature scope.
- Overarching guidance: no abstraction count or LOC target; use Rust and Bevy where they provide genuine value; preserve internal implementation freedom behind enforceable integration.

### Research-map cross-check

This changeset is a USF Core/POC consolidation request, not approval to implement the living map's entire Stage 1 research roadmap. The map is a constraint and evidence ledger; its broader scenarios remain distinct from this POC's A–D validation sequence.

| Research-map evidence | Consequence for this changeset | Current evidence / open work |
|---|---|---|
| P46; R28.5 | Canonical USF identity, topology, position, and representation selection cannot be public Bevy ontology. Private Bevy mapping remains open. | The production POC uses stable `PhenomenonId` beside private Bevy entities; no canonical topology contract has been tried. An experiment-local oscillator Definition value fed Bevy and plain-loop paths in a former test target, now removed. No Core/runtime Universe Definition has run on two hosts, and the second authored model has not used a surviving neutral extension boundary. |
| B08 whole-system experiment | Compare a reference backend with a Bevy adapter through experimental interfaces that do not pass Bevy entities/components/transforms; add a second toy model through the same extension contracts. | Not done. The surviving ECS example checks one Bevy relationship adapter against the direct pure gravity solver, including one local failed-update atomicity probe. The oscillator probe that shared a test-local Definition value across Bevy and plain-loop paths was removed with the tests. Neither executes one Universe Definition through independent runtime backends or exercises a neutral execution-host extension contract. The bounded experiment design and its historical probe evidence are recorded in the Living Research Map; neither selects architecture. |
| B08 portability check | A consumer without Bevy must still use typed Fields and the backend-neutral runtime API; inspect dependency graph and API, not just successful execution. | The former `usf-runtime-api/non_bevy_consumer.rs` target was removed with the test cleanup. Current source still has a Bevy-free `usf` Core and `usf-runtime-api` depends only on `usf`, but there is no surviving external consumer demonstrating typed Field and Phenomenon use without Bevy. The old consumer is historical positive evidence for that narrow surface only; no non-Bevy Phenomenon host or backend comparison exists. |
| R24 / Stage 0 | Choose bounded integrated scenarios, oracle/invariants, resource assumptions, and unresolved blockers before claiming broad architectural validation. | The surviving executable ECS example compares relation-based source selection against a plain Rust reference through eight gravity ticks and samples the computed Field; it shares POC algorithms and does not establish independent backend equivalence. Earlier POC/orbit and oscillator comparisons were tests and are now historical only. No Core/runtime Universe Definition runs on two hosts, no second model crosses a neutral extension boundary, and semantic authority remains unvalidated. |
| B01–B07 | Broader research scenarios concern generation, propagation, feedback, responsibility, continuity, fallback/conflicts, and bounded evolution. They must not be conflated with the changeset's staged scenarios A–D. | Most are outside this consolidation slice; identity continuity, responsibility/authority, semantic feedback, and execution limits remain pressure points rather than newly approved features. |

This cross-check changes the ECS question materially: `usf` being backend-neutral today is useful evidence toward B08, not proof that the current contracts are sufficient. Conversely, making Bevy foundational is not automatically inconsistent with P46; it becomes inconsistent if public canonical meaning depends on ECS handles/components/transforms, or if B08's genuinely non-Bevy consumer requirement cannot be demonstrated.

### Re-read log

Use this as a deliberate repeated review, not a one-time checklist transcription. Each pass should change the evidence or narrow a decision; merely repeating the same conclusion is not progress.

1. **Coverage pass:** all 82 checkboxes across §§1–9 are represented exactly once; the §10 scenarios are tracked separately because they are a progressive catalogue, not checkboxes. The uncheckboxed §1 domain/integration foundation is now explicitly represented as 1.F1–1.F6.
2. **Ontology pass:** trace each concept/domain/mechanism statement across the checklist. The key distinction is three constituent domains versus two kinds of mechanism; shared ECS infrastructure must not erase domain meaning or imply that Kernels/Classifiers are constituents.
3. **Map pass:** apply P46/R28.5 and B08 together. This excludes public ECS ontology while leaving a private Bevy substrate possible only with a real neutral contract and portability comparison.
4. **Responsibility pass:** repeatedly trace data, behavior, representation, relationship, classification, and authority. Existing overlaps point to concrete seams, but do not by themselves justify a universal participant trait, global registry, or central scheduler.
5. **Scope pass:** use A/B to improve existing gravity/orbit content. Keep C/D staged; use them to detect restrictions, not as justification for speculative infrastructure.
6. **Evidence pass:** distinguish current POC behavior, prototype-only evidence, research-map scenarios, and missing contracts. A passing example cannot promote an untested requirement to “Met.”

The next review pass should begin from the actual source for each proposed implementation slice and recheck all rows it could affect, plus the relevant map constraints. Any changed status should cite new code evidence or a deliberately revised requirement; no row should be marked met merely because a type with the right name exists.

### Current implementation checkpoint — 22 December 2026

The production slices and evidence checks are recorded chronologically in the [Living Research Map](USF-Living-Research-Map.md), entries 14–37. Together they move descriptive inventory out of Core, keep editable properties separate from exposed identity, align Semantic State inventory/projection keys, correct the classifier result boundary, put transition state behind a POC Bevy resource, map each typed PointMass Phenomenon to a private ECS entity, let external Rust content author typed Phenomena/evolution, decouple the mass Field input from the full PointMass record, move PointMass-to-Field/Kernel assembly into an explicit POC integration module, preserve typed failure causes through candidate preparation, exercise an independently authored scalar oscillator through the existing POC host, compare the relationship-selected ECS gravity adapter over eight ticks with a local rejected-update atomicity probe, constrain scheduled typed evolution to fixed membership, make the oscillator's shared model data explicit across Bevy and plain execution paths, consolidate Mass Field construction so runtime observation and gravity evaluation cannot maintain separate PointMass projections, move trajectory DTO construction into a dedicated POC integration module, introduce explicit Field identity independent of POC sampling representations, give Core Phenomena a stable identity separate from their typed state, give Semantic State a typed Core identity/value contract used by the orbital POC, and make one configurable gravity POC definition value drive both inventory inspection and runtime initialization. Scalar mass and vector gravity remain separate computed Fields, and gravity evolution samples that computed field. No general participant framework, cross-domain identity registry, semantic subject-association contract, authority contract, or public Bevy ontology has been added.

For recent slices, one POC system prepares a complete transition before publishing, and a typed entity-backed adapter preserves stable IDs and unrelated per-Phenomenon components. Typed `Query`/`ResMut` access improves local integration boundaries, while the host's outer scale traversal remains exclusive. Checklist 7.1/7.2 remain Partial and 7.5 remains Missing: Bevy access control and components do not establish a general USF communication or authority model. Checklist rows and the map keep those limits explicit.

At the time this checkpoint was recorded, before the later test cleanup, validation with Vapor Rust 1.97.0 passed: `cargo +1.97.0 test --locked --workspace --quiet` runs 159 tests across Core, POC, runtime API, both workbenches, the non-Bevy consumer, and Field contracts. The `ecs_entity_gravity` example was run in the preceding checkpoint. Scoped Rust formatting checks pass for the changed POC source and integration-test files, and `git diff --check` passes. A package-wide `cargo fmt --check -p usf-poc` still reports formatting differences in untouched POC modules under Rust 1.97's formatter; those unrelated files are not changed here. Core regressions protect Field, Phenomenon, and Semantic State identity/value contracts through representation or typed-state replacement. The non-Bevy consumer constructs and reads all three backend-neutral contracts; `cargo tree -p usf-runtime-api` contains only `usf`. POC host regressions check that candidate evolution cannot change the installed Phenomenon ID set and that state replacement retains private ECS entities and attached components. The existing orbital transition regression now carries one Semantic State identity through classification and model-regime changes. The external integration consumers verify content authorability through the public POC host surface; one compares a scalar authored model against a plain Rust reference loop. The ECS example checks relationship-selected source composition, world-space Field samples, and unchanged unrelated Phenomena over multiple ticks. The Field regressions protect contribution-only input, invalid-value distinction, and related behavior. Transition tests also verify that gravity and orbit causes remain distinguishable after coordinator preparation.

## Next pass

Select the next code slice from the actual source and a fresh pass over the changeset checklist, the uncheckboxed integration principles, and the relevant Living Research Map constraints. Preserve the staged boundary: use A/B to consolidate existing gravity/orbit content, and keep C/D as foresight constraints rather than immediate feature work. Each slice must name the evidence it improves, keep Core changes narrowly justified, and record which claims remain open. No checklist status should change without matching code evidence and a re-read of its map dependencies.


## Current cleanup note — 22 December 2026

At the user's direction, this checkout no longer contains automated Rust tests. All 159 `#[test]` functions and their `#[cfg(test)]` modules/helpers were removed, together with the runtime API's explicit integration-test target and the runtime UI's test-only POC dependency. This changes neither the status of any USF Proposed Changeset requirement nor the architectural evidence those rows describe: the previous tests are now historical evidence only. `design/usf-poc/INVARIANTS.md` retains invariant prose without claiming live regression coverage.

The near-20,000 figure is Rust source lines, not USF Core size. Before cleanup, tracked Rust files totaled 18,917 lines: runtime workbench UI 8,482; POC 6,321; compile-time workbench 1,870; composition graph 1,146; runtime API 654; Core 437; runtime workbench binary 7. The test cleanup removed 6,368 Rust source lines in total (including adjacent test-only helper code). A full tracked-file count was 28,186 lines, including 5,048 lines of Markdown and 3,950 generated `Cargo.lock` lines. The largest contributors are the workbench UI and POC; Core itself was 437 Rust lines. After removal, 12,549 Rust lines remain: runtime UI 5,949; POC 3,567; compile-time workbench 1,323; composition graph 1,146; runtime API 339; Core 218; runtime binary 7. Total tracked content is 21,688 lines, including Markdown and the lockfile. These counts describe the audited checkout and are not a quality judgment or a target.

The Living Research Map contains historical test outcomes in earlier dated slices. Those results are intentionally retained as historical records, with a new current-state entry appended to clarify that no tests remain.
