# USF Vision Reconciliation — Discussion Research

**Status:** Research brief for sequential human/AI discussion. This is not an approved architecture, implementation plan, or TODO checklist.

**Evidence snapshot:** USF-Prototype main at 7db58fb; USF-ECS-Prototype main at 9769b97. The USF-ECS worktree has an unrelated untracked rust_out artifact. No source code was changed for this research pass.

## Purpose

The two prototypes contain substantial progress, but the existence of an ECS wrapper and typed USF concepts does not yet show that the intended USF authoring model is coherent or pleasant. This brief puts current evidence beside unresolved meaning so we can resolve the architecture sequentially before deriving an implementation checklist.

Keep these levels distinct throughout discussion:

1. **Substrate facility:** what Bevy or Rust makes possible.
2. **USF concept proposal:** what the USF-facing name is intended to mean.
3. **Accepted contract:** what content authors can rely on.
4. **Demonstrated composition:** what the POC actually composes, executes, and exposes as accepted state.

A substrate facility does not settle USF ontology. A proposed ontology does not become a contract until its responsibility and invariants are clear. A runnable example does not prove a general contract unless it exercises the relevant variation.

## 1. Current architecture, in brief

### USF Core

Core is ECS-independent and currently supplies small typed contracts for Field identity/sampling, Phenomenon identity/state, Semantic-State identity/subject/value, Kernel evaluation, Classifier evaluation, and Universe Definition/State lifecycle. The contracts intentionally leave storage, scheduling, relationships, and publication policy open.

Evidence: crates/usf-core/src/{field,phenomenon,semantic_state,kernel,classifier,universe}.rs.

### USF POC

POC content is mostly ordinary Rust definitions under crates/usf-poc/usf-content/. PocContent has typed groups for Phenomena, relations, Kernels, Classifiers, and Semantic States. A POC transition prepares a complete candidate and one integration path preflights and publishes its participants coherently.

There are still distinct handwritten paths for the content value, inspectable inventory, Bevy installation, transition preparation, and runtime observation. They agree by convention and current code, not by a general binding mechanism.

Evidence: crates/usf-poc/usf-content/universes/POC.universe.rs:20-68,258+; crates/usf-poc/src/bevy_integration.rs:40-69,113-207; crates/usf-poc/src/runtime/transition.rs:23+.

### USF-ECS

The second prototype is a broad USF-owned authoring wrapper over Bevy ECS/App. Its semantic module adds early wrappers for a Phenomenon marker, Field representation, accepted Semantic State, and typed Universe composition. The example can install a small semantic gravity scene from one composition value, but it is not the POC migrated intact and does not yet establish a general relationship, authority, scale, or inspection model.

The semantic Phenomenon wrapper is a kind marker plus logical identity on an ECS entity; its intended property state can live in other components. The POC's Core Phenomenon value instead holds an aggregate PointMassState. Neither shape should be selected as universal solely because one is already implemented.

Evidence: crates/usf-ecs/src/semantic/{phenomenon,field,semantic_state,universe}.rs; examples/content/src/main.rs:240-288,389+,449+,513-516; docs/architecture/usf-ecs-semantic-dialect.md.

## 2. Foundational question: what does Scale mean?

### Current evidence

- Core requires a UniverseDefinition-associated Scale type and a declared scale-domain list. Core assigns no spatial, hierarchical, or scheduling meaning (usf-core/src/universe.rs:5-14).
- The first prototype host provides SpatialScale(i32), ScaleContext, and ScaleUpdate. Its authored traversal sets the current context and runs one schedule per listed scale; numeric labels do not establish order (usf-bevy-host/src/lib.rs:40-69,168-182,274-283).
- The POC declares only Scale 0. That is its content choice, not a Core-wide default (usf-poc/usf-content/universes/POC.universe.rs:18,63-68).
- USF-ECS's semantic UniverseComposition has an associated Scale type and scale-domain list, but its semantic dialect example uses an opaque small integer and does not yet give scale participation a broader meaning (usf-ecs/src/semantic/universe.rs:10-21; examples/content/src/main.rs:244-247,280-288,513-516).
- The changeset asks both for descending spatial hierarchies for Fields, Phenomena, and Semantic State and for avoiding an early restriction of Scale to spatial magnitude (USF-Proposed-Changeset.md:175-189). Those are compatible only if the terms are carefully distinguished; they can conflict if one Scale axis is expected to mean both.

