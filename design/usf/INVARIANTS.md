# USF Core contract invariants

This document records the reasons for the small set of Core tests that guard
behavioral contracts. It is not an endorsement of every current module as a
Core responsibility. In particular, ownership of `runtime` and
`composition_graph` remains under review.

## Storage-independent Field reads

- `FieldRead` describes sampling, not storage. A computed Field can implement
  it without using Core's map-backed `Field<K>`.
- `Ok(None)` means the address has no value; `Err` means evaluation failed.
  Consumers must not collapse these outcomes.
- Map-backed `Field<K>` needs to clone a value to return an owned sample. That
  adapter constraint must not leak into the general read contract.

These are worth testing because conflating absence with failure or making the
map adapter's bounds universal would silently rule out useful computed Fields.

## Definition and runtime contracts

- Inventory is authored content description. Reading it must not instantiate,
  step, observe, or mutate live state.
- A Phenomenon snapshot owns its projected property values. Those properties
  remain Phenomenon state and do not become stored Field entries as a side
  effect of observation.
- Content applies runtime commands and allocates new Phenomenon identities;
  a host receives the identity in the successful creation outcome rather than
  inventing one independently.
- Field probes carry their own IDs. Each requested probe can retain its own
  successful value or local sampling error, regardless of response ordering.

These tests protect observable host/content boundaries. Struct construction,
enum round-trips, and snapshot fields that merely mirror their declared Rust
shape are intentionally not tested on their own.

## Scope

These contracts are backend-neutral transport and observation behavior, not a
universal ontology for Field storage, Phenomenon recognition, Semantic State,
or runtime editing policy. Current type choices and module placement may be
revised as those boundaries are clarified.
