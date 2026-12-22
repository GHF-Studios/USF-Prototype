//! Bevy execution host for backend-neutral USF contracts.
//!
//! Stable USF IDs remain the content-facing identities. ECS entities and
//! resource access stay inside this backend adapter; this crate has no
//! inspection API or composition-graph dependency.

use bevy_app::{App, TaskPoolPlugin, Update};
use bevy_ecs::{prelude::*, schedule::ScheduleLabel};
use std::collections::HashSet;
use usf_core::{
    field::{FieldId, FieldInstance, FieldRead},
    phenomenon::Phenomenon,
};

mod field;
pub use field::{Field, FieldKey};
use field::{FieldIdentity, HostedField};

mod phenomena;
use phenomena::{
    collect_phenomena, install_phenomena, publish_existing_phenomena, replace_phenomena,
    validate_existing_phenomena, PhenomenonDomains, PhenomenonIdentity, PhenomenonState,
};

mod semantic_state;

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

/// Bevy resource adapter for a typed Field representation.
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

/// POC host traversal order, authored independently of scale values.
#[derive(Resource)]
struct SpatialScaleTraversal(Vec<SpatialScale>);

#[derive(ScheduleLabel, Clone, Debug, PartialEq, Eq, Hash)]
struct ScaleUpdate;

pub struct DefinitionContext<'a>(&'a mut App);

