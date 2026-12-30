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
- Core does not prescribe procedure behavior, combination, storage, indexing,
  acceleration, or a required correspondence between exposed procedures and
  samples. Each Field implementation/content defines that correspondence,
  including whether samples are derived from procedures, approximate them, or
  are maintained independently. Core exposes both access paths but does not
  validate their coherence.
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
Core does not interpret those values as spatial magnitude, hierarchy, or
execution order; host/content integrations choose those meanings explicitly.
`RuntimeAccess` is a backend-neutral exchange contract layered on the
`UniverseState` lifecycle. It defines owned observation, sampling, command,
and description values, but does not choose how content validates or applies
commands, how a Field represents data, or how the UI renders a snapshot. The
POC owns those concrete projections and mutation rules. These app-facing
contracts live in Core so the workbench UI needs no POC- or backend-specific
dependency; they are not themselves a universal simulation ontology.

View demand is input, not a Core world-generation command. Content may use it
to maintain temporary presentation residency, request canonical realization
work, or ignore it. Temporary view geometry/residency is distinct from a
Phenomenon's stable, scale-local `RealizationId`; content defines whether
servicing demand can cause canonical Universe State changes. Servicing demand
must not advance simulation time.

## Scope

These are small semantic and behavior contracts, not a universal ontology for
Field storage, Phenomenon recognition, or Semantic State. Their invariants are
not a blanket instruction to add automated tests.
Serialization policy belongs to consumers/adapters; the Core package currently
has no serialization dependency.