### Three semantic models to compare

**A. Scale as authored domain identity.** A scale label says where a participant/mechanism representation is declared or applicable. Ordering, hierarchy, physical extent, temporal progression, and observer resolution are separate relationships or contexts. This preserves generality but requires explicit links between representations when those links matter.

**B. Scale as ordered regime.** A scale is inherently larger/coarser or smaller/finer, likely spatial and perhaps temporally coupled. Traversal and aggregation may follow the order. This aligns with multiscale intuition but risks forcing observer, temporal, computational, and non-spatial meanings onto one axis.

**C. Scale as execution partition.** A scale is a host-provided context used to group or schedule work. It carries no guarantee about hierarchy or alternate representations. This describes the current first-host machinery honestly, but it does not yet express multiscale reality.

These models can be partially composed, but only after we decide which meanings are independent and what relationship makes them coexist.

### Proposed discussion order

1. Does a scale label merely identify a domain, or does it assert that some reality is coarser/finer than another?
2. Do Fields, Phenomena, Semantic State, and mechanisms share one scale assignment, or can their scopes differ?
3. Is the scale hierarchy a semantic relationship, an execution order, both, or neither?
4. Which distinctions must Core guarantee, and which belong to a Bevy-facing dialect or POC content?

Relevant existing research-map questions: Q04-Q06, Q15-Q16, Q28, Q55-Q58, Q71. These should be reconciled, not duplicated.

## 3. Events, Messages, relationships, and authority

### Keep five concepts separate at first

1. **Occurrence in represented reality:** something happened in the simulated domain. It may have identity/history if the content says so.
2. **Notification/trigger:** a computational signal used to run observers or reactions.
3. **Queued message:** buffered communication delivered when reader systems run, with queue lifetime and ordering concerns.
4. **Request/proposal and response:** a participant asks for a candidate change and receives acceptance, rejection, or a result.
5. **Accepted state transition:** the responsible authority validates and publishes a coherent change.

These may be connected, but their names and guarantees should not be collapsed because Bevy has similarly named APIs.

### Current POC behavior

The POC does not use Bevy Messages, Events, or Observers for its simulation transition. Its transition path gathers current participants, prepares one candidate, preflights identity and dependent Field coherence, then publishes Phenomena, Semantic State, Fields, relations, and transition bookkeeping. Runtime commands synchronously ask POC content to prepare and apply edits. This is a local POC authority path, not a general USF protocol.

Evidence: crates/usf-poc/src/bevy_integration.rs:1-15,40-69,113-207; crates/usf-poc/src/runtime/transition.rs:63-178; crates/usf-poc/src/runtime/commands.rs:24-49,135-168.

### Current USF-ECS mechanisms

USF-ECS offers buffered Message<T>, triggered Event<T>, global/entity-targeted observers, lifecycle observation, commands, and persistent relationships. WorldMut::trigger and Commands::trigger differ in timing: the former triggers now, the latter queues a trigger for deferred command application. Relationship links and reverse indexes persist; they are not merely notifications.

