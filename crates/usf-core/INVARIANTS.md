# USF Core contract invariants

This document records the behavioral meaning of the Core contracts for
architectural review. It is not a test plan or an endorsement of every
adjacent tool or integration API as a Core responsibility. Runtime host/exchange and inspection contracts are owned by the runtime workbench app, in `crates/apps/usf-runtime-workbench/src/runtime_api`. POC-specific Bevy installation is authored in `crates/content/usf-poc/src/bevy/`; the generic host remains in `usf-bevy-host`.

## Storage-independent Field reads

- `FieldRead` describes sampling, not storage. A computed Field can implement
  it without using Core's map-backed `Field<K>`.
- `Ok(Some(value))` means a value is present, including numeric zero;
  `Ok(None)` means the address has no value. `Err` means sampling could not
  provide a value, for example because the request is invalid or the Field is
  unavailable. The concrete error type decides whether those failure reasons
  are distinct. Consumers must not collapse presence, absence, and failure.
- Map-backed `Field<K>` needs to clone a value to return an owned sample. That
  adapter constraint must not leak into the general read contract.

## Semantic State identity, subject, and typed value

- `SemanticState<T, Subject>` pairs a content-assigned `SemanticStateId` with
  a content-defined subject and typed value. Replacing either while retaining
  the instance preserves its logical identity.
- Core does not define the subject ontology, derive/invalidation rules,
  authority, history, storage, or interaction with Fields and Phenomena. Those
  meanings remain with authored content and its runtime integration.

## Mechanism evaluation

- `Kernel<Inputs>` receives typed inputs and returns a typed candidate output
  or content-defined error. Its mutable receiver permits mechanism-local
  state, but evaluating it does not publish changes to Universe state.
- `Classifier<Inputs>` has its own mutable receiver for recognition evidence
  and returns a content-defined observation. It does not choose an evolution
  model or publish Semantic State by virtue of implementing the contract.
- Scheduling, constructing inputs, coordinating mechanisms, and publishing
  authoritative state transitions remain content/runtime integration work.

## Content definition descriptions

- `DefinitionInventory` and its descriptor records define a small, data-only
  vocabulary for describing authored Phenomenon types, Fields, Kernels,
  Classifiers, and Semantic State schemas. They do not register or execute
  those concepts, inspect Rust implementations, or validate that declared
  dependencies match runtime behavior.
- Content owns each concrete inventory. The gravity POC builds its inventory
  from the same IDs and type declarations used by its implementations. This
  reduces duplicate identity declarations, but does not make descriptive
  strings or implementation behavior compiler-verified.

Runtime snapshot/command invariants are documented at
`crates/apps/usf-runtime-workbench/src/runtime_api/INVARIANTS.md`; they are app integration contracts rather than Core language contracts. The app protocol returns Core's data-only descriptors, while the POC authors the concrete inventory. Struct construction, enum
round-trips, and snapshot fields that merely mirror their declared Rust shape
are intentionally not tested on their own.

## Scope

These are small semantic and behavior contracts, not a universal ontology for
Field storage, Phenomenon recognition, or Semantic State. Their invariants are
not a blanket instruction to add automated tests.
Serialization policy belongs to consumers/adapters; the Core package currently
has no serialization dependency.
