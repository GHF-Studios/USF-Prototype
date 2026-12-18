# Universal Simulation Framework — evolving pseudo-architecture

Revision 0.0.4 (candidate, 18 December 2026)

This revision intentionally removes speculative declarations from the active sketch. Revision 0.0.3 remains available in the version history. The Living Research Map remains the theoretical inventory; this document follows one continuous execution scenario.

Only introduce code when the next operation requires it. `/* ? */` denotes a real unresolved mechanism, not a secretly solved implementation. The following is pseudo-Rust, not compilable or tested.

## Continuous scenario

A universe is created with seed 42. The first simulation invocation establishes scale-global data at S_MAX, then progressively finer context can be generated through simulation. Intermediate scales contain empty scaffolding. Eventually S0 contains one cube, with no explicit finer detail.

**Current stopping point:** the first successful field write at S_MAX. No automatic child generation, chunk creation, observer scheduling or cube materialization has yet been specified.

## Active module manifest

```text
usf/
  src/
    lib.rs
    runtime.rs
    universe.rs
    kernel.rs
usf-poc/
  src/
    main.rs
    cosmogenesis.rs
```

## usf-poc/src/main.rs

```rust
fn main() {
    let mut definition = UniverseDefinition { /* ? */ };

    // Register a named field, not just its payload type.
    definition.register_field(
        CosmologicalSeed,
        /* one u64 per scale; universe-wide read visibility;
           write access restricted to Cosmogenesis */
    );

    definition.register_kernel(
        Cosmogenesis,
        /* applicable at S_MAX for this first step */
    );

    let universe = Universe::create(definition, UniverseSeed(42));
    UsfRuntime::new(universe).run();
}
```

## usf/src/lib.rs

```rust
//! The USF coordinates simulation; domain-specific code supplies its meaning.
//! Bevy and ECS remain private implementation details.

pub mod runtime;
pub mod universe;
pub mod kernel;
```

## usf/src/universe.rs

```rust
/// Authored simulation rules and content, distinct from evolving state.
pub struct UniverseDefinition {
    /* ? */
}

/// Initial universe-wide seed; not a guarantee of exact replay.
pub struct UniverseSeed(pub u64);

pub struct Universe {
    /* ? */
}

impl Universe {
    /// Establish the definition, seed and conditions required to begin evolution.
    /// Finer-scale generation proceeds through simulation, not a separate
    /// world-generation pipeline.
    pub fn create(definition: UniverseDefinition, seed: UniverseSeed) -> Self {
        /* ? */
    }

    /// One computational iteration, not one universal physical time interval.
    pub fn tick(&mut self) {
        // First scenario: choose an eligible invocation at S_MAX.
        let (kernel, context) = /* ? */;
        kernel.run(context);
        // How writes become visible and how eligible work is selected: ?
    }
}
```

## usf/src/runtime.rs

```rust
/// Host execution machinery, distinct from the simulated universe.
pub struct UsfRuntime {
    /* ? */
}

impl UsfRuntime {
    pub fn new(universe: Universe) -> Self {
        /* ? */
    }

    pub fn run(self) {
        // Private Bevy lifecycle/scheduling.
        // Invoke Universe::tick through the host's scheduling machinery.
        /* ? */
    }
}
```

## usf/src/kernel.rs

```rust
/// The capabilities granted to one invocation.
/// Do not assume one ECS World, chunk or coordinate frame per kernel.
pub struct KernelContext {
    /* ? */
}
```

The methods used below are candidate call sites, not a completed field API. In particular, how the context is built, how the kernel identity is authenticated, and the lifetime and access of the context are open.

## usf-poc/src/cosmogenesis.rs

```rust
/// Distinct identity for the POC's scale-global seed field.
/// The unit struct is a candidate key, not the field's storage.
struct CosmologicalSeed;

struct Cosmogenesis;

impl Cosmogenesis {
    /// Establish generative context at the largest scale.
    /// For this first invocation only, the runtime grants the correct scale
    /// context and declared field access. Cross-scale generation is next.
    fn run(&self, mut ctx: KernelContext) {
        let scale = ctx.scale();

        // Repeated invocations must not reset established state.
        if ctx.read(CosmologicalSeed, scale).is_none() {
            let seed = ctx.universe_seed().0;
            ctx.write(CosmologicalSeed, scale, seed);
        }
    }
}
```

The toy rule copies the universe seed unchanged. That is a deliberate minimal content decision, not a model of cosmology.

The read is assumed to be authorized and to address available scale-global storage. None means unset, not unavailable or access denied. How that distinction is enforced remains open.

## First observable acceptance criteria

1. After creating the universe with seed 42, its initial scale-global seed field is available but unset.
2. An eligible S_MAX cosmogenesis invocation establishes the value 42.
3. Repeating that invocation does not change established state.
4. No player, chunk detail, Euclidean coordinates or Bevy entity is required by the public call sites.
5. The same field payload type could be used by a different named field without conflating them.

These are proposed observations, not executed tests.

## Parked, not abandoned

- Typed field definitions and access-policy machinery; keep the requirements, revisit the generic type structure.
- Full KernelContext member list, applicability and resource budgets.
- Scale, chunk, hierarchy, topology and geometry declarations.
- Representation subject/coverage/precedence and reconciliation; the previous terrain example did not demonstrate differing resolutions.
- Separate spatial/temporal contexts; revisit the coupling rather than commit to the earlier split.
- All downstream semantic state, phenomena, canonical constraints, persistence, causal propagation, and exotic spacetime research.

The research map and earlier architecture revision retain the underlying ideas. No decision to remove these capabilities has been made.

## Next question

What makes the very first S_MAX kernel invocation eligible? Does Universe::create establish the largest scale and its available field storage, or is even the emergence of that initial context a simulation operation?

Resolve that before expanding the code into child-scale generation.
