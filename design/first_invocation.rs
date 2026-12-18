//! ACTIVE DESIGN SKETCH — not compilable Rust.
//!
//! One scenario, from creation through the first finer-scale context.
//! `?` denotes an unresolved mechanism, not a secretly implemented one.
//! Everything here is a candidate unless explicitly established in the research map.

// ---- Authored reality (POC, not USF) ----------------------------------------

fn definition() -> UniverseDefinition {
    UniverseDefinition {
        initial_context: Scale::MAX, // POC demand, independent of observers.
        // Scale-global, *not* spatial. Identity is independent of payload type.
        fields: [
            CosmologicalSeed: u64 {
                address: Scale,
                read: any_available_scale,
                write: Cosmogenesis @ invocation.scale,
            },
        ],
        kernels: [
            Cosmogenesis {
                applicable_at: any_scale,
                // A prerequisite of this particular toy model, not of all kernels.
                when: scale == Scale::MAX
                    || established(CosmologicalSeed, coarser(scale)),
                behavior: cosmogenesis,
            },
        ],
    }
}

/// One toy law, reused across scales. It is not a physical cosmological model.
/// Only this model cares that its generative input comes from a coarser scale.
fn cosmogenesis(ctx: KernelContext) {
    let scale = ctx.scale();

    // An unavailable or forbidden read must not be interpreted as None.
    if ctx.read(CosmologicalSeed, scale)? != None {
        return; // Do not regenerate established state.
    }

    let seed = if scale == Scale::MAX {
        ctx.universe_seed()
    } else {
        let parent = coarser(scale);
        let parent_seed = ctx.read(CosmologicalSeed, parent)?.established()?;
        parent_seed.wrapping_add(1) // Deliberately transparent POC rule.
    };

    ctx.write(CosmologicalSeed, scale, seed)?;
}

// ---- Framework: coordinate execution without knowing cosmology --------------

fn create(definition: UniverseDefinition, seed: u64) -> Universe {
    // Candidate: make the declared initial context available/requested, with field
    // addresses available but no domain-generated values. No observer or spatial chunk.
    // ?
}

fn advance(universe: &mut Universe) {
    // Determine requested work. For a finer-scale request, include the coarser
    // context needed to reach it. Demand policy remains open.
    let requested = ?;

    // Identify an eligible invocation using authored prerequisites, current
    // availability and the selected work; never hardcode Cosmogenesis here.
    let invocation = ?;

    // Prepare the selected execution context, including its available field
    // addresses and access grants. Preparing storage does not generate values.
    let context = ?;

    invocation.run(context);

    // Publish successful writes according to an explicit policy.
    // ?  (No global physical time, ECS layout or invocation count implied.)
}

// ---- Continuous scenario: proposed observable checkpoints -----------------

fn scenario() {
    let mut universe = create(definition(), 42);
    let root = Scale::MAX;
    let next = finer(root); // Adjacent scale; numeric ratio is not assumed here.

    expect_observation(&universe, CosmologicalSeed, root, Ok(None));
    expect_observation(&universe, CosmologicalSeed, next, Err(Unavailable));

    // Advance until the observation holds, or report a bounded experiment failure.
    // Host cadence and exact invocation count are unspecified.
    advance_until(&mut universe, established(CosmologicalSeed, root));
    expect_observation(&universe, CosmologicalSeed, root, Ok(Some(42)));

    // Demand the next scale without making it exist merely by reading it.
    request_context(&mut universe, next);
    advance_until(&mut universe, established(CosmologicalSeed, next));

    expect_observation(&universe, CosmologicalSeed, root, Ok(Some(42)));
    expect_observation(&universe, CosmologicalSeed, next, Ok(Some(43)));

    // A repeat invocation must preserve established values; a denied access
    // must not change either field. These are acceptance claims, not tests.
    // Next: repeat the same mechanism toward MID, then materialize one cube.
}
