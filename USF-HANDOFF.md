# USF-Prototype: Codex continuation brief

## Purpose and environment

Continue an extensive, deliberately collaborative research/design conversation with Leslie-John Richardson about the Universal Simulation Framework (USF), the prospective core of Spacetime Engine and ultimately Loo Cast. This is a real Rust research prototype, not a feature migration or another Vapor product.

The repository already exists at:

```text
/home/leslieghf/RustroverProjects/USF-Prototype
```

It is deliberately **outside** the Vapor sources directory. Use one Git repository / Cargo workspace with two crates initially:

- `usf`: general framework/library.
- `usf-poc`: executable continuous scenario consuming only the public USF API; integration tests can live in the relevant crate.

Do not depend on Vapor, the existing Spacetime Engine, Loo Cast or their project infrastructure. The eventual goal is to transfer the proven framework into Spacetime Engine, not to prematurely integrate it. Respect the existing repository contents and user changes. Inspect the live working tree, AGENTS.md, manifests, available toolchain and git status before acting. Do not initialize over existing work.

## Read the two accompanying documents

1. `docs/USF-Pseudo-Architecture.md` — v0.0.4. This is the latest **active** code-facing sketch, not working Rust.
2. `docs/USF-Living-Research-Map.md` — checkpoint 09. This is a cumulative theory inventory, requirements, candidate mechanisms, open questions, tensions and phased validation roadmap. It is not a finalized specification. Read its synthesis and stage gates as well as relevant entries, and progressively consult it as the scenario advances.

The active sketch is newer than the research map. This handoff captures subsequent decisions and the intended change of research medium. Neither document is a license to implement all of the ideas at once. Preserve the documents as dated source context; distinguish new agreed conclusions from hypotheses.

## Collaborative working style — important

The principal aim is to develop a **self-coherent and minimal theory** through executable code, not to maximize feature delivery or produce huge architectural proposals. The user has explored this vision for years. They want to understand and steer the design themselves.

- Discuss in short, focused steps. Show the code for one concrete step, justify why it exists, and let the user intervene before progressing to the next unresolved architectural decision.
- Continue **one continuous scenario** from universe creation, not independent disconnected demonstrations or a collection of abstract structs.
- Introduce an abstraction only when an actual operation in that scenario requires it. Good code should explain itself, with concise Rustdocs stating semantic responsibilities, invariants, assumptions, and limitations; no circular definitions.
- Replace pseudo-code with working Rust incrementally. Make real minimal implementations and executable tests for agreed behavior. Use explicit gaps or `todo!()` only off the currently exercised path; do not make a passing test by skipping or pretending to implement its behavior.
- Do not silently settle open decisions. Explain the issue and the trade-off; ask before making consequential commitments. Prefer simple testable alternatives and keep earlier abstractions freely refactorable or deletable.
- Treat the compiler, tests and runtime observations as research instruments. The objective is a minimal, integrated vertical slice exercising its selected responsibilities together, and subsequent slices progressively extending it. Avoid both disconnected module-first development and an all-features-first implementation.
- Strong preference for Rust's type system to make statically knowable invalid states unrepresentable, with runtime checks for genuinely dynamic invariants. Avoid OOP-style object hierarchies. ECS is welcome as private implementation machinery.
- Pre-alpha research: aggressive refactoring is encouraged; do not create compatibility machinery, elaborate process, or speculative APIs. Keep code documented and runnable, run useful tests and report actual results, not just aspirations.
- Each increment should ideally help compress the model into a more intelligible set of principles. The long-term goal is to express the core USF on approximately one A4 page.

## Key philosophical/technical context

