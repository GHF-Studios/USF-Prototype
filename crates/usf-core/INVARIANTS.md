# USF Core contract invariants

This document records the behavioral meaning of the Core contracts for
architectural review. It is not a test plan or an endorsement of every
adjacent tool or integration API as a Core responsibility. Core owns
backend-neutral simulation contracts and the typed, data-only exchange used by
runtime tools. The POC owns content definitions, observations, and command
semantics; `usf-ecs` and `usf-app` provide Bevy-backed execution; the workbench
UI presents the Core exchange without depending on Bevy or POC types.

## Field access

- `Field` defines both address sampling and typed procedure access as peer
  operations. Every concrete Field implements both through the same contract.
- Core does not prescribe procedure behavior, combination, storage, indexing, or
  acceleration. A Field implementation decides how its procedures produce its
  address samples.
- `FieldInstance<R>` keeps the logical `FieldId` separate from its concrete
  representation and forwards both operations.
- `Ok(Some(value))` means a value is present, including numeric zero;
  `Ok(None)` means the address has no value. `Err` means sampling could not
  provide a value, for example because the request is invalid or the Field is
  unavailable. The concrete error type decides whether those failure reasons
  are distinct. Consumers must not collapse presence, absence, and failure.
- Address and value requirements remain implementation-defined. Storage-backed
  or accelerated representations may expose their own typed procedures without
  adopting a Core collection, map, or grid model.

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

`UniverseDefinition` creates one concrete `UniverseState`; Core does not
require that state to use Bevy or any other runtime backend. `step` advances
the content-defined Universe once and `reset` restores its initial state.
Each definition also declares its own scale identity type and scale domains.
Those generic contracts remain content-defined; the explicit `Scale` foundation
below supplies the fixed spatial meaning used by the cube proof. Neither
contract prescribes execution order.
`RuntimeAccess` is a backend-neutral exchange contract layered on the
`UniverseState` lifecycle. It defines owned observation, sampling, command,
and description values, but does not choose how content validates or applies
commands, how a Field represents data, or how the UI renders a snapshot. The
POC owns those concrete projections and mutation rules. These app-facing
contracts live in Core so the workbench UI needs no POC- or backend-specific
dependency; they are not themselves a universal simulation ontology.

## Scope

These are small semantic and behavior contracts, not a universal ontology for
Field storage, Phenomenon recognition, or Semantic State. Their invariants are
not a blanket instruction to add automated tests.
Serialization policy belongs to consumers/adapters; the Core package currently
has no serialization dependency.

## Fixed spatial scale, local position, and address path

- `Scale` is exactly the 71-value spatial ladder S+35 through S−35. Larger
  exponents mean coarser units. Endpoints return no further coarser/finer scale.
  Coordinate conversion from S+a to S+b multiplies by `10^(a-b)` at the same
  origin: one finer step multiplies coordinates by 10, one coarser step divides
  by 10. Conversion changes units, not logical identity or physical size.
- `LocalPosition` holds three finite `f64` coordinates. Construction and unit
  conversion reject NaN/infinity, including overflow. Negative and outside-cell
  positions are valid positions. Scale and origin are supplied by the caller;
  the type does not silently infer either. Floating-point rounding and
  underflow still apply; scale conversion is not exact arithmetic.
- An address cell has half-open bounds `[0, 1)` on every axis in its own local
  frame, and subdivides into ten cells per axis. `ChildCell` stores exactly
  three digits in `0..10`. Child `d` owns `[d/10, (d+1)/10)` using the `f64`
  representation of each boundary. Selection compares the input against these
  bounds before multiplication: a value immediately below a boundary stays in
  the lower child even when multiplying by ten would round onto that boundary.
  Zero is included and one is excluded. Negative/outside-cell inputs are
  rejected, never wrapped. Child-cell selection itself is scale-neutral
  arithmetic; engine traversal must also obtain a finer scale/address.
- Rebasing computes `q = (p-d/10)*10`; the inverse computes `p = d/10+q/10`.
  These express the mathematical tenfold unit change and origin translation.
  Both use the same represented origin and require `[0, 1)` local coordinates.
  Round trips are approximate in `f64`. A rounded local value of 1 is clamped
  to the preceding representable value; inverse results are clamped to the
  addressed child's half-open interval, including its lower bound and excluding
  its upper bound. Deep descent operates on bounded local coordinates, not a
  repeatedly enlarged absolute `f64`; this does not recover precision absent
  from the source input.
- `ScalePathAddress` is a root scale, integer root-chart cell, and ordered
  child-cell path. Each child
  consumes exactly one finer scale; the longest path is 70 edges and cannot
  descend past S−35. Parent removes one edge without changing root placement.
  Engine code supplies the root chart's identity; the integer root cell plus
  path locates a region within that chart but does not identify a Phenomenon or
  an ECS entity.
- `AddressedPosition` pairs that address with a bounded `[0, 1)` local
  remainder. Re-expression across a scale selects or removes the corresponding
  child digit; translation carries across child digits and then root cells.
  The local remainder stays bounded while the address records which nested
  region contains it. This is spatial addressing only; it does not prescribe
  residency, topology, or camera presentation.
- Address-cell extent is a coordinate partition, not a model's physical extent.
  A physical cube may span many cells or only part of one; authored placement
  and extent remain separate from this path. No tree enumeration, materializer,
  model selection, ECS dependency, or content-facing address requirement is
  implied by these compact math contracts.
