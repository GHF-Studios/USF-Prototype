# USF Content and Runtime Reality Consolidation

## User-directed composition refinement — 26 December 2026

This later clarification supersedes the earlier selected approach below where it calls for one heterogeneous content-unit list to drive inventory and installation. The POC Universe now groups its authored initial values and configuration in a typed `PocContent` structure by homogeneous domain category (`phenomena`, `relations`, `kernels`, `classifiers`, and `semantic_states`). Do not restore an enum/list registry or claim that this value automatically activates every Rust module. The current structure does not yet compose executable definitions: POC host installation and definition-inventory projection are separate direct Rust paths, and agreement between them remains an explicit gap. Future integration should keep individual content in focused Rust modules and use a clearer typed connection only when a concrete mismatch is resolved, not by manufacturing registry entries for stateless code.

The Field source relation is a separate `relations` category. Selected PointMass state is projected into identified `MassContribution` procedures; the Mass Field samples them and the Gravity Kernel copies them into the Gravity Field. This is the current Scale 0 POC behavior, not a Core-wide contribution abstraction. The `PointMassState` aggregate and its possible decomposition into independently authored ECS property components remain unresolved.

## Intent

Make the POC a legible example of authoring USF content in ordinary Rust. A reader should be able to open a concept file, understand its contract and behavior, compose it into the POC Universe, and rely on the same composition to install, evolve, and expose that content to the runtime workbench. The workbench must show the reality the POC actually runs, including mechanisms and authored relationships, rather than a parallel UI interpretation.

## Goals

- Keep USF Core backend-neutral and limited to contracts whose meaning is independent of the POC and Bevy.
- Keep runtime inspection inventory outside Core's simulation/lifecycle contracts; expose it through the hosted runtime boundary from the definition that created the live state.
- Keep authored POC concepts in focused Rust files under `usf-content/`, with nearby declarative data and behavior.
- Require each `UniverseDefinition` to declare its own scale identity type and scale domains, without assigning scale semantics in Core.
- Make the POC Universe the single explicit composition root for included definitions, initial state, relationships, and runtime behavior.
- Avoid maintaining separate inventories, installation lists, and UI-specific descriptions of the same authored concepts.
- Give mechanisms an honest runtime representation: stateless behavior remains stateless; stateful classifiers expose their actual state/evidence; execution and authority are observable without pretending every mechanism is an ECS component.
- Preserve typed, content-authored relationships and subjects through observation rather than flattening them into unrelated ID lists.
- Make runtime UI pages and navigation describe the actual runtime model, with shared inspection of definitions, live bindings, relationships, and accepted state.
- Keep Bevy ECS and scheduling in the Bevy host; keep simulation meaning and transition policy in the POC; keep projection and interaction presentation in the workbench UI.
- Consolidate connected over-engineering where the actual two-body POC demonstrates redundant ownership or conversion paths.
- Preserve the current Scale 0 gravity and orbital behavior; do not implement later electrostatic or multiscale scenarios.

## Non-goals

- A universal plugin, reflection, registration, transaction, graph, or authoring framework.
- Automatic registration merely because a Rust module compiles.
- A broad new ontology for Semantic State before the current orbit example yields an enforceable useful contract.
- Making Bevy types part of public USF Core meaning.
- Reintroducing tests that the owner has judged low-value. Preserve concise invariant documentation for the transitions and projections whose correctness is otherwise difficult to infer.
- Redesigning unrelated viewport controls or the workbench's overall visual theme.

## Approaches

1. **Keep the present split and add more adapters.** Each new concept would continue to need separate metadata, installation, runtime observation, and UI wiring. Rejected because it perpetuates the exact authoring-to-runtime divergence the work is meant to remove.
2. **Make the Universe composition the source of truth, and derive host installation plus inspection from it — selected.** Content remains ordinary typed Rust; the POC Universe explicitly references authored units and relationships once. A narrow POC-owned composition/host boundary turns those references into live participants and an inspectable runtime description. This follows the existing content-pack direction and requires no generated code or universal registry.
3. **Move all authored content and runtime behavior into a generic Core registry.** Rejected because it would promote POC-specific meaning and lifecycle details into Core and require abstractions before independent content demonstrates their value.

## Design

### Authoring surface

`crates/usf-poc/usf-content/` remains the browsable content pack. Concept files such as `PointMass.phenomenon.rs`, `Mass.field.rs`, `Gravity.field.rs`, `Gravity.kernel.rs`, `Mass.classifier.rs`, and `Orbit.classifier.rs` remain ordinary Rust modules with typed declarations and behavior. Small `src/usf_content/` modules are only Rust module-path adapters needed to compile these files; they do not register or activate content.

`POC.universe.rs` becomes the one semantic composition point. It names which content definitions, initial Phenomena, relationships, mechanism instances/configuration, and execution path belong to the POC. Its composition must be the input to both host installation and definition/runtime inspection. There is no independent hand-maintained inventory or second app-side composition list. The approach remains explicit: adding a file makes code available, while referencing it from the Universe makes it part of that Universe.

