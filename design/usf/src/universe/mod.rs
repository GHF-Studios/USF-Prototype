pub mod definition;
pub mod seed;

pub struct Universe {
    definition: UniverseDefinition,
    seed: UniverseSeed,
    /* ? scale buckets and state */
}

impl Universe {
    pub fn create(definition: UniverseDefinition, seed: UniverseSeed) -> Self {
        /* ? */
    }
}
