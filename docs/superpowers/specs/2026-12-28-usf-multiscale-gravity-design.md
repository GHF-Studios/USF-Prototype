# USF multi-scale gravity and spacetime design

## Purpose

Use the existing gravity/orbit POC to prove two genuinely related spatial
scales. A scale must select an authored domain with its own representation and
spacetime mapping; it must not be a label or UI filter. The first proof should
remain POC-owned. Core continues to own scale identity only until another
content model demonstrates a shared contract.

## Research constraints

- The Living Research Map establishes that outer compute cadence and simulated
  temporal scale are distinct (P17/R12.1), that faster processes need meaningful
  coarse consequences (R12.3), and that a high-scale visit can imply substantial
  finer-scale evolution (R12.4). It does not approve one universal mapping law.
- Spatial scale, hierarchy membership, coordinate units/frame, representational
  resolution, solver cadence, and local semantic time are separate concepts.
- The scale-time model must not be conflated with relativistic proper time.
  Nontrivial spatial/time mappings are an authored spacetime model; they are not
  a claim of General Relativity.
- Field procedures stay authoritative. Derived aggregates, charts, solver
  states, and acceleration structures must not become duplicate realities.
- The POC's authored transition remains the authority that validates and
  publishes coupled accepted state.

## Proposed first proof

Use the Earth–Moon subsystem as a nested representation:

- The parent domain contains the Sun and one Earth–Moon aggregate.
- The child domain contains Earth and Moon as separate Phenomena.
- A typed parent/child relation states that the aggregate is a representation
  of those child participants, rather than a third source of mass.
- At a shared canonical epoch, the parent aggregate's total mass, barycenter
  position, and barycenter velocity agree with the child values.
- Parent gravity uses the aggregate once. Child evolution uses its mutual
  interaction and a parent-derived differential external influence. Neither
  the parent aggregate nor its children may be double-counted.
- A scale-time map states how each domain's local semantic time relates to
  canonical causal time. The first implementation uses explicit monotone maps
  and a bounded ratio; derivatives are transformed by the map, not by scaling
  `dt` alone. Both domains are compared or coupled only at mapped epochs.
- A spatial chart maps a domain's local coordinates into its parent/canonical
  frame and defines the corresponding position, velocity, and acceleration
  transforms. The first proof may use a nonlinear chart to establish that
  coordinate mappings are not presumed affine. Newtonian gravity remains
  evaluated in its declared Euclidean physical frame. A curved physical metric
  and its gravity law are separate follow-up work; a nonlinear chart alone is
  not curved geometry.

This is the smallest credible slice for hierarchy, cross-scale identity,
spatial mapping, temporal mapping, derivative handling, and gravity coupling.
It does not attempt all 36 Solar System bodies at two scales, 70 levels,
arbitrary chart topology, dynamic metric fields, relativistic gravity, or
unbounded time ratios.

## Runtime shape

Keep authored scale-domain metadata beside the POC Universe composition. The
POC engine owns mapping evaluation, synchronized transition preparation, and
preflight/publication. A step produces one candidate across all participating
domains, then publishes it atomically under the existing exclusive ECS path.
Do not add a generic scale scheduler to Core for this experiment.

The runtime observation must identify a phenomenon's scale membership and
frame/time context before the workbench can claim to visualize multiple scales.
The workbench should remain read-only downstream for this pass; its scale page
must stop implying that changing a selector changes simulation semantics.

## Acceptance evidence

1. The authored composition has two related scale domains and one explicit
   parent/child representation relation.
2. One POC transition advances or evaluates both domains according to their
   authored spacetime maps, with one publication authority.
3. Gravity consumes the parent aggregate once and the child Earth/Moon sources
   once in their distinct domains; no participant is double-counted.
4. At synchronization, child mass, barycenter position, and barycenter velocity
   match the parent aggregate within documented numerical tolerance.
5. Position, velocity, and acceleration transforms are explicit and use the
   chain rule for the selected spatial/time maps.
6. Observation data truthfully carries scale and epoch/frame context. UI
   controls do not fabricate unsupported cross-scale behavior.
7. The existing two-mass and one-scale Solar System scenarios remain available.
8. The implementation records measured simulation and observation costs; the
   UI may not be mistaken for kernel cost.

## Open after this proof

- General time mappings, rates that vary with state, causal ordering under
  non-monotone time, and whether time may branch or loop.
- Curved physical metrics, geodesics, and the domain law that defines gravity
  on those metrics.
- Promotion/demotion of arbitrary collections, uncertainty/aggregation policy,
  collisions and non-gravitational interactions across scales.
- Whether any scale, spacetime-map, or hierarchy contract should move into Core
  or USF ECS. This POC alone is not enough evidence to decide that.