Content authors use the smallest applicable contract for each concept. Data-only definitions remain data. Stateless algorithms remain functions. A mechanism with persistent evidence/state may be an owned value. No universal trait is added solely to make all kinds look uniform. A focused POC example and invariant documentation should make the expected authoring steps apparent.

### Reality and relationships

The host observation preserves logical identity and domain meaning. It must not present a UI grouping root as a Phenomenon, reduce a typed Semantic-State subject to a list of Phenomenon IDs, or infer execution from declaration metadata. The POC's Universe identity/context, actual Phenomena, Fields, Semantic State, and mechanisms are separately identifiable in the runtime model.

Relationships that the POC relies on are content-authored and observable with their actual endpoints and role. This includes at least Field source/contributor membership and the Orbital Semantic State subject (Universe-scoped or pair-scoped with its source Field). The work does not prescribe a universal relationship ontology if the POC's concrete typed relationship contracts suffice. Mechanism dependencies, applicability, execution, and state are distinguished: an inventory declaration is not proof of an active binding or a completed evaluation.

Requests, accepted state changes, and notifications are not conflated. The POC transition remains the authority for its coordinated Phenomena, Semantic State, derived Fields, and stateful classification evidence. A failed candidate leaves the last accepted transition intact. Bevy messages/events, if used, are transport rather than new USF ontology.

### Responsibilities

- `usf-core`: stable backend-neutral identities and small domain/lifecycle contracts; no POC, UI, or Bevy concepts.
- `usf-poc`: concept definitions, algorithms, authored relationships, composition, and the actual transition rules.
- `usf-bevy-host`: Bevy `App`/`World`/schedule integration and the generic runtime observation/command boundary. It transports POC-provided truth without supplying gravity meaning.
- `usf-runtime-workbench`: selects and starts the POC composition.
- `usf-runtime-workbench-ui`: renders observations and sends user intent through the host boundary; it does not rebuild authoritative Fields, invent mechanisms, or own POC-specific runtime logic.

### Runtime workbench

The runtime workbench is reorganized around the objects and actions it can truthfully expose, not around an assumed one-tab-per-ontology rule. Its shared browser/inspector/view components consume one runtime projection. The projection should make definitions, live runtime instances/bindings, state, relationships, and transition/activity status distinguishable. Pages may provide useful filtered views, but selection and inspection resolve to the same runtime identities and relationships. A navigation item is retained only when it has a distinct user task and data scope.

The first implementation should use the existing two-mass POC to make these views meaningful: browse the two PointMass Phenomena, inspect sampled Mass and Gravity Fields, see the orbit classification and its actual subject/evidence, inspect the Gravity Kernel declaration and active POC transition, and follow the relevant source/subject relationships. Do not invent additional simulation domains or pretend the user can edit definitions in the runtime app.

## Constraints and rationale

- The Living Research Map and `docs/USF-Proposed-Changeset.md` remain live constraints. In particular, keep the three constituent domains distinct from mechanisms; keep authority separate from influence; distinguish declaration from activation and transport from ontology; do not assume Scale is scheduling; and use the POC's A/B scenarios without prematurely implementing C/D.
- `docs/USF-Changeset-Checklist-Review.md` must be updated from concrete code evidence after implementation. No row is complete merely because a matching type exists.
- `docs/USF-Pseudo-Architecture.md` must describe the resulting boundaries rather than preserve superseded proposals.
- Existing uncommitted changes are in-progress work and must be preserved. Do not reset, clean, or stage unrelated files.
- No tests are added. Use formatting, compile checks, documentation of critical invariants, targeted source review, and a manual workbench launch if the environment supports it. Clearly distinguish compile evidence from visual/runtime evidence.

## Builder decisions

- Keep one Rust crate for the POC. A content file is a module, not a package.
- Prefer named typed composition in `POC.universe.rs` over self-registration, linker discovery, or global mutable registries.
- Keep Bevy ECS queries and publication code out of the authored `POC.universe.rs`; a small POC runtime integration module brings that definition to life.
- Model Universe scope and Phenomenon identity with separate types. Never reserve a `PhenomenonId` value for Universe or another UI grouping node.
- Preserve semantic subjects as typed scopes/relationships through host observation and mutation requests.
- Treat the contributor set as a Field-to-Phenomenon relation, not as a Field implementation or Field declaration.
- Keep classification evidence, accepted evolution regime, and simulation transition ownership distinguishable. Preserve the current POC rule that accepted Semantic State selects the regime until a content-level counterexample justifies a different authority.
- Keep active/invoked mechanism facts separate from declaration inventory; do not infer execution from metadata.
- Only extend Core if the actual authored composition cannot express an invariant without leaking POC/Bevy-specific types. Document the concrete counterexample before doing so.
- Keep orbit semantics in the POC. Generalize only the runtime observation shape needed to preserve typed identity/relationship information.
- Keep the UI focused on clear inventory and runtime truth. Do not preserve a page solely because it already exists.
