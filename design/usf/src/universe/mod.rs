pub mod definition;
pub mod seed;

/// An evolving instance of authored reality.
pub struct Universe {
    definition: UniverseDefinition,
    seed: UniverseSeed,
    /* ? scale buckets and state */
}

impl Universe {
    /// Establishes the substrate and initial addressable context,
    /// without running domain-specific generation.
    pub fn create(definition: UniverseDefinition, seed: UniverseSeed) -> Self {
        /* ? */
    }

    /// One computational iteration, not one universal physical time interval.
    pub fn tick(&mut self) {
        // Conceptual work enumeration, not a serial scheduling requirement.
        // Finer generation requires established larger-scale context.
        for scale in /* ? admitted scales */ {
            self.definition.update_scale(/* ? context scoped to scale */);
        }

        // ? Publish accepted influences, including upward carries.
    }
}
