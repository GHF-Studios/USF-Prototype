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

## 6. First-pass discussion order (superseded by the expanded queue below)

The first research pass proposed starting with ontology, then Scale, relationships, acceptance/authority, communication, content authoring, validation, and finally a checklist. That was too compressed: it omitted persistence/reconstruction, canonical law, temporal cadence, causal-vs-computational order, and the long-range spacetime pressure. The expanded queue at the end of this brief supersedes this initial order.

The dependency insight still stands: agree what the concepts mean before selecting the authoring surface; agree how state is accepted and preserved before claiming a complete transition model; agree the proof scope before deriving implementation tasks. None of that makes time travel or non-Euclidean spacetime optional in the long-range vision.

## Sources reviewed

- USF-Prototype: docs/USF-Living-Research-Map.md, docs/USF-Proposed-Changeset.md, docs/USF-Changeset-Checklist-Review.md, crates/usf-core, crates/usf-poc, crates/usf-bevy-host, crates/usf-runtime-workbench-ui.
- USF-ECS-Prototype: docs/architecture/usf-ecs-todo.md, docs/architecture/usf-ecs-semantic-dialect.md, docs/architecture/usf-ecs-bevy-surface.md, crates/usf-ecs/src/semantic, and examples/content/src/main.rs.
- Official Bevy ECS 0.20.1 documentation for Message and Event/Observer delivery semantics, linked above.

## Continued research addendum — long-range ambition and current foundation

**Status:** Further read-only audit, 27 December 2026. This is an evidence addendum to the discussion packet, not an architecture decision or implementation checklist.

### Time travel and non-Euclidean spacetime are already in the research map

The long-range ambition is not absent from the existing USF research. It is distributed across several threads, and the distinctions matter:

- **Time travel / mutable history:** P28 calls for multiple causal models; R18.4 names self-consistent, mutable-history, and branching-time possibilities; R19 covers retroactive reconstruction; R21 covers causal survival and temporal correction; R22 covers branches and merges. Q40–Q54 ask how these policies coexist and what they protect. C29/C32–C39 are candidate mechanisms, not approved designs.
- **Spacetime geometry:** R23.5 and Q57–Q58 distinguish physical spacetime geometry from coordinates, observer experience, and representation; C41 records a possible metric Field. Checkpoint 09 separately tracks shared topology, portal connectivity, and branch/address semantics in P38/P46, R25/R28, C49, and Q72–Q77.
- **Other extreme cases:** R26 and R27, plus C43–C48, include Zones, independent spatial and temporal transforms, nontrivial loops, disconnected internal geometry, and bounded causal cycles. The map explicitly leaves their exact physics and policies open.

So the right concern is not “should the vision include these?” It already does, at least as user-directed research requirements. The work still needed is to make the relationship between these requirements and the small authoring/Core contracts explicit, while not mistaking speculative physics mechanisms for approved USF primitives.

### Geometry, topology, coordinates, and time travel are different axes

“Non-Euclidean spacetime” can mean several distinct things. The evidence supports keeping at least these apart during discussion:

1. **Coordinates / charts:** numbers used by a representation to name locations. A local `Vec3` need not itself be canonical reality.
2. **Metric geometry:** what distances, durations, angles, geodesics, and causal cones mean. A Lorentzian metric is one established spacetime model; a changing metric can itself be part of the modeled state.
3. **Topology / connectivity:** which regions are connected and what paths exist. A portal or branch link changes accessibility without, by itself, specifying a metric inside either region.
4. **Causal/history policy:** whether a path can return to an earlier event, whether history is self-consistent, overwritten, or branched, and what state persists through that operation.
5. **Representation and computation:** how much of the geometry and history is explicitly materialized and which model evolves it.