impl DefinitionContext<'_> {
    fn assert_phenomenon_scale_installed<T: 'static>(&self, scale: SpatialScale) {
        assert!(
            self.0
                .world()
                .get_resource::<PhenomenonDomains<T>>()
                .is_some_and(|domains| domains.scales.contains(&scale)),
            "Phenomena are not installed at the requested scale"
        );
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

    /// Register evolution over a mutable slice of a cloned, ID-ordered candidate.
    /// Slice access permits state changes but not adding or removing Phenomena.
    /// `T::clone` must provide independent candidate state if the content
    /// relies on failure-atomic publication; Rust's `Clone` trait alone does
    /// not ensure this for shared interior-mutability values.
    pub fn add_phenomenon_system<T>(
        &mut self,
        scale: SpatialScale,
        mut run: impl FnMut(&mut [Phenomenon<T>]) + Send + Sync + 'static,
    ) where
        T: Clone + Send + Sync + 'static,
    {
        self.assert_phenomenon_scale_installed::<T>(scale);
        self.0.add_systems(
            ScaleUpdate,
            move |context: Res<ScaleContext>,
                  mut instances: Query<(Entity, &PhenomenonIdentity, &mut PhenomenonState<T>)>| {
                if context.scale != scale {
                    return;
                }
                let mut values: Vec<_> = instances
                    .iter_mut()
                    .filter(|(_, identity, _)| identity.scale == scale)
                    .map(|(_, identity, state)| Phenomenon::new(identity.id, state.value.clone()))
                    .collect();
                values.sort_by_key(Phenomenon::id);
                run(&mut values);
                publish_existing_phenomena(&mut instances, scale, values);
            },
        );
    }

    /// Register evolution over staged Phenomenon and integration-resource
    /// candidates. Both `T::clone` and `R::clone` must provide independent
    /// candidate state for failure-atomic publication; Rust's `Clone` trait
    /// alone does not ensure this for shared interior-mutability values.
    pub fn add_phenomenon_system_with_resource<T, R>(
        &mut self,
        scale: SpatialScale,
        mut run: impl FnMut(&mut [Phenomenon<T>], &mut R) + Send + Sync + 'static,
    ) where
        T: Clone + Send + Sync + 'static,
        R: Resource<Mutability = bevy_ecs::component::Mutable> + Clone,
    {
        self.assert_phenomenon_scale_installed::<T>(scale);
        assert!(
            self.0.world().contains_resource::<R>(),
            "Install the integration resource before registering evolution"
        );
        self.0.add_systems(
            ScaleUpdate,
            move |context: Res<ScaleContext>,
                  mut instances: Query<(Entity, &PhenomenonIdentity, &mut PhenomenonState<T>)>,
                  mut resource: ResMut<R>| {
                if context.scale == scale {
                    let mut values: Vec<_> = instances
                        .iter_mut()
                        .filter(|(_, identity, _)| identity.scale == scale)
                        .map(|(_, identity, state)| {
                            Phenomenon::new(identity.id, state.value.clone())
                        })
                        .collect();
                    values.sort_by_key(Phenomenon::id);
                    let mut resource_candidate = (*resource).clone();
                    run(&mut values, &mut resource_candidate);
                    validate_existing_phenomena(&instances, scale, &values);
                    publish_existing_phenomena(&mut instances, scale, values);
                    *resource = resource_candidate;
                }
            },
        );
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
        scales: impl IntoIterator<Item = SpatialScale>,
        mut run: impl FnMut(&ScaleContext, &mut Field<K>) + Send + Sync + 'static,
    ) where
        K: FieldKey + 'static,
        K::Address: Send + Sync,
        K::Value: Send + Sync,
    {
        let scales: HashSet<_> = scales.into_iter().collect();
        let traversal = &self
            .0
            .world()
            .get_resource::<SpatialScaleTraversal>()
            .expect("Set spatial-scale traversal before registering scale systems")
            .0;
        assert!(
            !scales.is_empty(),
            "Scale system applicability cannot be empty"
        );
        assert!(
            scales.iter().all(|scale| traversal.contains(scale)),
            "Scale system applicability must be within the configured traversal"
        );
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
            app.world().contains_resource::<SpatialScaleTraversal>(),
            "Scales not declared"
        );
        Self { seed, app }
    }

    pub fn seed(&self) -> u64 {
        self.seed.0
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

    /// Check whether an upsert can retain the host's one-representation rule.
    pub fn can_upsert_field_instance<R>(&self, id: &FieldId, scale: SpatialScale) -> bool
    where
        R: FieldRead + Send + Sync + 'static,
    {
        let existing = self.app.world().iter_entities().find_map(|entity| {
            entity
                .get::<FieldIdentity>()
                .is_some_and(|identity| identity.id == *id && identity.scale == scale)
                .then_some(entity.contains::<HostedField<R>>())
        });
        existing.unwrap_or_else(|| self.spatial_scales().contains(&scale))
    }

    /// Replace a hosted representation or install it when the Field has no
    /// participant at this scale yet.
    pub fn upsert_field_instance<R>(
        &mut self,
        scale: SpatialScale,
        instance: FieldInstance<R>,
    ) -> bool
    where
        R: FieldRead + Send + Sync + 'static,
    {
        let id = instance.id().clone();
        let existing = self.app.world().iter_entities().find_map(|entity| {
            entity
                .get::<FieldIdentity>()
                .is_some_and(|identity| identity.id == id && identity.scale == scale)
                .then_some((entity.id(), entity.contains::<HostedField<R>>()))
        });
        if let Some((entity, matching_representation)) = existing {
            if !matching_representation {
                return false;
            }
            self.app
                .world_mut()
                .entity_mut(entity)
                .insert(HostedField { instance });
            return true;
        }

        if !self.spatial_scales().contains(&scale) {
            return false;
        }
        self.app
            .world_mut()
            .spawn((FieldIdentity { id, scale }, HostedField { instance }));
        true
    }

    /// Advances one host Update, traversing scales from coarsest to finest.
    pub fn update(&mut self) {
        self.app.update();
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

    pub fn replace_phenomena<T>(&mut self, scale: SpatialScale, values: Vec<Phenomenon<T>>)
    where
        T: Clone + Send + Sync + 'static,
    {
        assert!(
            self.app
                .world()
                .get_resource::<PhenomenonDomains<T>>()
                .is_some_and(|domains| domains.scales.contains(&scale)),
            "Phenomena are not installed at this scale"
        );
        replace_phenomena::<T>(self.app.world_mut(), scale, values);
    }

    pub fn with_resource<R: Resource, Output>(&self, read: impl FnOnce(&R) -> Output) -> Output {
        read(self.app.world().resource::<R>())
    }

    pub fn with_resource_mut<R: Resource, Output>(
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
    let scales = world.resource::<SpatialScaleTraversal>().0.clone();

    for (index, scale) in scales.iter().copied().enumerate() {
        world.insert_resource(ScaleContext {
            scale,
            coarser_scale: index.checked_sub(1).map(|previous| scales[previous]),
        });
        world.run_schedule(ScaleUpdate);
    }
}