- A universe's definition holds virtually all domain-specific laws, content, kernels, classifiers, constraints, canonical overrides and fallbacks. The USF is a small, expressive general framework coordinating execution, shared state and representations, not an all-knowing physics engine.
- Reality is generated top-down **through simulation**, starting at the largest characteristic scale, with a single universe seed; reconstruction and deferred evolution may be statistical, not guaranteed globally deterministic. Persistence is about deviations from reconstructible reality; preserve established state and best-effort causal potential.
- Fields are typed shared state and causal communication, including nonspatial universe/scale-wide values, sampled arrays, compact evaluable models and hybrids. Unset is distinct from unloaded or denied. Read/write access, addressing and identity are distinct; a type alias over a payload and permissions does not uniquely identify a field. Prefer explicit field identity and static guarantees where useful.
- Domain kernels evolve state; classifiers derive and can establish stateful semantic information. Phenomena are materialized actors/representations of semantic state, including spatially or temporally distributed processes. Their hierarchy facilitates generation and reaggregation. The user has not resolved exactly how ownership, classifier authority, and lifecycle work.
- The USF coordinates coexistence of representations, not domain-specific reconciliation algorithms. Coarse and fine representations must not double-count the same contribution; finer representations may replace a subset of a coarse one, like stencilling out visible coarse terrain. Coverage refers to the source state represented, not its causal reach. Complementary contributions differ from duplicates. How to express such relationships, and combine heterogeneous payloads and geometries, is unresolved.
- Chunks belong to exactly one spatial scale and partition availability, not physical interactions. An invocation may span loaded chunks or subsets of them. Loaded ranges need padding for cross-scale alignment. Kernels cannot directly read unloaded state; they use available higher-scale models or projected influences, subject to declared access.
- Characteristic physical scale, logical LOD, chunk partitioning, and kernel computational geometry are distinct. Scale is multidimensional; observer zoom couples spatial/temporal scale as a baseline for gameplay, not necessarily every transformation. Simulated time is parameterized independently of host computational cadence. Appropriate domain models, not arbitrary naive force multiplication, must determine valid scaling.
- A kernel definition describes applicability; invocation context describes actual circumstances and granted capabilities. A reusable solver may run in many contexts. Local numerical geometry can differ from canonical reality: bounded ordinary arrays, local f32/f64 coordinates and existing solvers such as Avian/Rapier are desirable. Local approximations or specialized models are required when geometry or physical regimes invalidate a solver. A coordinate transformation alone cannot remove intrinsic curvature or turn a Newtonian solver relativistic.
- Keep addressing, topology and metric/geometry distinct. Portals, subspaces, non-Euclidean connectivity, relativity and branching time are long-term stress tests. Do not hardwire a universally Euclidean address or global physical clock; equally, do not implement these advanced features now or infer that any particular graph representation is sufficient. Topology can potentially evolve as domain state. Causal influence is finite by default with explicitly authored exceptions.
- Canonical constraints may impose truths without reconstructing a procedural explanation; every domain ultimately needs a canonical fallback for behaviour it cannot model. Physical anomalies as fallback may be part of gameplay. Computational safety and logical failure remain distinct.
- Bevy is a promising private implementation tool, not the public ontology. It can provide lifecycle, ECS Worlds and Schedules at different levels. A single global World versus multiple partitioned Worlds is undecided. The kernel execution context must not inherently equal an ECS World. Prefer no dependencies until needed and testable headless execution independent of rendering.

## Why the last pseudo-architecture was pruned

v0.0.3 accumulated plausible-looking nouns without connecting them to mechanisms. v0.0.4 deliberately removed speculative declarations from the active sketch, without rejecting their requirements.

Known problems to avoid reinstating:
- FieldDefinition generic type parameters alone do not identify physically distinct fields.
- KernelContext became a kitchen sink of potentially overlapping concepts.
- Separate space/time contexts may prematurely exclude richer coupled geometry.
- A generic homogeneous slice of Representation<T, Region> cannot necessarily reconcile structurally different multiscale representations.
- Manually maintained instance-level supersession lists may be the wrong abstraction for dynamic materialization.
- Earlier four-cell terrain example represented replacement at the same resolution, not true multiscale refinement.
- Most importantly: naming separate abstractions did not demonstrate how the universe actually advances.

## Continuous scenario and exact current stopping point

One universe; seed 42. S_MAX initializes scale-global generative context. Empty intermediate scales are simple scaffolding, eventually reaching S0 (human scale), where the definition materializes exactly one cube. Nothing is explicitly materialized below S0. The whole sequence should be driven through simulation, not separate world generation. Do not jump ahead to the cube or implement an entire world.

The first candidate execution path in v0.0.4 is:

```text
Create definition (register a named seed field and a Cosmogenesis kernel)
  -> create universe with seed 42
  -> start runtime
  -> invoke an eligible Cosmogenesis kernel at S_MAX
  -> read scale-global seed field (initially unset)
  -> establish its value as 42
  -> subsequent invocation leaves established state unchanged
  -> ?
```

The concrete names and call sites shown in the pseudo-architecture are proposals, not approved interfaces. There is no compiled implementation yet known to the previous chat session.

**The next unresolved question:** What makes the first invocation eligible? Does Universe::create establish the largest scale and its available field storage as minimal initial conditions, or is even the emergence of that initial context a simulation operation?

Start there. Inspect the repository; report the minimal setup required, propose a small real Rust implementation path for the first observable step, and let the user steer that decision before further development. If the user approves an implementation, ensure its actual path runs and its tests establish:
1. the initial field is available but unset;
2. the appropriate invocation establishes 42 at S_MAX;
3. a repeated invocation does not reset established state;
4. two distinct fields of identical payload type do not conflate;
5. the POC relies on publicly exposed USF concepts, not private ECS identities.

Do not confuse an authorization failure or unavailable field with an unset value. The field key, registration, scheduling and access implementation are all still open. Keep the first implementation bounded; explicitly identify any placeholder and avoid representing theoretical convergence as proven.

When ready, proceed to the next step only with the user's steering.
