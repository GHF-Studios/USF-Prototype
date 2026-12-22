# USF Definition Inventory Design

## Intent

Make a Universe Definition and its live state understandable from explicit, typed Rust declarations. A reader should be able to enumerate the POC's Phenomenon types, stored and computed Fields, semantic classifiers, and semantic-state schemas without reconstructing the design from Bevy registration side effects or UI snapshots.

## Why

At `c339371`, Core has `PhenomenonId`, an identity-only `Phenomenon` trait, typed `Field<K>` storage, and runtime observation DTOs. It has no definition inventory. The POC's Phenomenon `kind` is a string; `PointMasses` is a storage key; the computed gravity field is not declared alongside it; and orbital recognition and state are combined in `OrbitalSemantics`. The POC currently projects that semantic state as a `FieldSnapshot`, which the Living Research Map explicitly warns must not settle ontology.

## Approaches considered

1. **POC-authored inventory through a small Core description contract — selected.** Core owns only backend-neutral descriptor types and the contract by which a `UniverseDefinition` exposes its inventory. The POC owns its typed definitions, classifier code, and state. One POC definition value is the source used both to enumerate content and instantiate it. This keeps domain meaning in the POC while making the inventory visible through Core.
2. **A richer, typed definition and registry framework in Core.** This could give future content stronger common structure, but it would put more ontology and schema policy into Core before a second domain demonstrates reuse. Rejected for this pass.
3. **Infer the inventory from Bevy registration, the composition graph, or runtime snapshots.** These sources describe execution wiring or current values, not the complete authored concepts. They also cannot reliably distinguish semantic state from fields. Rejected.

## Design

- Core adds a compact, data-only `DefinitionInventory` with separate lists of `PhenomenonTypeDefinition`, `FieldDefinition`, `ClassifierDefinition`, and `SemanticStateDefinition`, plus `DefinitionProperty` for named typed properties. IDs, Rust type labels, and cross-definition references are explicit strings. Field definitions declare stored/computed kind, address/value Rust type labels, and source Field IDs; classifier definitions declare Field inputs and one semantic-state output; Phenomenon types declare their properties and manifested Field IDs; semantic-state definitions declare their properties. `UniverseDefinition::inventory(&self) -> DefinitionInventory` exposes the content. These descriptors describe authored content; they do not execute or validate domain algorithms, infer Rust schemas, or add a general plugin/registry runtime.
- Descriptor fields are: `DefinitionInventory { phenomenon_types, fields, classifiers, semantic_states }`; `PhenomenonTypeDefinition { id, name, rust_type, description, properties, manifested_by_fields }`; `FieldDefinition { id, name, rust_type, address_type, value_type, description, kind, source_field_ids }`; `ClassifierDefinition { id, name, rust_type, description, input_field_ids, output_semantic_state_id }`; `SemanticStateDefinition { id, name, rust_type, description, properties }`; and `DefinitionProperty { name, rust_type, description }`. `FieldDefinitionKind` is exactly `Stored | Computed`.
- The POC owns one explicit gravity Universe Definition and its inventory. Concrete Rust types and functions remain authoritative implementations. The inventory names the actual POC types, links the `PointMasses` stored Field to the PointMass phenomenon manifestation, declares the computed gravitational-acceleration Field and its source dependency, and declares orbital recognition separately from the semantic state it produces.
- A Phenomenon type is distinct from a runtime Phenomenon identity/instance and from field values that manifest its quantitative state. A stored Field is distinct from a computed Field. A classifier definition is distinct from the classifier's executable Rust code and its current semantic-state value.
- The POC's orbital classifier and its produced `OrbitalSemanticState` become distinct code responsibilities. The exposed POC semantic state contains the active classification and the pair/elements/barycenter values that directly drive evolution. The classifier's entry-evidence counter remains private; reason and perturbation ratio are diagnostics; simulation time and trajectory segment remain runtime/provenance data. Mark this record as derived current-run POC state, without a Core-wide authority or persistence claim. This describes the current POC without deciding whether classifiers are globally separate primitives or kernel roles.
- Runtime projection gets a separate `UniverseSnapshot::semantic_states: Vec<SemanticStateSnapshot>`, where each `SemanticStateSnapshot` has a definition ID, zero or more subject Phenomenon IDs, and an inspectable value. Subject association is observational and does not imply ownership or authority. Orbital semantic state is removed from `FieldSnapshot`; Fields and Semantic State remain distinct in Core-facing data. The workbench receives only the adapter changes necessary to consume that corrected projection; no UI redesign or definition editor is included.
- Definitions remain authored and changed as Rust content in this pass. No runtime Definition mutation, arbitrary reflection, generated type system, general classifier executor, or new build-time workbench behavior is introduced. Inventory metadata must be explicit and deterministic; consumers must not claim compiler reflection.

## Research constraints

- Preserve the Living Research Map's distinction among Fields, Semantic State, and Phenomena (P14, R09, Q24).
- Do not settle Q24's authority/continuity questions or R03.6–R03.7's actor/materialisation boundary.
- Preserve the open question in R14.4 about classifiers as distinct primitives versus kernel roles.
- Distinguish derived classification from persistent semantic information; this POC inventory labels what the current orbital implementation stores but does not generalize a universal authority policy (R09.4–R09.5, Q21, Q23).
- Keep `usf-core` backend-neutral and smaller than any content implementation. Bevy schedules, resources, gravity, orbit mathematics, and the concrete definitions stay in `usf-poc`.

## Success criteria

1. The Core contract can enumerate one definition inventory without depending on Bevy or POC types.
2. The POC explicitly lists its concrete Phenomenon, Field, classifier, and semantic-state definitions, and the executable setup consumes the same content definition.
3. Tests can check inventory completeness and declared dependencies against the actual POC definition.
4. `UniverseSnapshot` represents semantic states independently from Fields; no orbital semantic value is published as a Field.
5. Existing two-mass simulation, runtime edits, orbit classification, and workbench views continue to operate through Core contracts.

## Out of scope

- A universal ontology or classifier execution engine.
- Runtime editing or persistence of the Universe Definition.
- Deriving schemas from Rust compiler reflection or arbitrary macros.
- Refactoring the compositor graph model unless the definition inventory exposes a concrete mismatch that cannot be handled locally.
- New workbench UI/UX work beyond the minimum projection adaptation.
