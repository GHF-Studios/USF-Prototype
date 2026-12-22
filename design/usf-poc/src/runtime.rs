use bevy_app::{App, TaskPoolPlugin, Update};
use bevy_ecs::{prelude::*, schedule::ScheduleLabel};
use std::ops::RangeInclusive;
use usf::phenomenon::Phenomenon;

mod field;
pub use field::{Field, FieldKey};

mod phenomena;
use phenomena::{
    PhenomenonDomain, PhenomenonInstance, collect_phenomena, install_phenomena,
    publish_existing_phenomena, replace_phenomena, validate_existing_phenomena,
};

/// A POC field address and traversal index; scale policy belongs to this runtime.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct SpatialScale(i32);

impl SpatialScale {
    pub const fn new(index: i32) -> Self {
        Self(index)
    }

    pub const fn index(&self) -> i32 {
        self.0
    }
}

/// Recorded run context. The POC does not use this seed to generate state.
pub struct UniverseSeed(pub u64);

/// Bevy adapter for a core field. Thread-safety requirements apply only here.
#[derive(Resource)]
pub struct FieldResource<K: FieldKey + 'static>(pub Field<K>)
where
    K::Address: Send + Sync,
    K::Value: Send + Sync;

#[derive(Resource)]
pub struct ScaleContext {
    pub scale: SpatialScale,
    pub coarser_scale: Option<SpatialScale>,
}

#[derive(Resource)]
struct SpatialScaleRange(RangeInclusive<SpatialScale>);

#[derive(ScheduleLabel, Clone, Debug, PartialEq, Eq, Hash)]
struct ScaleUpdate;

pub struct DefinitionContext<'a>(&'a mut App);

impl DefinitionContext<'_> {
    /// Install one typed content domain at its selected spatial scale.
    ///
    /// IDs must be unique within this content state type. The host keeps
    /// Bevy entity handles private and exposes `PhenomenonId` as logical
    /// identity.
    pub fn install_phenomena<T>(&mut self, scale: SpatialScale, values: Vec<Phenomenon<T>>)
    where
        T: Clone + Send + Sync + 'static,
    {
        let scales = &self
            .0
            .world()
            .get_resource::<SpatialScaleRange>()
            .expect("Set spatial-scale traversal before installing Phenomena")
            .0;
        assert!(
            scales.contains(&scale),
            "Phenomenon scale {scale:?} is outside the configured spatial-scale traversal"
        );
        assert!(
            !self.0.world().contains_resource::<PhenomenonDomain<T>>(),
            "Phenomena already installed"
        );
        install_phenomena::<T>(self.0.world_mut(), scale, values);
    }

    pub(crate) fn insert_resource<R: Resource>(&mut self, resource: R) {
        assert!(
            !self.0.world().contains_resource::<R>(),
            "POC resource already installed"
        );
        self.0.insert_resource(resource);
    }

    /// Register evolution over a mutable slice of a cloned, ID-ordered candidate.
    /// Slice access permits state changes but not adding or removing Phenomena.
    /// `T::clone` must provide independent candidate state if the content
    /// relies on failure-atomic publication; Rust's `Clone` trait alone does
    /// not ensure this for shared interior-mutability values.
    pub fn add_phenomenon_system<T>(
        &mut self,
        mut run: impl FnMut(&mut [Phenomenon<T>]) + Send + Sync + 'static,
    ) where
        T: Clone + Send + Sync + 'static,
    {
        assert!(
            self.0.world().contains_resource::<PhenomenonDomain<T>>(),
            "Install Phenomena before registering evolution"
        );
        self.0.add_systems(
            ScaleUpdate,
            move |context: Res<ScaleContext>,
                  domain: Res<PhenomenonDomain<T>>,
                  mut instances: Query<(Entity, &mut PhenomenonInstance<T>)>| {
                if context.scale != domain.scale {
                    return;
                }
                let mut values: Vec<_> = instances
                    .iter_mut()
                    .map(|(_, instance)| instance.value.clone())
                    .collect();
                values.sort_by_key(Phenomenon::id);
                run(&mut values);
                publish_existing_phenomena(&mut instances, values);
            },
        );
    }

    /// Register evolution over staged Phenomenon and integration-resource
    /// candidates. Both `T::clone` and `R::clone` must provide independent
    /// candidate state for failure-atomic publication; Rust's `Clone` trait
    /// alone does not ensure this for shared interior-mutability values.
    pub(crate) fn add_phenomenon_system_with_resource<T, R>(
        &mut self,
        mut run: impl FnMut(&mut [Phenomenon<T>], &mut R) + Send + Sync + 'static,
    ) where
        T: Clone + Send + Sync + 'static,
        R: Resource<Mutability = bevy_ecs::component::Mutable> + Clone,
    {
        assert!(
            self.0.world().contains_resource::<PhenomenonDomain<T>>(),
            "Install Phenomena before registering evolution"
        );
        assert!(
            self.0.world().contains_resource::<R>(),
            "Install the integration resource before registering evolution"
        );
        self.0.add_systems(
            ScaleUpdate,
            move |context: Res<ScaleContext>,
                  domain: Res<PhenomenonDomain<T>>,
                  mut instances: Query<(Entity, &mut PhenomenonInstance<T>)>,
                  mut resource: ResMut<R>| {
                if context.scale == domain.scale {
                    let mut values: Vec<_> = instances
                        .iter_mut()
                        .map(|(_, instance)| instance.value.clone())
                        .collect();
                    values.sort_by_key(Phenomenon::id);
                    let mut resource_candidate = (*resource).clone();
                    run(&mut values, &mut resource_candidate);
                    validate_existing_phenomena(&instances, &values);
                    publish_existing_phenomena(&mut instances, values);
                    *resource = resource_candidate;
                }
            },
        );
    }

    pub fn set_spatial_scales(&mut self, scales: RangeInclusive<SpatialScale>) {
        assert!(
            !self.0.world().contains_resource::<SpatialScaleRange>(),
            "Spatial-scale traversal already declared"
        );
        self.0.insert_resource(SpatialScaleRange(scales));
    }

    pub fn add_field<K>(&mut self, field: Field<K>)
    where
        K: FieldKey + 'static,
        K::Address: Send + Sync,
        K::Value: Send + Sync,
    {
        assert!(
            !self.0.world().contains_resource::<FieldResource<K>>(),
            "Field already declared"
        );
        self.0.insert_resource(FieldResource(field));
    }

    pub fn add_scale_system<K>(
        &mut self,
        scales: RangeInclusive<SpatialScale>,
        mut run: impl FnMut(&ScaleContext, &mut Field<K>) + Send + Sync + 'static,
    ) where
        K: FieldKey + 'static,
        K::Address: Send + Sync,
        K::Value: Send + Sync,
    {
        self.0.add_systems(
            ScaleUpdate,
            move |ctx: Res<ScaleContext>, mut field: ResMut<FieldResource<K>>| {
                if scales.contains(&ctx.scale) {
                    run(&ctx, &mut field.0);
                }
            },
        );
    }
}

