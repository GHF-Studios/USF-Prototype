# USF — Active pseudo-architecture

Revision 0.0.6 — candidate, design-first.

**Read [the execution sketch](../design/first_invocation.rs) top to bottom.** It is a single Rust-like design, not a Cargo target. The research map is a requirement inventory, not an instruction to implement everything.

## What this iteration explores

One universe, seed 42. A first kernel establishes a scale-global value at MAX. A subsequent POC request for the adjacent finer scale permits the same model to establish a value there, using the established coarser value. The toy function adds 1, so the two observable values are 42 and 43. This is not a physical model or a commitment to a seed algorithm.

The continuous scenario still proceeds through empty intermediate scales to one cube at MID. No cube, observer loading system, chunk representation or physics kernel is introduced here.

Four responsibilities are now explicitly distinct:

| Responsibility | This candidate |
|---|---|
| Initial availability | Creation makes the declared initial root context available/requested, not generated values. |
| Demand | Requests which context should become available; a field read never triggers it implicitly. |
| Eligibility | Declared prerequisites decide whether a model can operate in a particular context. |
| Execution/publication | Grants field access, runs the model and makes its successful writes available. |

The choice to bootstrap the root address in creation is a **provisional** simplification. It does not create physical state or require a root chunk. The alternative—establishing even that context through simulation—would first need another execution context. We have not proved this candidate is the right general abstraction.

## Invariants to stress-test

- Addressing, availability, access and the presence of a value are different things. Denied/unavailable is not unset.
- Field identity does not follow from payload type alone. A registered field has its declared type even when unset.
- A kernel declaration defines its potential applicability and permissions; an invocation receives only appropriate grants. The framework must enforce those grants rather than trusting its caller.
- Top-down generation is a dependency of the toy model here: finer seed generation requires a committed coarser seed. Cross-scale reads are not globally restricted to that direction.
- No physical state can be accessed if unavailable; no hidden materialization occurs during read. The demand/eligibility mechanism must avoid circular waiting.
- No global physical clock, mandatory single kernel execution per host update, or Bevy storage model is implied.

## Still unresolved (in order of relevance)

1. **Context demand and initial eligibility:** who establishes which field addresses are available, and at what point? What constitutes a context without spatial chunks?
2. **Declarative prerequisites:** how can domain code express dependencies and applicability without forcing an arbitrary computational evaluation or accidentally imposing a global hierarchy?
3. **Invocation access:** how do static declarations and dynamic address/availability checks jointly enforce permissions?
4. **Publication:** how do multiple writes, conflicts and failures become visible? The toy case assumes successful writes visible before a dependent invocation; no general transaction/causality policy is implied.

These are deliberately left as question marks at their use sites, not speculative struct names. The next expansion should pressure-test them through a concrete interaction instead of building a general scheduler in anticipation.

## Historical and deferred work

The first executable experiment at commit `08ac670b45fe250b592557990014365a8ff127fe` used a Bevy App, type-erased HashMap storage, string field identities, boxed kernel registry, and hardcoded largest-scale invocation. Its storage did not establish payload type while unset, access was not restricted by kernel, and the POC referenced a missing scale variant. Those implementation decisions are parked; the original code and scale catalogue remain in Git history.

The [Living Research Map](USF-Living-Research-Map.md) retains the broader requirements, including multidimensional scales, fields, semantic state, phenomena, ownership, causal propagation, representation refinement, topology, persistence and canonical constraints. They are intentionally not translated into additional types before the continuous scenario needs them.

One scenario, one justified expansion at a time. Use concise Rustdocs, explicit unknowns and evidence; write runnable experiments only where they clarify an agreed claim.
