//! Bevy execution host and runtime interaction boundary for USF content.
//!
//! Stable USF IDs remain the content-facing identities. ECS entities and
//! resource access stay inside this backend adapter; applications interact
//! through `runtime_interface` rather than handling Bevy entities directly.

pub use bevy_app;
pub use bevy_ecs;

use bevy_app::{App, TaskPoolPlugin, Update};
use bevy_ecs::{
    prelude::*,
    schedule::{IntoScheduleConfigs, ScheduleLabel},
    system::ScheduleSystem,
};
use std::collections::HashSet;
use usf_core::{
    field::{FieldId, FieldInstance, FieldRead},
    phenomenon::Phenomenon,
};

mod field;
pub use field::{FieldIdentity, HostedField};

pub mod definition;
pub use definition::{
    ClassifierDefinition, DefinitionInventory, DefinitionProperty, FieldDefinition,
    FieldDefinitionKind, KernelDefinition, PhenomenonTypeDefinition, SemanticStateDefinition,
};

mod phenomena;
use phenomena::{collect_phenomena, install_phenomena, PhenomenonDomains};
pub use phenomena::{PhenomenonIdentity, PhenomenonState};

mod semantic_state;
pub use semantic_state::{HostedSemanticState, SemanticStateIdentity};

pub mod runtime_interface;

/// A host-local spatial scale label; traversal order is authored separately.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct SpatialScale(i32);

impl SpatialScale {
    pub const fn new(label: i32) -> Self {
        Self(label)
    }

    pub const fn label(&self) -> i32 {
        self.0
    }
}

/// Recorded run context. The host passes no seed policy into content.
pub struct UniverseSeed(pub u64);

/// Context for one step in the authored scale traversal.
#[derive(Resource)]
pub struct ScaleContext {
    pub scale: SpatialScale,
    pub coarser_scale: Option<SpatialScale>,
}

/// POC host traversal order, authored independently of scale values.
#[derive(Resource)]
struct SpatialScaleTraversal(Vec<SpatialScale>);

#[derive(ScheduleLabel, Clone, Debug, PartialEq, Eq, Hash)]
pub struct ScaleUpdate;

pub struct DefinitionContext<'a>(&'a mut App);

impl DefinitionContext<'_> {
    /// Access the underlying Bevy App while composing a Universe Definition.
    ///
    /// The typed installation helpers below are conveniences for common host
    /// data. POC content may use Bevy directly to add components, resources,
    /// systems, schedules, run conditions, messages, sub-apps, and other Bevy
    /// facilities that those helpers do not model.
    pub fn app_mut(&mut self) -> &mut App {
        self.0
    }

    /// Install a typed Phenomenon manifestation set at one spatial scale.
    ///
    /// The same state type may be installed at multiple scales. IDs are unique
    /// within each typed collection and scale; repeated IDs in other typed
    /// collections remain manifestations of the same logical Phenomenon.
    /// Bevy handles stay private; `PhenomenonId` remains logical identity.
    pub fn install_phenomena<T>(&mut self, scale: SpatialScale, values: Vec<Phenomenon<T>>)
    where
        T: Clone + Send + Sync + 'static,
    {
        let scales = &self
            .0
            .world()
            .get_resource::<SpatialScaleTraversal>()
            .expect("Set spatial-scale traversal before installing Phenomena");
        assert!(
            scales.0.contains(&scale),
            "Phenomenon scale {scale:?} is outside the configured spatial-scale traversal"
        );
        install_phenomena::<T>(self.0.world_mut(), scale, values);
    }

    /// Install one logical Field representation at an authored scale.
    ///
    /// A Field's stable ID may have a separate representation at each scale,
    /// but one ID/scale pair identifies one active representation in this host.
    pub fn install_field<R>(&mut self, scale: SpatialScale, instance: FieldInstance<R>)
    where
        R: FieldRead + Send + Sync + 'static,
    {
        let scales = &self
            .0
            .world()
            .get_resource::<SpatialScaleTraversal>()
            .expect("Set spatial-scale traversal before installing Fields");
        assert!(
            scales.0.contains(&scale),
            "Field scale {scale:?} is outside the configured spatial-scale traversal"
        );
        let field_id = instance.id().clone();
        assert!(
            !self.0.world().iter_entities().any(|entity| {
                entity
                    .get::<FieldIdentity>()
                    .is_some_and(|identity| identity.id == field_id && identity.scale == scale)
            }),
            "Field identity is already installed at this scale"
        );
        self.0.world_mut().spawn((
            FieldIdentity {
                id: field_id,
                scale,
            },
            HostedField { instance },
        ));
    }

    pub fn spatial_scales(&self) -> &[SpatialScale] {
        &self.0.world().resource::<SpatialScaleTraversal>().0
    }

    pub fn insert_resource<R: Resource>(&mut self, resource: R) {
        assert!(
            !self.0.world().contains_resource::<R>(),
            "Runtime resource already installed"
        );
        self.0.insert_resource(resource);
    }

    /// Add one explicitly composed Bevy system configuration to the host's
    /// scale-update schedule. Call once per Universe definition; combine and
    /// order participating systems in the supplied Bevy configuration.
    pub fn add_update_systems<M>(&mut self, systems: impl IntoScheduleConfigs<ScheduleSystem, M>) {
        assert!(
            !self
                .0
                .world()
                .contains_resource::<UpdateSystemsRegistered>(),
            "Universe update systems have already been registered"
        );
        self.0.insert_resource(UpdateSystemsRegistered);
        self.0.add_systems(ScaleUpdate, systems);
    }

    /// Declare POC scale values in the order the host visits them, from
    /// coarsest to finest. Scale values themselves do not determine order.
    pub fn set_spatial_scale_traversal(&mut self, scales: impl IntoIterator<Item = SpatialScale>) {
        assert!(
            !self.0.world().contains_resource::<SpatialScaleTraversal>(),
            "Spatial-scale traversal already declared"
        );
        let scales: Vec<_> = scales.into_iter().collect();
        let unique: HashSet<_> = scales.iter().copied().collect();
        assert!(
            !scales.is_empty(),
            "Spatial-scale traversal cannot be empty"
        );
        assert_eq!(unique.len(), scales.len(), "Spatial scales must be unique");
        self.0.insert_resource(SpatialScaleTraversal(scales));
    }
}