Bevy 0.20.1 describes Messages as buffered pull-based communication with per-reader cursors. It warns that unordered writer/reader systems can race across the buffer update. Event observers are trigger-oriented. These scheduling/transport semantics are useful substrate facts; none on its own means “accepted USF reality.” See [Bevy ECS Message](https://docs.rs/bevy_ecs/0.20.1/bevy_ecs/message/trait.Message.html), [Messages buffer](https://docs.rs/bevy_ecs/0.20.1/bevy_ecs/message/struct.Messages.html), and [Event/Observer module](https://docs.rs/bevy_ecs/0.20.1/bevy_ecs/event/index.html).

### Models to compare

**A. One transition owner, transport around it.** Messages carry requests/proposals; one authored transition owner validates and publishes; events announce accepted transitions or trigger non-authoritative reactions. Minimal and close to the current POC; does not provide generic arbitration.

**B. Explicit request/decision protocol.** Requests and typed responses make acceptance/rejection and failure visible; one owner or resolver still publishes. Better auditability, but adds lifecycle, ordering, duplicate-request, and persistence policy.

**C. Narrow capabilities plus one resolver.** Content systems can observe, propose, or contribute through restricted interfaces; a single resolver owns publication. Stronger boundaries, but risks making a generic framework protocol before multiple concrete mechanisms demonstrate the need.

These are not mutually exclusive. Discuss meaning and guarantees before choosing transport APIs.

### Proposed discussion order

1. What is a relationship in USF: association, dependency, influence, authority, or a typed combination?
2. Which actions are proposals, and what responses must a proposer receive?
3. Which state transition owner validates, resolves competing proposals, and publishes accepted reality?
4. Which events are persistent domain occurrences, and which are just computational triggers?
5. Only then map those responsibilities onto Messages, Events, Observers, Commands, schedules, or direct typed calls.

Relevant existing questions: Q18-Q20, Q24, Q29, Q31, Q39, Q42.

## 4. Constituents, mechanisms, and content authoring

### Current evidence

- Core Field sampling is storage-independent. The POC Mass Field analytically samples spherical density procedures; the computed Gravity Field is derived through the gravity Kernel. A Field is not a PointMass collection.
- Core Phenomenon is stable logical ID plus typed state. POC's PointMassState currently bundles radius, density, position, and velocity. The user's idea of separate reusable property components is still an open decomposition choice.
- Core Semantic State is stable ID, typed subject, typed value. POC's accepted orbital classification is separate from classifier working memory and separate from the coordinator's selected numerical model. Its exact general ontology remains open.
- Core Classifier returns content-defined output. The POC orbital classifier retains evidence and proposes a candidate; POC integration accepts it into Semantic State and maps accepted state to a solver.
- POC MassFieldSources is a typed set of stable Phenomenon IDs. USF-ECS's relationship wrapper links ECS entities and maintains reverse indexes. These are currently different contracts: logical source membership versus entity relationship lifecycle.
- The POC's Gravity Kernel receives the Mass Field's procedural contract and copies those procedures into the Gravity Field. This is an explicit content dependency, but not a live general dependency graph. USF-ECS's example also copies MassField into GravityField; the MassField component it separately installs is not the source the GravityField samples.
- The POC content struct, inventory, and installer remain separate. The ECS example's UniverseComposition drives its installation, but no shared POC content model has been proven across both repos.

### Questions for the content authoring surface

1. Should Phenomenon mean a stable actor identity, an ECS entity, a type marker, or the actor plus all its property components? Which of those are implementation choices?
2. Are position, velocity, radius, and density components in the USF ontology, or are they simply independent ECS property components used by this POC?
3. Is a relation an owned content value, an entity link, a Field procedure, or can one semantic relation have multiple substrate representations?
4. Is a Field's “contribution” a persistent identified value, a callable procedure, a source relationship, or a structured bundle of these?
5. What exactly is accepted Semantic State: always a classification, any accepted semantic fact, or a broader state object that may include classification? A working user hypothesis says classification is the source/form of semantic state; the POC currently demonstrates one case, not a universal proof.
6. What must one author declare to get one unit into a Universe: its type, initial values, dependencies, install function, schedule, inspection metadata, and valid commands? Which pieces can be inferred from that single authored composition without hidden linker discovery or a graph editor?

## 5. Orbital classification as a concrete diagnostic

The current default demo is not a radial freefall setup. It starts equal masses at X = -1 and X = +1 with tangential velocities -0.5 and +0.5 along Y. With G = 1 and each derived mass = 3, the initial relative speed is 1 at separation 2; the unsoftened two-body estimate gives eccentricity 2/3, not a circle. Default softened N-body uses epsilon 0.1.

The orbital classifier observes the next N-body state, requires three consecutive observations of one pair/Field, rejects overlapping spheres, radial degeneracy, unbound or unsupported conics, and accepts any computed elliptic eccentricity below its current near-one bound. On entry, enter_orbit changes Semantic State and active model but retains the next N-body body states. On later ticks the Kepler solver reconstructs pair states from the accepted elements. Thus there is no direct body-position rewrite at the classification call; a subsequent model step can still diverge from softened N-body evolution, and the ideal one-period geometry can visually imply “orbit” as soon as the classification is accepted.

The orbit's barycenter is a reference point, not a spawned Phenomenon. Current observation exposes a barycenter-based SpatialExtent for the Semantic State; the inspector shows its center/radius, and viewport camera framing uses that extent. The POC trajectory geometry itself is generated by propagating the accepted orbital elements over one period.

Evidence: crates/usf-poc/usf-content/universes/POC.universe.rs:115-143; crates/usf-poc/usf-content/classifiers/Orbit.classifier.rs:120-205; crates/usf-poc/src/orbit/coordinator.rs:122-126,187-225,305-328; crates/usf-poc/src/orbit/mechanics.rs:128-210,236-315; crates/usf-poc/src/runtime/trajectory_observation.rs:130-195; crates/usf-poc/src/runtime/observation.rs:237-264; crates/usf-runtime-workbench-ui/src/ui/pages/semantic_state.rs:337-351; crates/usf-runtime-workbench-ui/src/ui/viewport.rs:220-235.

### What remains to reproduce

The user's observed freefall/circular snap may be an edited scene, another source path, projection, or a true handoff defect; current default values and code alone do not identify which. Reproduce the exact initial state and capture body positions/velocities, accepted elements, solver choice, and rendered geometry on the transition frame and first subsequent frame. Compare the observed conic with current physical state. Do not equate barycenter visualization with an extra physical body.

Acceptance criteria to discuss later, not implement yet:
- classification preserves the exact actor identities and the transition frame's positions/velocities;
- the accepted representation accurately reports eccentricity and conic status from the current state;
- switching numerical evolution does not visibly teleport and has a stated continuity/error budget;
- unsupported or unstable cases remain truthful gravitational trajectories;
- no synthetic center is presented as an actor;
- classifier persistence/hysteresis and transition mode policy are explicit content decisions.

## 6. Proposed sequential discussion order

This order follows semantic dependencies and stays separate from implementation sequencing:

1. **What participates in USF reality?** Clarify Field, Phenomenon, Semantic State, Kernel, Classifier, and relation responsibilities; decide which words are ontology and which are storage.
2. **What does Scale mean?** Reconcile identity/domain, spatial or temporal regime, hierarchy, representation resolution, observer scope, and scheduling.
3. **How do participants relate?** Association, dependency, influence, parentage, and representation links.
4. **How does a candidate become accepted reality?** Classifier result, semantic acceptance, materialization, authority, failure, and preservation of identity.
5. **How does communication work?** Direct typed access, requests, messages, occurrence records, triggers, observers, and outcomes.
6. **What does a content author write?** One POC composition that can declare content and connect its execution/inspection without duplicated ownership or graph editor.
7. **What cases must the POC demonstrate?** Human-selected scenarios that prove the indispensable USF responsibilities, including orbit continuity and at least one mechanism-composition pressure case.
8. **Only then create the implementation checklist.** Make each item observable, bounded, and owned by Core, POC/content, USF-ECS, Bevy host, or workbench. Keep deferred research distinct from work required for the chosen proof.

This order is a proposal for discussion, not an accepted roadmap. The user may reorder it or split/merge items as the vocabulary becomes clearer.

## Sources reviewed

- USF-Prototype: docs/USF-Living-Research-Map.md, docs/USF-Proposed-Changeset.md, docs/USF-Changeset-Checklist-Review.md, crates/usf-core, crates/usf-poc, crates/usf-bevy-host, crates/usf-runtime-workbench-ui.
- USF-ECS-Prototype: docs/architecture/usf-ecs-todo.md, docs/architecture/usf-ecs-semantic-dialect.md, docs/architecture/usf-ecs-bevy-surface.md, crates/usf-ecs/src/semantic, and examples/content/src/main.rs.
- Official Bevy ECS 0.20.1 documentation for Message and Event/Observer delivery semantics, linked above.
