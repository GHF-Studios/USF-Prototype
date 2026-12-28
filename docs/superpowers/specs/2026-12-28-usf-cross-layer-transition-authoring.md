# USF Cross-Layer Transition and Authoring Design

**Status:** Proposed design for owner review. The underlying three-layer model is agreed; these are the first concrete POC-level decisions derived from it.

## Problem

The POC already has separate Phenomenon-, Semantic-State-, and Field-originating paths, but their preparation is hand-wired. Startup classifies Mass Field procedures into `SphericalMass` and then materializes PointMass Phenomena. Runtime Phenomenon creation prepares Semantic-State and Field changes. Orbital Semantic-State edits prepare physical state and Field changes. Only the last publication boundary is shared. Instance names are synthesized from IDs instead of authored and carried with Phenomena.

## Proposed model

The three layers remain distinct domains with distinct state. A simulation change may originate in any one of them. Content interprets that origin and prepares the changes it can justify in the other layers. An explicit rich creation (for example, a named spherical mass) supplies enough authored information to initialize its Phenomenon manifestation, Semantic State, and Field contribution together. An inferred Field-originating change only produces higher-layer state when a classifier has sufficient evidence; it does not invent canonical identity or a human name from physical values.

Source-specific authoring APIs remain distinct because their meanings and available information differ. They converge on one POC-owned prepared candidate and one publication boundary. This is not a universal Core cross-layer transaction or a single shared object/state type. The POC composition owns the mappings, policy, and affected participants.

## Transition outcomes

- A successful resolution prepares every affected participant and Field representation, checks identity and content-specific coherence, then publishes the candidate together.
- A valid classifier result saying “no longer supported” may accept Semantic-State decay and linked Phenomenon/Field removal.
- A required mechanism that cannot compute or validate its transition is an execution failure; it must not partially publish. The POC's existing requirement is to panic the application when required simulation work cannot be performed.
- No classifier may defer required classification across ticks in this POC. Unsupported domain state is an authored semantic outcome; a technical inability to perform required work is an application failure.

## Identity and names

Stable logical identity must survive the relation among a Phenomenon, its accepted Semantic State, and any linked Field contribution. Names belong to authored Phenomenon metadata, not to the scalar/vector sampling result or a disposable Field-population step. A Field-only inference may materialize an unnamed or content-generically named Phenomenon, but an author-supplied canonical name must travel explicitly with the originating change. The workbench only displays that content-provided label.

## Scenario consequence

A development scenario is a POC-authored starting composition, not a Core ontology type and not a sequence of UI spawn commands. It must be able to express explicit rich object creation and, if useful, Field-only starting state as separate homogeneous authored categories. Loading a scenario constructs and validates a candidate Universe State before replacing the active run; reset restores the active scenario. Scenario format remains a separate decision: native Rust is immediately type-safe and matches current content modules, while an external data format helps author large body lists but needs a stable schema and explicit rules for referring to executable content. Arbitrary startup scripts are not part of this proposal.

The first object-model slice should make the existing two-mass scene express the explicit rich-creation path and carry authored names through runtime observation. A separate field-only path remains available to demonstrate inference. Solar-System-scale data and orbit classification for many-body systems are later scenario work; the current orbital classifier only recognizes a two-body pair.

## Boundaries

- **USF Core:** remains ECS-independent and does not define scenarios, field acceleration trees, labels, or a universal cross-layer object.
- **USF POC:** owns the typed source-layer inputs, mappings, classification/materialization policy, and coherent prepared transition.
- **Spacetime Engine:** owns reusable spatial acceleration and numerical tools. The public Engine repository has no source tree available in this checkout, so the existing POC octree remains local prototype evidence until it can be extracted and validated against Engine code.
- **Runtime workbench:** selects/loads a development scenario and presents accepted names/state. It does not construct domain content or directly synchronize the three layers.

## Deliberately unresolved

- Whether a Semantic State authored as a starting condition is already accepted state or an initial proposal that must gain Field grounding.
- Which classes of Field-originated contributions can persist without a Semantic State/Phenomenon backing, and their exact lifetime.
- Whether cross-layer links are stored as explicit relations, shared stable identities, or both for a given content relation.
- The external scenario file format and whether it is needed before the initial Rust-authored scenario catalog is proven.
- The general Classifier interface beyond the POC's concrete per-procedure Mass classifier and two-body orbital classifier.