#[derive(Resource)]
struct UpdateSystemsRegistered;

/// A Bevy-backed execution runtime hosting one authored Universe Definition.
/// This is the ECS/App container, not the content's Universe Definition or
/// its Core `UniverseState` value.
pub struct BevyEcsRuntime {
    seed: UniverseSeed,
    app: App,
}

impl BevyEcsRuntime {
    pub fn create(definition: impl FnOnce(&mut DefinitionContext<'_>), seed: UniverseSeed) -> Self {
        let mut app = App::new();
        app.add_plugins(TaskPoolPlugin::default())
            .init_schedule(ScaleUpdate)
            .add_systems(Update, update_scales);
        definition(&mut DefinitionContext(&mut app));
        assert!(
            app.world().contains_resource::<SpatialScaleTraversal>(),
            "Scales not declared"
        );
        Self { seed, app }
    }

    pub fn seed(&self) -> u64 {
        self.seed.0
    }

    /// Access the Bevy App that hosts this Universe.
    pub fn app(&self) -> &App {
        &self.app
    }

    /// Mutate the Bevy App that hosts this Universe.
    ///
    /// This keeps the runtime host extensible through Bevy's own APIs. The
    /// workbench does not receive this handle; it uses the host observation
    /// and command contract instead.
    pub fn app_mut(&mut self) -> &mut App {
        &mut self.app
    }

    /// Returns spatial scales in the POC host's authored traversal order.
    pub fn spatial_scales(&self) -> &[SpatialScale] {
        &self.app.world().resource::<SpatialScaleTraversal>().0
    }

    pub fn field_instance<R>(&self, id: &FieldId, scale: SpatialScale) -> Option<&FieldInstance<R>>
    where
        R: FieldRead + Send + Sync + 'static,
    {
        self.app.world().iter_entities().find_map(|entity| {
            let identity = entity.get::<FieldIdentity>()?;
            (identity.id == *id && identity.scale == scale)
                .then(|| entity.get::<HostedField<R>>().map(|field| &field.instance))
                .flatten()
        })
    }

    /// Advances one host Update, traversing scales from coarsest to finest.
    pub fn update(&mut self) {
        self.app.update();
    }

    /// Execute a content-owned transition against the host's ECS world while
    /// keeping `App` ownership in the host and handles local to the closure.
    pub fn with_world_mut<Output>(&mut self, update: impl FnOnce(&mut World) -> Output) -> Output {
        update(self.app.world_mut())
    }

    pub fn phenomena<T>(&self, scale: SpatialScale) -> Option<Vec<Phenomenon<T>>>
    where
        T: Clone + Send + Sync + 'static,
    {
        self.app
            .world()
            .get_resource::<PhenomenonDomains<T>>()?
            .scales
            .contains(&scale)
            .then(|| collect_phenomena::<T>(self.app.world(), scale))
    }

    pub fn with_resource<R: Resource, Output>(&self, read: impl FnOnce(&R) -> Output) -> Output {
        read(self.app.world().resource::<R>())
    }
}

fn update_scales(world: &mut World) {
    let scales = world.resource::<SpatialScaleTraversal>().0.clone();

    for (index, scale) in scales.iter().copied().enumerate() {
        world.insert_resource(ScaleContext {
            scale,
            coarser_scale: index.checked_sub(1).map(|previous| scales[previous]),
        });
        world.run_schedule(ScaleUpdate);
    }
}
