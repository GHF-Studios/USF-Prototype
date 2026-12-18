use bevy_app::App;

use crate::{
    runtime::{build_app, KernelRegistry, UsfRuntime},
    FieldKey, FieldStore, Kernel, Scale,
};

/// Initial universe-wide generative input.
#[derive(Clone, Copy, Debug, Eq, PartialEq, bevy_ecs::prelude::Resource)]
pub struct UniverseSeed(pub u64);

/// Authored field registrations and domain kernels.
#[derive(Default)]
pub struct UniverseDefinition {
    fields: FieldStore,
    kernels: KernelRegistry,
}

impl UniverseDefinition {
    pub fn register_field<T: Send + Sync + 'static>(&mut self, key: FieldKey<T>, scale: Scale) {
        self.fields.register(key, scale);
    }

    pub fn register_kernel<K: Kernel>(&mut self, kernel: K) {
        self.kernels.kernels.push(Box::new(kernel));
    }
}

/// A universe is an ECS-backed execution state, not an ECS entity graph exposed publicly.
pub struct Universe {
    app: Option<App>,
}

impl Universe {
    pub fn create(definition: UniverseDefinition, seed: UniverseSeed) -> Self {
        Self {
            app: Some(build_app(seed, definition.fields, definition.kernels)),
        }
    }

    pub fn read_field<T: Clone + Send + Sync + 'static>(
        &self,
        key: FieldKey<T>,
        scale: Scale,
    ) -> Result<Option<T>, crate::FieldError> {
        self.app
            .as_ref()
            .expect("universe has not been moved")
            .world()
            .resource::<FieldStore>()
            .read(key, scale)
    }

    pub fn into_runtime(mut self) -> UsfRuntime {
        UsfRuntime::new(self.app.take().expect("universe has not been moved"))
    }
}
