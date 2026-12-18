//! ACTIVE DESIGN SKETCH — intentionally not compilable.
//!
//! Read top to bottom: authored reality -> creation -> execution -> observation.
//! `?` denotes an unresolved mechanism, not a request to implement one.
//! Names describe semantic operations, not a finalized public Rust API.

// -----------------------------------------------------------------------------
// POC: the laws and initial intent of this particular reality.
// -----------------------------------------------------------------------------

fn definition() -> UniverseDefinition {
    UniverseDefinition {
        // A named field. Its identity is independent of its value type.
        fields: [
            CosmologicalSeed: u64 {
                address: Scale,
                read: any_scale,       // Only where available.
                write: Cosmogenesis,
            },
        ],
        kernels: [
            Cosmogenesis {
                applicable_at: Scale::MAX,
                behavior: cosmogenesis,
            },
        ],
    }
}

/// A toy law, not a cosmological model.
/// Only an invocation authorized to write this field may establish its value.
fn cosmogenesis(ctx: KernelContext) {
    let scale = ctx.scale();

    // Failure (unavailable or denied) is not an unset value.
    if ctx.read(CosmologicalSeed, scale)? == None {
        ctx.write(CosmologicalSeed, scale, ctx.universe_seed())?;
    }
}

// -----------------------------------------------------------------------------
// USF: the general mechanism needed to execute the authored law.
// -----------------------------------------------------------------------------

fn create(definition: UniverseDefinition, seed: u64) -> Universe {
    // Preserve the definition and initial generative input.
    // ?
    // Where and how is the initial scale context made available?
    // No pre-generated cube, no assumption of a spatial chunk at MAX.
}

fn advance(universe: &mut Universe) {
    // Determine eligible work from the definition and available state.
    let invocation = ?;

    // Grant precisely the invocation's declared, available access.
    let context = ?;

    invocation.run(context);

    // Make resulting state available according to an explicit policy.
    // ?  (No global physical time or particular ECS layout implied.)
}

// -----------------------------------------------------------------------------
// Continuous scenario: observable behavior, NOT implementation or unit tests.
// -----------------------------------------------------------------------------

fn scenario() {
    let mut universe = create(definition(), 42);

    // POC proposal: the root field address is initially available but unset.
    expect_observation(&universe, CosmologicalSeed, Scale::MAX, Ok(None));

    advance(&mut universe);
    expect_observation(&universe, CosmologicalSeed, Scale::MAX, Ok(Some(42)));

    advance(&mut universe);
    expect_observation(&universe, CosmologicalSeed, Scale::MAX, Ok(Some(42)));

    // The next operation is blocked on the initial eligibility question.
    // Eventually: finer context -> empty intermediate scales -> one cube at MID.
}
