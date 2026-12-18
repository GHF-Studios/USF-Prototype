pub mod definition;
pub mod seed;

/// An evolving instance of authored reality.
pub struct Universe {
    /* ? */
}

impl Universe {
    /// Establishes the definition, seed and initial addressable context.
    /// Proposed: no domain-specific physical generation takes place here.
    pub fn create(
        definition: UniverseDefinition,
        seed: UniverseSeed,
    ) -> Self {
        /* ? */
    }

    /// One computational iteration, not one universal physical time interval.
    pub fn tick(&mut self) {
        // ? From the definition and current state, determine eligible work.
        // ? Invoke that work with the appropriate field access and context.
        // ? Make its accepted results available to subsequent work.
        //
        // No scheduling, visibility or conflict policy is implied yet.
    }
}