pub struct Universe {
    seed: UniverseSeed,
    app: App,
}

impl Universe {
    pub fn create(definition: impl FnOnce(&mut DefinitionContext<'_>), seed: UniverseSeed) -> Self {
        let mut app = App::new();
        app.add_plugins(TaskPoolPlugin::default())
            .init_schedule(ScaleUpdate)
            .add_systems(Update, update_scales);
        definition(&mut DefinitionContext(&mut app));
        assert!(
            app.world().contains_resource::<SpatialScaleRange>(),
            "Scales not declared"
        );
        Self { seed, app }
    }

    pub fn seed(&self) -> u64 {
        self.seed.0
    }

    /// Returns the spatial-scale indices declared by this POC definition.
    pub fn spatial_scale_indices(&self) -> RangeInclusive<i32> {
        let scales = &self.app.world().resource::<SpatialScaleRange>().0;
        scales.start().index()..=scales.end().index()
    }

    /// Advances one host Update, traversing scales from coarsest to finest.
    pub fn update(&mut self) {
        self.app.update();
    }

    pub fn phenomena<T>(&self, scale: SpatialScale) -> Option<Vec<Phenomenon<T>>>
    where
        T: Clone + Send + Sync + 'static,
    {
        let domain = self.app.world().get_resource::<PhenomenonDomain<T>>()?;
        (scale == domain.scale).then(|| collect_phenomena::<T>(self.app.world()))
    }

    pub(crate) fn replace_phenomena<T>(&mut self, values: Vec<Phenomenon<T>>)
    where
        T: Clone + Send + Sync + 'static,
    {
        assert!(
            self.app.world().contains_resource::<PhenomenonDomain<T>>(),
            "Phenomena are not installed"
        );
        replace_phenomena::<T>(self.app.world_mut(), values);
    }

    pub(crate) fn with_resource<R: Resource, Output>(
        &self,
        read: impl FnOnce(&R) -> Output,
    ) -> Output {
        read(self.app.world().resource::<R>())
    }

    pub(crate) fn with_resource_mut<R: Resource, Output>(
        &mut self,
        update: impl FnOnce(&mut R) -> Output,
    ) -> Output
    where
        R: Resource<Mutability = bevy_ecs::component::Mutable>,
    {
        let mut resource = self.app.world_mut().resource_mut::<R>();
        update(&mut resource)
    }

    pub fn field<K>(&self) -> &Field<K>
    where
        K: FieldKey + 'static,
        K::Address: Send + Sync,
        K::Value: Send + Sync,
    {
        &self.app.world().resource::<FieldResource<K>>().0
    }

    pub fn field_mut<K>(&mut self) -> &mut Field<K>
    where
        K: FieldKey + 'static,
        K::Address: Send + Sync,
        K::Value: Send + Sync,
    {
        &mut self
            .app
            .world_mut()
            .resource_mut::<FieldResource<K>>()
            .into_inner()
            .0
    }
}

fn update_scales(world: &mut World) {
    let scales = &world.resource::<SpatialScaleRange>().0;
    let min = scales.start().index();
    let max = scales.end().index();

    for index in (min..=max).rev() {
        world.insert_resource(ScaleContext {
            scale: SpatialScale::new(index),
            coarser_scale: (index < max).then(|| SpatialScale::new(index + 1)),
        });
        world.run_schedule(ScaleUpdate);
    }
}
