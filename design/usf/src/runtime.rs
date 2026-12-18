/// Host execution machinery, distinct from the simulated universe.
pub struct UsfRuntime {
    /* ? */
}

impl UsfRuntime {
    pub fn new(universe: Universe) -> Self {
        /* ? */
    }

    pub fn run(self) {
        // ? Bevy drives Universe::tick and coordinates computational work.
        // No required mapping of spatial scales to ECS worlds or schedules.
    }
}
