use std::ops::RangeInclusive;
use crate::scale::SpatialScale;

pub struct UniverseSeed(pub u64);

pub struct KernelDomain {
    pub spatial_scale: RangeInclusive<SpatialScale>,
}

pub struct KernelContext<'a, S> {
    pub scale: SpatialScale,
    pub parent_scale: Option<SpatialScale>,
    pub state: &'a mut S,
}

pub struct System<S> {
    pub domain: KernelDomain,
    pub run: fn(&mut KernelContext<'_, S>),
}

pub struct UniverseDefinition<S> {
    pub scales: RangeInclusive<SpatialScale>,
    pub update: Vec<System<S>>,
}

pub struct Universe<S> {
    definition: UniverseDefinition<S>,
    seed: UniverseSeed,
    pub state: S,
}

impl<S: Default> Universe<S> {
    pub fn create(definition: UniverseDefinition<S>, seed: UniverseSeed) -> Self {
        Self { definition, seed, state: S::default() }
    }
}

pub struct UsfRuntime<S> {
    universe: Universe<S>,
}

impl<S> UsfRuntime<S> {
    pub fn new(universe: Universe<S>) -> Self {
        Self { universe }
    }

    /// One finite, provisional headless Update pass.
    pub fn run(mut self) -> Universe<S> {
        let universe = &mut self.universe;
        let min = universe.definition.scales.start().index();
        let max = universe.definition.scales.end().index();

        for index in (min..=max).rev() {
            let scale = SpatialScale::new(index);
            let parent_scale = (index < max).then(|| SpatialScale::new(index + 1));

            for system in &universe.definition.update {
                if system.domain.spatial_scale.contains(&scale) {
                    (system.run)(&mut KernelContext {
                        scale,
                        parent_scale,
                        state: &mut universe.state,
                    });
                }
            }
        }

        self.universe
    }
}

impl<S> Universe<S> {
    pub fn seed(&self) -> u64 {
        self.seed.0
    }
}
