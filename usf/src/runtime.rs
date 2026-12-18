use bevy_app::{App, Update};
use bevy_ecs::prelude::{Res, ResMut, Resource};

use crate::{kernel::KernelContext, FieldStore, Kernel, Scale, UniverseSeed};

#[derive(Resource, Default)]
pub(crate) struct KernelRegistry {
    pub(crate) kernels: Vec<Box<dyn Kernel>>,
}

fn run_kernels(
    mut fields: ResMut<'_, FieldStore>,
    seed: Res<'_, UniverseSeed>,
    registry: Res<'_, KernelRegistry>,
) {
    for kernel in &registry.kernels {
        let mut context = KernelContext::new(Scale::SMax, *seed, &mut fields);
        kernel.run(&mut context);
    }
}

/// Host execution machinery. One update is one computational iteration.
pub struct UsfRuntime {
    app: App,
}

impl UsfRuntime {
    pub(crate) fn new(app: App) -> Self {
        Self { app }
    }

    /// Execute one scheduled update without defining a universal time interval.
    pub fn update(&mut self) {
        self.app.update();
    }

    pub fn read_field<T: Clone + Send + Sync + 'static>(
        &self,
        key: crate::FieldKey<T>,
        scale: Scale,
    ) -> Result<Option<T>, crate::FieldError> {
        self.app.world().resource::<FieldStore>().read(key, scale)
    }
}

pub(crate) fn build_app(seed: UniverseSeed, fields: FieldStore, kernels: KernelRegistry) -> App {
    let mut app = App::new();
    app.insert_resource(seed)
        .insert_resource(fields)
        .insert_resource(kernels)
        .add_systems(Update, run_kernels);
    app
}
