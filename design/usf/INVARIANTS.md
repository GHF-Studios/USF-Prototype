# USF Core contract invariants

This document records the reasons for the small set of Core tests that guard
behavioral contracts. It is not an endorsement of every adjacent tool or
integration API as a Core responsibility. Runtime host/exchange contracts now
live in `usf-runtime-api`; Rust graph composition and code generation now live
in `usf-composition-graph`.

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

These are worth testing because conflating absence with failure or making the
map adapter's bounds universal would silently rule out useful computed Fields.

## Semantic State identity and typed value

- `SemanticState<T>` pairs a content-assigned `SemanticStateId` with a
  content-defined typed value. Replacing the value with another Rust type
  preserves the logical semantic-state identity.
- Core does not define the state’s subjects, derive/invalidation rules,
  authority, history, storage, or interaction with Fields and Phenomena. Those
  meanings remain with authored content and its runtime integration.

The identity-preservation test protects the one guarantee made by this wrapper.
The non-Bevy consumer exercises the public contract without imposing Bevy
component, thread-safety, or storage requirements.

Runtime snapshot/command invariants are documented at
`design/usf-runtime-api/INVARIANTS.md`; they are integration contracts rather
than Core language contracts. Descriptive content inventory is also owned by
`usf-runtime-api`, because it exists for inspection and does not define the
behavioral Field or Phenomenon contracts. Struct construction, enum
round-trips, and snapshot fields that merely mirror their declared Rust shape
are intentionally not tested on their own.

## Scope

These are small semantic vocabulary contracts, not a universal
ontology for Field storage, Phenomenon recognition, or Semantic State.
Serialization policy belongs to consumers/adapters; the Core package currently
has no serialization dependency.