This split is not a claim that USF must adopt general relativity’s full mathematical model. It is a warning that one “spacetime address” abstraction could silently conflate several independently varying responsibilities. In general relativity, spacetime is modeled using geometry whose metric affects physical/causal structure; coordinates are not themselves the physical geometry. Einstein Online gives an accessible account of dynamic geometry and coordinate freedom ([background independence](https://www.einstein-online.info/en/spotlight/background_independence/), [metric geometry of gravity](https://www.einstein-online.info/en/spotlight/geometry_force/)). Gödel’s 1949 exact solution is a concrete theoretical demonstration that locally time-oriented matter paths and a global time coordinate can come apart, with closed timelike curves in that solution ([original paper](https://doi.org/10.1103/RevModPhys.21.447)). The wormhole time-machine proposal is conditional on traversable wormholes being physically permitted and maintainable; its own abstract emphasizes unresolved physics ([Morris, Thorne, and Yurtsever, 1988](https://doi.org/10.1103/PhysRevLett.61.1446)). These are useful conceptual stress cases, not implementation recipes or evidence that such structures occur in nature.

### What today’s POC proves—and what it deliberately assumes

The POC is a Newtonian, flat-coordinate, instantaneous-interaction experiment. Its authored `Vec3` is a triple of `f64`; gravity uses Euclidean displacement and squared length; the Field evaluates all selected source procedures at a requested position; the integration advances state by a content-owned fixed `dt`. There is no metric Field, chart transition, topology-aware path, causal propagation delay, temporal branch, historical edit, or representation reconstruction in this scenario.

That does **not** make its current choice a Core-wide restriction. Core `FieldRead` leaves `Address` unconstrained, and `UniverseDefinition::Scale` is an opaque associated type. Conversely, the Core lifecycle currently says only `instantiate(seed)`, `step()`, and `reset()`; it supplies no canonical spacetime address, event-time relation, history revision, branch identity, or transition/reconstruction contract. The current `PhenomenonId` is content-assigned and stable, but its uniqueness scope is left to content/host. These contracts neither solve nor prohibit time travel. They simply do not yet express the future obligations.

This reveals a useful boundary question for later discussion: which minimum meaning must be stable across all content (for example, distinguishing execution iteration from represented time, or identifying a location independent of a coordinate chart), and which remains an authored domain model? It is premature to answer with a Core `Time`, `SpacetimePoint`, or `Metric` type before that responsibility is agreed.

### Long-range pressure path from current concepts

A future time-travel or non-Euclidean scenario would pressure several existing concepts at once:

- A Field sample address may need to distinguish local coordinates, physical events, branches, or paths without making each Field depend on one global Euclidean chart.
- A Phenomenon identity may need to survive representation replacement and history revision while still allowing branch-specific manifestations or copies.
- Semantic State may include a classification of a causal regime, but classification evidence, accepted fact, and temporal model selection must stay distinguishable.
- A Kernel may evolve state in represented time, consume metric/causal information, or handle catch-up; none of those is equivalent to the host’s order of system execution.
- A Classifier may inspect history or topology, but its result still needs authored acceptance and invalidation semantics.
- A Universe Definition may be static initial law, mutable canonical law, or a mixture; changing law may itself be Universe State and may trigger reconstruction.
- A relation may state identity, connectivity, influence, or causal permission. The map already warns not to infer causality from mere association.
- A Bevy Entity, schedule index, `Transform`, and `update_count` can remain implementation coordinates/counters. None should accidentally become canonical spacetime or history merely because it is convenient.

This is a dependency map, not a demand to implement all of these capabilities now. It does mean future-proofing should protect distinctions and extension points, not necessarily build general time travel or curved spacetime infrastructure into the current gravity POC.

## Further audit — additional foundational discussions the first packet omitted

The current packet was too short to be the full research runway. The changeset checklist and map point to these additional decisions, which are distinct from the first-pass Scale and Events questions.

### 1. Canonical state, persistence, and reconstruction

The map treats representation-independent continuity and persistence as foundational direction: P01/P20–P22; R01/R15; Q02, Q32–Q34. A representation can be discarded only if the information it carried is faithfully reconstructible or legitimately superseded by physical evolution. The map separately says preserving state is the minimum guarantee while preserving causal potential under abstraction is best-effort.

Questions not answered by the current POC: What exactly counts as an established fact? Which quantitative and semantic information is authoritative? Which state is safely recomputable? If a coarse representation evolves while fine detail is absent, how is its later reconstruction constrained so it does not rewrite established history? How does legitimate physical evolution differ from losing information because a representation changed?

This is not only a later multiscale concern. It reaches the meaning of Semantic State, identity, orbit-model handoff, Definition mutation, and any future timeline revision.

### 2. Causal order, temporal scale, and computation order

The map has a user-established axiom that computational cadence is independent of simulated temporal scale (P17/R12.1), and it distinguishes causal propagation from execution order (R17.1–R17.4). Observer spatial scaling is also intended to couple to simulated time progression (P37/R23.3), while relativistic effects are a separate question (R23.4/Q28/Q56/Q57).

The current POC’s fixed `dt` is a gravity-model parameter; the Bevy schedule’s order is host execution. Neither is currently a shared USF time contract. A system running earlier in a schedule does not imply its physical influence arrives earlier, and a field sample immediately observing current source state is not a finite-speed propagation model.

A useful eventual distinction is: execution step/cadence, represented temporal coordinate or duration, causal precedence/accessibility, and observer-perceived time. They may be related by content-authored rules, but they should not share one integer “tick” by convenience.

### 3. Universe Definition, canonical law, and revision

`UniverseDefinition` currently constructs one state from a seed, while the map’s R11/Q27 and R20/Q19–Q20/Q51 ask whether laws/constraints can vary by location, time, or condition, and how changes to laws become state. The POC stores immutable simulation settings in its Definition and mutable live state in the hosted runtime, but it does not demonstrate canonical overrides or a mutable law.

The present API establishes a lifecycle vocabulary, not a complete Definition/State ontology. A future rule change might be (a) a new Definition for a new instance, (b) a persistent Universe-State fact that changes the active law, or (c) a canonical intervention that overrides ordinary evolution for a scope. The map does not choose among these. This will affect time travel and history editing directly.

### 4. USF-wide guarantee versus domain-owned meaning

The changeset and map both say that USF should coordinate coexistence/consistency, while content supplies domain meaning (P15/P19; R14; Q31/Q59/Q78). The first brief mentioned this but did not make it an explicit discussion gate.

A high-value discriminator is to ask what a tiny independent domain author must be able to rely on: typed identity? sampling? stable relationships? controlled proposal/acceptance? ordering? failure atomicity? history persistence? Do not require a Core abstraction just because two examples share names; require it when the same invariant or behavior must be enforceable across them. Conversely, leaving a critical integration promise as “content will wire it somehow” would not fulfill the user’s goal of authoring content without plumbing the machinery underneath.

### 5. USF-ECS is a substrate facade today, not yet the whole authoring promise

The second prototype has substantial USF-owned wrappers for Bevy components, resources, queries, systems, parameters, schedules, relationships, messages, events, and observers. Its semantic wrappers demonstrate a Phenomenon marker plus separate property components, Field representations, and accepted Semantic State.

The remaining gap is not “Bevy has no useful facilities.” It is that the semantic layer does not yet compose those facilities into one general USF content/transition contract: Classifiers and Kernels have no dedicated ECS manifestation/install contract; Universe composition installs initial state but the example wires runtime systems separately; a typed ECS relationship does not yet state USF relationship meaning or authority; Field storage does not define procedural dependency/update coherence. The example proves a feasible low-level substrate dialect and handcrafted content composition, not the full authored USF promise.

There is also a status ambiguity to resolve rather than gloss over: the user previously invested in and requested an extensive no-direct-Bevy authoring facade, while the current checklist calls direct Bevy authoring versus a maintained USF layer an open comparison. The actual choice to discuss is the surface the content author uses and how complete/strict the USF layer must be—not whether Core itself should absorb Bevy. Core staying ECS-independent is the current boundary.

### Revised discussion sequence candidate

The prior eight-step sequence should be expanded, but the huge map should not become dozens of individual blockers. A dependency-respecting conversation could group its decisions like this:

1. **USF ontology and relationships:** what Fields, Phenomena, Semantic State, mechanisms, and relationships mean; what counts as a participant versus an implementation/storage shape.
2. **Space, time, and scale:** distinguish extent, resolution, characteristic scale, observer scope, physical geometry/topology, represented time, and execution cadence.
3. **Identity and continuity:** what is established reality, what survives representation/materialisation changes, and what can be reconstructed or legitimately revised.
4. **Mechanism interaction and authority:** which mechanisms observe, propose, contribute, classify, accept, publish, and invalidate; separate causal precedence from schedule order.
5. **Definition and evolution of laws:** what Definition owns, whether/when it changes, and how canonical intervention or history revision changes accepted State.
6. **Authoring surface and substrate:** how one focused Rust content composition names its units, connects them, installs them, and declares execution; decide the USF-ECS/Bevy seam after the semantics are clear.
7. **Integrated proof:** choose the smallest content scenarios that expose the agreed invariants, then derive an explicit TODO from the human-approved outcomes.

This is only a conversation structure. Time travel, topology-changing portals, relativistic effects, wormholes, and metric evolution remain important long-range pressure scenarios, but need not all be implemented before the authoring/core boundaries can be clarified. The discussion must preserve their unresolved pressure on identity, location, time, causality, persistence, and authority.

## Additional sources consulted

- Kurt Gödel, “An Example of a New Type of Cosmological Solutions of Einstein’s Field Equations of Gravitation,” *Reviews of Modern Physics* 21 (1949), [DOI](https://doi.org/10.1103/RevModPhys.21.447). Used only as a theoretical example of why local time orientation does not imply one global increasing time coordinate.
- M. S. Morris, K. S. Thorne, and U. Yurtsever, “Wormholes, Time Machines, and the Weak Energy Condition,” *Physical Review Letters* 61 (1988), [DOI](https://doi.org/10.1103/PhysRevLett.61.1446). Used as a conditional, historically important time-machine construction argument, not as evidence that traversable wormholes exist.
- Lee Smolin, “Actors on a changing stage: quantum gravity and background independence,” Einstein Online (2005), [article](https://www.einstein-online.info/en/spotlight/background_independence/). Used for the distinction between dynamical geometry and arbitrary coordinate descriptions.
- Einstein Online, [“Gravity: from weightlessness to curvature”](https://www.einstein-online.info/en/spotlight/geometry_force/). Used for the role of metric geometry in the relativistic gravity model.

### Authoring boundary evidence inside the current POC crate

A package/file inventory clarifies the “content versus machinery” issue:

- The authored dotted concept files under `usf-content/` total about 1,433 Rust lines in the current tree. The entire `usf-poc` Rust source totals about 4,580 lines; those counts describe organization, not quality.
- `src/runtime/commands.rs` and `src/runtime/observation.rs` are about 413 and 394 lines. They translate workbench-facing requests and accepted POC state into `usf-bevy-host::runtime_interface` values. They are POC-specific adapters/projections, not UI widgets or core physical content.
- `src/runtime/trajectory_observation.rs` and `semantic_state_projection.rs` likewise translate POC concepts to generic host observation types.
- Several `usf-content` modules themselves import `usf_bevy_host::definition` descriptor types: Phenomenon, Field, Kernel, Classifier, and Semantic-State descriptions. `POC.universe.rs` builds a `DefinitionInventory`. That gives the workbench something inspectable, but it means authored content currently depends on host-owned schema vocabulary. Rust type names are sourced from Rust, while names, descriptions, and several metadata declarations remain manually authored.
- `usf-poc` directly depends on `bevy_ecs`; `src/bevy_integration.rs` is a distinct 260-line adapter. The content files do not themselves call Bevy ECS APIs, but the crate/package is not a host-free content pack.

This is more specific than saying “the UI is downstream.” The UI is downstream, while a sizeable generic runtime exchange/description contract and POC projection code sit in `usf-bevy-host` and `usf-poc`. There are multiple reasonable ownership readings: the host may own a generic transport/inspection protocol; POC may own POC-specific projections; or the current contract may be too workbench-shaped to be the durable simulation boundary. The source does not decide which is correct. The user’s request that the workbench only show/mutate accepted simulation state constrains the answer: it must not become the authority that constructs Field or semantic reality.

### Updated Scenario A/B evidence from source review

- **Scenario A is substantially demonstrated for one specific composition.** `POC.universe.rs` groups initial PointMass Phenomena, the Mass Field source relation, gravity settings, orbital classifier configuration, and initial Semantic State. The Mass Field projects selected sphere state into procedures and samples them analytically. `GravityKernel` consumes that Field’s procedures to create a vector acceleration Field, and the integrator samples that computed Field to evolve targets. There is no baked-in sample grid.
- **The scope remains narrow.** There is one POC relation kind, one source Phenomenon kind, one mass procedure shape, one Gravity Kernel, and manually authored installation/inventory/projection paths. The current composition is not a general executable registration system. The same content can still require several coherent source edits to add an authorable participant.
- **Scenario B demonstrates a meaningful local distinction.** Orbital classifier evidence is stateful; accepted orbital Semantic State is separately typed; model selection is separate POC coordinator state. The coordinator advances the current model, classifies the candidate, then accepts a model handoff while retaining the candidate body states. This is good evidence for one classifier → acceptance → solver relationship, not a general multi-mechanism authority contract.
- **Entry hysteresis is asymmetric.** The classifier needs consecutive observations to enter the orbit regime. Once entered, source-set changes can invalidate it immediately; the changeset’s broad “persistent evidence and hysteresis” requirement is therefore only partly demonstrated. Immediate exit may be exactly right for a source change, so this is not automatically a bug; the domain validity policy must distinguish noisy evidence from a changed dependency.
- **The default is eccentric and tangential, not freefall-to-circle.** From the authored default values (equal mass 3, separation 2, relative speed 1, tangential), the unsoftened two-body estimate is a bound ellipse with eccentricity 2/3. The numerical N-body uses softening, but the orbital element fit and Kepler continuation use the unsoftened law. At the classification call the candidate mass vector is retained; the algorithm changes for subsequent evolution, and an ideal orbit trajectory is displayed. Thus an apparent “snap” may be a post-handoff divergence or a visualization-mode change rather than an assignment at classification. Exact user-edited pre-transition state and first post-transition frame are still needed to diagnose it.

These facts support Scenario A/B as architecture probes, but do not validate general Fields, semantic classification, temporal revisions, or geometry. They also show a concrete reason not to begin with a universal registry: the current repeated shapes are partly domain semantics and partly host projection; we should identify the invariant that needs enforcement before deciding which layer owns a shared mechanism.

## Decision dependency notes

Research can continue without resolving these, but a concrete implementation checklist cannot be responsibly finalized until the relevant ones are discussed:

- **Meaning blocker:** whether the core ontology is three constituent domains plus mechanisms, and what relationships mean between them. This controls whether ECS entities are mere storage or a meaningful manifestation of USF participants.
- **Scale/time blocker:** whether “Scale” is only domain identity, a hierarchy/resolution axis, a physical characteristic, or a family of related contexts; plus how temporal progression relates to outer cadence. This controls whether a host schedule can represent the intended concepts at all.
- **Continuity blocker:** what makes a fact accepted and what must survive representation replacement, inactive materialisation, catch-up, and history revision. This controls the durable meaning of State and accepted Semantic State.
- **Authority blocker:** who proposes, resolves and publishes state across overlapping Kernels/Classifiers, and whether accepted Semantic State is always classification-shaped. This controls whether a content author writes one coordinated transition, independent systems, or some constrained combination.
- **Authoring-surface blocker:** whether content authors use raw Bevy APIs or the maintained USF-ECS facade. The current wrapper is already large and useful at substrate level, but incomplete at semantic composition level. Choosing either without clarifying whether the semantic contract should be stronger could spend effort on the wrong wrapper surface.

These blockers do not mean every question in the living map must be answered first. The map itself distinguishes foundational contracts and baseline integrated evidence from later experiments involving Zones, arbitrary branch merge, paradox policies, curved metric evolution, and nontrivial topology. A decision to defer those experiments must preserve the distinctions they pressure; it must not claim they are solved or let implementation convenience decide them silently.

### Current POC proof scope and living-map Stage 1 are not the same gate

This needs an explicit resolution before the eventual TODO is written:

- The **USF Proposed Changeset** makes current-content consolidation the immediate work: Scenario A gravity, Scenario B semantic/orbital optimization, then C gravity plus electrostatics and D coarse representation later.
- The **Living Research Map Stage 1** has a broader whole-system baseline: two domain models interact via finite-speed influence; semantic feedback changes evolution; a canonical constraint and unsupported case have specified outcomes; identity survives representation replacement; execution remains bounded; and a new domain uses the experimental extension interface. Its deliberate non-goals include actual multiresolution, deferred catch-up, portals, time travel, and arbitrary law mutation.
- The **Checklist Review** explicitly says A/B are immediate architecture tests and C/D are foresight constraints, while also warning that the changeset A/B scope is narrower than Stage 1 and the relationship needs a deliberate scope revision.

This is not necessarily a contradiction. A/B might be an initial consolidation pass, with a later minimum integrated Stage 1 proof before any claim of “the USF foundation is validated.” Or the human might decide that the POC changeset is the only present validation bar and broader map experiments remain a distinct later initiative. The documents do not authorize silently choosing one interpretation. The final TODO needs a named scope boundary and must say whether its completion means “A/B coherent” or “Stage 1 foundational responsibilities demonstrated.”

### Where ambitious future requirements can be accidentally narrowed

The long-range cases do not require a ready-made CTC or curved-spacetime engine now. They do make certain shortcuts consequential if they become public promises:

- Using execution `update_count` as canonical time would conflate host cadence with physical chronology. The current snapshot exposes an update count, but it is named as such; it does not claim to be time.
- Treating a Bevy `Entity`, `ChildOf` chain, `Transform`, or schedule order as public identity/location/hierarchy/causality conflicts with P46/R28.5. Those can remain concrete ECS implementations.
- Requiring every Field to sample a global `Vec3` is not present in Core; the POC chooses that address for its Newtonian gravity. Future shared relations may still need a canonical location/topology contract, but that does not imply a globally Euclidean coordinate.
- A single universal monotonically increasing physical timestamp is not present in Core. The map’s multiple causal models and Gödel-like global-order counterexample suggest keeping iteration, local proper/experienced time, causal precedence, and history revision distinguishable until their relations are authored.
- Rewinding a numeric time parameter is not automatically “time travel.” A useful model must say what happens to identity, state, causal signals, established facts, branches, and reconstruction. Likewise, a portal/shortcut changes accessibility but does not by itself specify metric geometry or a historical policy.

These are architectural guardrails, not a requirement to make every API maximally abstract. The question is whether a candidate contract preserves future distinctions while staying useful for the immediate Scale-0 POC.

### The POC’s inventory is descriptive; its composition only partly names the executable units

A finer source trace exposes an authoring gap worth discussing:

- `PocContent` has typed groups for initial Phenomena, relations, Kernel settings, Classifier configuration, and initial Semantic State. It does **not** have a Fields group or a list/reference of the executable Field/Kernel/Classifier definitions included in this Universe.
- `PocUniverseDefinition::inventory()` lists PointMass, Mass/Gravity Fields, Gravity Kernel, Mass/Orbit Classifiers, and Orbit Semantic State for inspection. That is a description list, not the installer.
- POC installation separately names those types and creates the Field instances from current Phenomena, source relation, settings, and active model. The scheduled transition separately calls an OrbitalCoordinator; in trajectory mode it calls `gravity::evolve`, which is a POC function in the Gravity Kernel module but is not itself an invocation of `Kernel::evaluate`.
- `MassClassifier` is a real typed Core Classifier and is used by `PointMassState::mass`, but the POC Classifier group contains only the orbital classifier configuration. Mass classification currently behaves as a stateless derived calculation and is not an accepted Semantic State or an installed system.
- The Gravity Kernel is a stateless value constructed where needed; `PocKernels` stores `GravitySettings`, not a Kernel instance/definition reference. Fields are real source modules/types and inventory entries, but runtime Field instances are generated by integration code rather than selected as authored objects in `PocContent`.

This is not automatically wrong: a stateless type can be compiled into its content pack without a runtime registry, and Fields may be derived by the selected composition. But the authoring promise needs to say whether a Universe composition explicitly includes the concepts it uses, or whether the Rust module/type graph is the inclusion mechanism. Today, the definition inventory can claim a unit is part of the Universe even though the typed composition does not bind that unit’s executable implementation or lifecycle.

A small authoring discriminator for later discussion: if a person adds `Pressure.field.rs` or another classifier, what exact minimal edit(s) make it (a) exist as a compiled concept, (b) be included in this Universe, (c) participate in an accepted transition, and (d) become inspectable? The answer should reveal whether one central composition is genuinely authoritative, whether definitions self-register, or whether several explicit integration steps are intentional. The user previously rejected hidden graph/editor authoring and wanted nested Universe registration; no linker-based magic is implied.

### Expanded discussion queue, not a feature backlog

The topics below are grouped so one human discussion can settle a coherent decision surface. They do not imply that every research-map scenario is an immediate implementation item:

| Conversation | Main decision surface | Map anchors / current evidence |
|---|---|---|
| Ontology and relations | Distinct meanings of Field, Phenomenon, Semantic State, Kernel, Classifier; whether every Semantic State is classification-shaped; relationship kinds and lifecycle | Changeset §§2–7; P12–P15, R01–R04/R09/R13–R14; Q07–Q11/Q18/Q21–Q24/Q29–Q31 |
| Space, time, and scale | Characteristic magnitude vs representation resolution vs domain applicability; physical geometry vs coordinates vs topology; represented time vs execution cadence | P06/P17/P26/P35/P37–P46; R05/R12/R17/R23/R25–R28; Q04–Q06/Q28/Q55–Q77 |
| Continuity and canonical state | What facts persist, can be recomputed, evolve, invalidate, or be revised; identity through representation changes and history edits | P01/P11/P20–P22/P30–P34; R01/R08–R09/R15/R20–R22; Q02/Q19–Q24/Q30/Q32–Q54 |
| Mechanism coordination and authority | Inputs, proposals, overlapping effects, conflict/acceptance, coherent publication, failure; causal precedence vs system ordering | P03–P04/P19/P24–P26; R02/R04/R06/R08/R14/R16–R17; Q03/Q08/Q11–Q12/Q20/Q31/Q38–Q39/Q51 |
| Content authoring and execution dialect | How Rust files become Universe-authorized content; where metadata, installation, schedules, runtime messages and observations live; direct Bevy vs maintained USF-ECS | Changeset §§1/9; P15/P46; R14/R24/R28.5; Q17–Q18/Q31/Q59/Q74/Q78; current inventory/install split and USF-ECS semantic gap |
| Proof scope | A/B consolidation vs the broader living-map Stage 1 gate; which future cases remain pressure tests only | Changeset §10; checklist §10; B01–B08; Q59/Q78 |

This ordering treats the very ambitious vision seriously by making its dependency edges visible. It does not reduce “support time travel and non-Euclidean spacetime” to a small list of TODO features, nor require solving all causal models before touching any concrete POC code.

### “Definition” currently names several different things

The source uses one word across distinct layers, which can make the authoring surface look more unified than it is:

1. A **Rust concept implementation**: e.g. `MassField`, `GravityKernel`, `MassClassifier`, `OrbitalClassifier` types/functions.
2. **Authored parameters/initial values**: e.g. `GravitySettings`, initial PointMasses, source membership, classifier persistence threshold.
3. A **Universe inclusion/composition decision**: whether this Universe actually uses that implementation/configuration and how its inputs are connected.
4. A **runtime manifestation**: a `FieldInstance`, hosted Phenomenon state, classifier memory, or accepted Semantic State.
5. An **inspection description**: name, Rust type string, IDs, dependencies, and property descriptions returned to the workbench.
6. A **host installation/execution path**: ECS storage, schedule registration, and publication mechanics.

The POC currently has all six, but not one authoritative object tying them together. The `definition()` functions provide layer 5 next to layer 1; `PocContent` provides some layer 2; `inventory()` assembles some layer 5; Bevy installation creates layer 4 and 6; transition code executes/publishes; runtime snapshots project layer 4 into observations. This is a concrete source of “hand-wavey” authoring: the same word can mean executable Rust, parameters, included content, or metadata.

A later human decision should say what a “Phenomenon definition,” “Field definition,” etc. promises to an author. It could be a stable type/interface plus metadata, a unit with construction/install behavior, or a more complete bundle of type, authored config, and host registration. The code need not force every concept to have the same mechanics, but the shared word should not imply a guarantee that only applies to one.

### Field sampling versus procedural contribution is still a live contract question

Current code has a clean but deliberately partial split:

- Core `FieldRead` promises only address-to-optional-value sampling and implementation-defined errors. It says nothing about procedure enumeration, source relations, composition, or storage.
- POC `MassField` stores identified `MassContribution` records and samples their summed spherical density. A POC-local `MassContributionField` trait exposes those records to compatible consumers.
- `GravityKernel` depends on that Mass-specific capability and copies the contribution values into `GravitationalField`, whose sampler directly evaluates them. It does not sample the Mass Field’s density and reconstruct spheres, and it does not hold a live link to the Mass Field instance.
- POC integration rebuilds both Field instances from accepted PointMass state and the `MassFieldSources` relation on each coordinated transition.

This is a good concrete instance of “copy procedural changes, don’t rasterize and reread,” and it keeps storage/visualization grids out of Core. It is not yet a general procedure-composition contract: the only shared procedural type is a uniform sphere mass contribution, and `MassContributionField` lives in a content module.

The unresolved contract is narrower than “must every Field be a procedural function?” Sampling and source/contribution access may be two capabilities on one Field, or sampling may be universal while procedure access is an optional typed capability, or an authored Field may expose a more general mathematical/procedural object that is separately composable. The user explicitly wants procedure sharing to be easy and reusable across Field domains, but also has not approved a universal storage or contribution ontology. Keep these questions open:

- Is “contribution” a persistent identified item, a procedural value, a dependency relation, or a bundle that can have all three aspects?
- Must every Field expose the procedures from which it is made, including stored/dense/accelerated representations, or may some Fields provide only sampling while supporting a separate procedural view when they have one?
- Is source selection a relation owned by the Universe composition, a Field’s own state, or an independent participant? How does it change atomically with the Field’s accepted representation?
- When the Kernel copies procedures, what identity/provenance and update semantics make that copy a coherent derived Field rather than stale duplicate state?

These answers affect Fields and Kernel authoring, but should not force the workbench to sample a baked-in visualization lattice. A visualization can request its own sample locations from an arbitrary address/domain provider after the content Field contract is clear.

### Time-travel ambitions need three separable decision axes

The long-range cases in the Living Map are valuable precisely because they expose distinct meanings that a simple `step()` or timestamp cannot settle. They should not be collapsed into one “time model” choice:

1. **Spacetime and causal structure:** ordinary chronology, a closed timelike curve, a wormhole connection, or multiple histories. A closed timelike curve (CTC) is a global causal feature: a timelike path can return to an earlier event. A wormhole with a time offset between its mouths is one speculative construction that can produce a CTC; it is not itself a rule for resolving paradoxes. Curved spatial geometry, nontrivial topology, and CTCs are also distinct: curvature alone does not imply a causal loop.
2. **Admissibility and revision policy:** require globally self-consistent histories, reject or physically resolve some interventions, revise/overwrite canonical history, or fork a new history. Self-consistency is a constraint on allowed solutions, not a guarantee of one unique solution; classical CTC problems can have multiple or possibly no solutions.
3. **Continuity and persistence:** what remains the same across a trip, revision, or branch; whether an origin history survives; what happens to messages and effects already observed; and how branch merge or causal remnants work. A branch of possible futures is not automatically a branch that a traveler can enter.

This taxonomy is supported by primary discussions of wormhole time machines and chronology protection (Morris–Thorne–Yurtsever; Hawking), self-consistent CTC initial-value problems (Friedman et al.), and multiple-history models (Friedman et al., 2020). These sources describe different models, not established physical phenomena: [Morris, Thorne & Yurtsever (1988)](https://journals.aps.org/prl/abstract/10.1103/PhysRevLett.61.1446), [Hawking (1992)](https://lweb.cfa.harvard.edu/~loeb/Hawking_C.pdf), [Friedman et al. (1990)](https://journals.aps.org/prd/abstract/10.1103/PhysRevD.42.1915), and [Friedman et al. (2020)](https://journals.aps.org/prd/abstract/10.1103/PhysRevD.102.064062). The [Stanford Encyclopedia of Philosophy overview](https://plato.stanford.edu/entries/time-travel/) is a useful secondary map of the distinctions.

The Living Map already carries these ambitions and many associated questions (P27–P28/P34/P45; R18–R22; Q30/Q39–Q54). The Proposed Changeset is deliberately narrower: authority transfer, explicit execution order, and alternative evolution do not yet define causal geometry, branch identity, or temporal addressing. So the changeset can be a near-term consolidation checklist without being the full vision checklist. Before design work later treats “time travel” as one feature, discussion should first establish which combinations of these axes are in scope. This is a question for the sequential human discussion, not a request to choose a model now.

### Geometry terms that should remain distinct in later design

A second useful separation is:

- **Topology/connectivity:** which regions are adjacent or connected, including holes, identifications, and shortcuts.
- **Coordinates/charts:** numerical labels used to describe points or events; multiple charts may describe the same underlying location.
- **Metric geometry:** what lengths, angles, and intervals mean. Spatial (Riemannian) and spacetime (Lorentzian) metrics have different roles.
- **Causal structure:** which events can influence which others; in relativistic settings, local light-cone structure contributes to this, while global topology can permit closed causal paths.
- **Computation/representation:** the charts, meshes, sparse structures, local frames, procedures, or samples used to calculate and display a model.

These distinctions are established in standard geometry and relativity treatments ([Einstein Online on geometry and gravity](https://www.einstein-online.info/en/spotlight/geometry_force/); [Lorentzian geometry overview](https://arxiv.org/abs/1508.00531)). They matter to USF because current Core types leave geometry largely open, while the POC deliberately assumes one global Euclidean `Vec3`, a positive scalar `dt`, a monotonic update parameter, and direct Newtonian-style influence. The current POC is therefore a useful Scale-0 case, not evidence that these assumptions should be canonical USF contracts.

The practical guardrail is modest: do not infer physical identity from coordinates, causal precedence from Bevy schedule order, or physical chronology from update count. Do not silently equate a Field’s generic address type with a universal global Euclidean point. This does not imply implementing a manifold, metric, causal graph, or time-travel facility in Core now. It simply keeps the distinction visible while authoring the present case.

### Temporal semantics of transport and persistence remain unresolved

The time-model audit exposed an additional relationship question that the current messages/events discussion should eventually address. An **occurrence in modeled reality** and a **message/event delivered by the host** are not automatically the same thing. If history can be revised or branched, content may need to distinguish origin occurrence, delivery occurrence, branch context, causal dependencies, and what survives when the history that produced a message is overwritten. Bevy event/message transport can deliver data in execution, but its delivery lifecycle alone cannot establish those modeled temporal semantics.

Likewise, an append-only audit/revision log could record edits to a model whose in-universe past is mutable. Its storage order would be meta-history, distinct from physical chronology or observer-experienced time. These are future contract questions, not arguments for putting event sourcing or a branch database into today’s POC.

### The research packet’s remaining decision boundary

The evidence gathered so far is enough to orient, but not settle, these questions:

- Which participant/relationship meanings are ontological, and which are just ECS storage or transport?
- What is the minimum “accepted fact” that survives Field representation changes, model handoff, and later history revision?
- Is Scale a domain identity, a hierarchy/resolution axis, a physical attribute, or several explicitly related axes?
- Does classification always create Semantic State, or can classification be provisional evidence that has not been accepted as state?
- Does a Universe composition explicitly name executable implementations and their dependencies, or is compiled module inclusion enough? What does each `*.field.rs` / `*.classifier.rs` author promise about construction, state, integration, and inspection?
- Which meaning of “time travel” and which geometry distinctions must the eventual integrated baseline demonstrate, versus preserve only as open room?
- Does “baseline validated” mean A/B from the Proposed Changeset, or the wider Stage 1 proof gate in the Living Map?

These now form the discussion queue. Further research can supply evidence and sharpen alternatives, but it cannot choose the project’s ontology or acceptable history policy on the user’s behalf.

### Documentation baseline check: Stage 1 Field API is not the current Core API

A final cross-document check found a concrete source-of-truth problem. `docs/USF-Stage-1-Proposal.md` says its section 5 “now records the implemented boundary,” and describes `FieldKey` plus map-backed `Field<K>` as the current `usf-core` API. It also names `usf-poc/src/bevy/gravity.rs` as the POC installation path. Neither claim matches the current tree: `usf-core/src/field.rs` defines `FieldId`, `FieldInstance<R>`, and the storage-independent `FieldRead` trait; there is no `FieldKey` or `Field<K>` in Core or POC, and POC installation is in `crates/usf-poc/src/bevy_integration.rs`. The same stale FieldKey/Field map description appears in the Living Map’s explicitly dated “Proposed minimal core boundary — 20 December 2026” section; its earlier date makes it historical evidence, but the wording still calls that boundary current.

This matters because the Stage 1 proposal’s portability oracle and promotion rule are written against a Core API that does not exist in this checkout, while the actual Core has since gained separate Field, Phenomenon, Semantic State, Kernel, Classifier, and Universe lifecycle contracts. The Stage 1 document’s broader claim—that whole-system responsibilities should be researched in POC scenarios and not automatically promoted into Core—can still be discussed on its merits. Its example API and “current responsibility” table cannot be used as evidence of implemented state without revision. The Living Map already links to the discussion brief and is the cumulative research inventory; a future documentation synchronization should mark this proposal section as historical or update it after the human settles the intended baseline. No code change follows from this mismatch, and this note does not choose whether the current Core API is the right one.

### Classification, accepted Semantic State, and materialization are separate today

The Core contract permits a Classifier to retain working evidence, but its output is arbitrary content-defined data; it neither publishes Semantic State nor selects an evolution model. Core Semantic State is an identified typed value with a content-defined subject; Core does not say that every Semantic State is a classification or define its validity/authority. This makes the user's “perhaps all Semantic State is classification-shaped” idea a live ontology choice, not something the current Core already encodes.

The POC demonstrates a more specific chain: `OrbitalClassifier` retains consecutive-observation evidence and emits candidate/no-candidate; the coordinator/transition owner accepts or invalidates the orbital classification and updates the persistent current Semantic-State value and selected evolution regime. The Mass Classifier is stateless and its result is recomputed as a derived physical quantity; it does not create accepted Semantic State. “Persistent” here means the current accepted state keeps its logical ID across regime changes, not a versioned historical record. The POC does not materialize a new Phenomenon from a classification; the orbital state refers to existing Phenomenon identities. These are concrete distinctions already in the code, but they do not choose whether all accepted Semantic State is classification, whether every classifier output starts provisional, or whether classification may create actors.

The decision surface for later discussion is therefore: (a) whether “classification” names every accepted semantic fact or one kind/source of it; (b) whether classification results can be immediately accepted or must pass a separate authority step; (c) whether persistence means current accepted continuity or history-aware durability; (d) whether classifiers can propose materialization, and who assigns identity/accepts it; and (e) whether invalidation is a classifier result, a validity rule, or a transition-authority decision. Keep classifier working memory, candidate/evidence, accepted Semantic State, and chosen evolution behavior distinct until the user decides their intended relationships.

### Relationships, transport, and authority: current evidence is narrow and explicit

The POC has one operational authored relationship: `MassFieldSources` selects Phenomenon identities for the Mass Field. That relation drives procedural Field construction, gravity evaluation/evolution, and orbital eligibility. It is not a general relation lifecycle. POC runtime commands are synchronous requests from the workbench to the Universe, validated and answered by the transition owner; simulation participants do not currently use a general request/response bus. A prepared candidate is preflighted and then published through one POC-owned path. This is meaningful local authority evidence, not a Core-wide arbitration rule.

USF-ECS provides useful ECS relationship links, buffered messages, triggered events, and observers. Those APIs establish storage/link and delivery/trigger behavior. By themselves they do not establish which delivered occurrence is a cause in modeled reality, who is allowed to accept an effect, whether a set of participant writes is atomic, or what survives a history revision. The Living Map already makes this caution explicit. Treating an ECS message as “a USF causal event” or a relation link as “USF authority” would be an unsupported semantic promotion.

The current unanswered questions are concrete: Are participant-to-participant requests needed, or do typed dependencies plus one authored transition suffice for now? If requests exist, who may answer/reject and when does a result become visible? Is an event an occurrence record, an immediate trigger, or both? What ordering/retry/expiry guarantees matter? Can a relationship itself have identity, state, authority, and lifecycle, or is it an authored typed value/link? Can overlapping mechanisms propose effects, and what authored rule resolves them? Bevy and Rust can inform feasibility, but cannot select the desired semantics.

### Authoring is focused, but the Universe is not yet a complete source of truth

The current POC does provide the requested kind of file organization: focused authored modules for Phenomena, Fields, Kernels, Classifiers, Semantic States, Relations, and a Universe, brought into `src/` by small path modules. That is readable organization, but module inclusion only compiles code. `PocContent` groups initial values/configuration; the Universe separately builds `DefinitionInventory`; `src/bevy_integration.rs` separately installs concrete hosted participants and the transition system. The explicit current implementation plan says these are separate Rust paths and may drift, and specifically rejects manufacturing a fake executable registry for stateless algorithms. The prior approved spec originally asked for one composition driving both inventory and installation; a user-directed later plan refinement superseded that wording. This history explains why the present code is not simply an accidental half-implementation: the exact authoring promise changed, and it remains a decision surface.

A second coupling is easy to miss: authored definition files import `DefinitionInventory` descriptor types from `usf-bevy-host`. These DTOs are documentation/inspection values, not simulation identity or executable bindings. Thus the Core remains Bevy-independent, while authored POC concept modules still depend on host-owned inspection vocabulary. Whether those descriptors are content declarations, adapter projections, or something else is not settled by their current Rust location.

USF-ECS demonstrates another promising but incomplete shape: a typed `UniverseComposition::install` can make one selected composition explicit, and the example installs Phenomena, Field representations, classifier state, and accepted Semantic State. However, the example registers its transition/report systems separately after installation, and its “no partial install” guarantee is documented rather than enforced by the type signature. It therefore demonstrates a useful composition seam, not yet the complete ideal authoring experience or a unified runtime of the current POC.

The author-facing contract still needs a precise answer to: what does a focused `X.field.rs` or `Y.classifier.rs` promise beyond compiling—a Rust implementation, authored parameters, an included participant, an executable binding, an inspection description, or some combination? What is the smallest explicit edit that makes a new concept exist, enter this Universe, participate in a transition, and become inspectable? The answer can be explicit typed composition; hidden registration is not required. The important quality bar is that the code’s names and file locations match what they actually guarantee.
