# USF — Active pseudo-architecture

Revision 0.0.5 — candidate, design-first.

**Start with [the first invocation](../design/first_invocation.rs).** It is a single Rust-like execution sketch, not a Cargo target. Read it in order. The research map is the requirement inventory, not an instruction to implement every idea immediately.

## Scope of this iteration

A universe is authored, created with seed 42, and advanced. Its first eligible kernel establishes one named scale-global field at the largest scale. Repeating the operation preserves established state. Finer context and the eventual single cube at MID remain the same continuous scenario, but are not specified yet.

The definition supplies domain-specific behavior; the framework supplies invocation eligibility, access and state coordination. How these responsibilities are realized is the topic of this research, not a settled API.

## What was deliberately removed

The first executable experiment at commit `08ac670b45fe250b592557990014365a8ff127fe` used a Bevy App, type-erased HashMap storage, string field identities, a boxed kernel registry, and a hardcoded largest-scale invocation. These are implementation choices, not established USF primitives.

The experiment also had unresolved contradictions: the field registration did not establish its payload type while unset; access was not restricted to the declared kernel; all kernels were invoked at the same scale; and the POC referenced a scale variant missing from the newer scale catalogue. Fixing those implementation details now would risk committing to the wrong abstractions.

The earlier code and scale catalogue remain in Git history. No requirement was removed by pruning implementation. Consult [the research map](USF-Living-Research-Map.md) when a question requires that wider context.

## The next question

What makes the very first invocation eligible?

- Candidate A: creation establishes a minimal available root context, but no seed-field value. The first kernel establishes that value.
- Candidate B: the root context itself emerges through simulation, which then requires an even earlier execution context.

Do not choose by convenience or assume a spatial chunk, global physical clock, or a particular storage backend. Neither alternative has been accepted yet. The sketch's observations describe candidate A's proposed outcome, not proof.

## Working method

One scenario. One justified expansion at a time. Rust-like call sites before concrete machinery. Record the unknowns directly in the sketch and discuss them before proceeding. When an implementation becomes useful as an experiment, it should test an agreed claim, not replace the conceptual design.
