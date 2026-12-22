use bevy_app::{App, TaskPoolPlugin, Update};
use bevy_ecs::{prelude::*, schedule::ScheduleLabel};
use std::ops::RangeInclusive;
use usf::{
    field::{Field, FieldKey},
    phenomenon::Phenomenon,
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

/// Live POC Phenomenon state; this collection is not a Field.
#[derive(Resource)]
struct PhenomenonState<T> {
    scale: SpatialScale,
    values: Vec<T>,
}

pub struct DefinitionContext<'a>(&'a mut App);

impl DefinitionContext<'_> {
    pub(crate) fn install_phenomena<T>(&mut self, scale: SpatialScale, values: Vec<T>)
    where
        T: Phenomenon + Send + Sync + 'static,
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
            !self.0.world().contains_resource::<PhenomenonState<T>>(),
            "Phenomena already installed"
        );
        self.0.insert_resource(PhenomenonState { scale, values });
    }

    pub(crate) fn insert_resource<R: Resource>(&mut self, resource: R) {
        assert!(
            !self.0.world().contains_resource::<R>(),
            "POC resource already installed"
        );
        self.0.insert_resource(resource);
    }

    #[cfg(test)]
    pub(crate) fn add_phenomenon_system<T>(
        &mut self,
        mut run: impl FnMut(&mut Vec<T>) + Send + Sync + 'static,
    ) where
        T: Phenomenon + Send + Sync + 'static,
    {
        assert!(
            self.0.world().contains_resource::<PhenomenonState<T>>(),
            "Install Phenomena before registering evolution"
        );
        self.0.add_systems(
            ScaleUpdate,
            move |context: Res<ScaleContext>, mut state: ResMut<PhenomenonState<T>>| {
                if context.scale == state.scale {
                    run(&mut state.values);
                }
            },
        );
    }

    pub(crate) fn add_phenomenon_system_with_resource<T, R>(
        &mut self,
        mut run: impl FnMut(&mut Vec<T>, &mut R) + Send + Sync + 'static,
    ) where
        T: Phenomenon + Send + Sync + 'static,
        R: Resource<Mutability = bevy_ecs::component::Mutable>,
    {
        assert!(
            self.0.world().contains_resource::<PhenomenonState<T>>(),
            "Install Phenomena before registering evolution"
        );
        assert!(
            self.0.world().contains_resource::<R>(),
            "Install the integration resource before registering evolution"
        );
        self.0.add_systems(
            ScaleUpdate,
            move |context: Res<ScaleContext>,
                  mut state: ResMut<PhenomenonState<T>>,
                  mut resource: ResMut<R>| {
                if context.scale == state.scale {
                    run(&mut state.values, &mut *resource);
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

    pub fn phenomena<T>(&self, scale: SpatialScale) -> Option<&[T]>
    where
        T: Phenomenon + Send + Sync + 'static,
    {
        let state = self.app.world().get_resource::<PhenomenonState<T>>()?;
        (scale == state.scale).then_some(state.values.as_slice())
    }

    pub(crate) fn replace_phenomena<T>(&mut self, values: Vec<T>)
    where
        T: Phenomenon + Send + Sync + 'static,
    {
        self.app
            .world_mut()
            .resource_mut::<PhenomenonState<T>>()
            .values = values;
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

#[cfg(test)]
mod tests {
    use super::{SpatialScale, Universe, UniverseSeed};
    use crate::{
        gravity::Vec3,
        phenomena::{PhenomenonId, PointMass},
    };
    use usf::field::{Field, FieldKey};
    use usf::phenomenon::Phenomenon;

    #[derive(Debug, PartialEq)]
    struct MarkerPhenomenon {
        id: PhenomenonId,
        updates: u32,
    }

    impl Phenomenon for MarkerPhenomenon {
        fn id(&self) -> PhenomenonId {
            self.id
        }
    }

    struct Visits;

    impl FieldKey for Visits {
        type Address = u8;
        type Value = Vec<(i32, Option<i32>)>;
    }

    #[test]
    fn host_update_visits_scales_in_reverse_with_the_next_coarser_scale() {
        let mut universe = Universe::create(
            |definition| {
                let scales = SpatialScale::new(2)..=SpatialScale::new(4);
                definition.set_spatial_scales(scales.clone());
                let mut visits = Field::<Visits>::default();
                visits.write(0, Vec::new());
                definition.add_field(visits);
                definition.add_scale_system::<Visits>(scales, |context, visits| {
                    let mut recorded = visits.read(&0).unwrap().clone();
                    recorded.push((
                        context.scale.index(),
                        context.coarser_scale.map(|scale| scale.index()),
                    ));
                    visits.write(0, recorded);
                });
            },
            UniverseSeed(123),
        );

        universe.update();

        assert_eq!(
            universe.field::<Visits>().read(&0).unwrap(),
            &[(4, None), (3, Some(4)), (2, Some(3))]
        );
        assert_eq!(universe.spatial_scale_indices(), 2..=4);
        assert_eq!(universe.seed(), 123);
    }

    // The marker itself need not be thread-safe: only the stored address and value do.
    struct Counts(std::marker::PhantomData<std::rc::Rc<()>>);

    impl FieldKey for Counts {
        type Address = SpatialScale;
        type Value = f64;
    }

    #[test]
    fn each_host_update_runs_registered_systems_once_at_only_their_selected_scales() {
        let mut universe = Universe::create(
            |definition| {
                definition.set_spatial_scales(SpatialScale::new(0)..=SpatialScale::new(35));
                definition.add_field(Field::<Counts>::default());
                for index in [0, 35] {
                    let scale = SpatialScale::new(index);
                    definition.add_scale_system::<Counts>(scale..=scale, |context, counts| {
                        let next = counts.read(&context.scale).copied().unwrap_or(0.0) + 1.0;
                        counts.write(context.scale, next);
                    });
                }
            },
            UniverseSeed(42),
        );

        universe.update();
        assert_eq!(
            universe.field::<Counts>().read(&SpatialScale::new(0)),
            Some(&1.0)
        );
        assert_eq!(
            universe.field::<Counts>().read(&SpatialScale::new(35)),
            Some(&1.0)
        );
        assert_eq!(universe.field::<Counts>().read(&SpatialScale::new(1)), None);
        assert_eq!(
            universe.field::<Counts>().read(&SpatialScale::new(34)),
            None
        );

        universe
            .field_mut::<Counts>()
            .write(SpatialScale::new(0), 10.0);
        universe.update();
        assert_eq!(
            universe.field::<Counts>().read(&SpatialScale::new(0)),
            Some(&11.0)
        );
        assert_eq!(
            universe.field::<Counts>().read(&SpatialScale::new(35)),
            Some(&2.0)
        );
        assert_eq!(universe.spatial_scale_indices(), 0..=35);
    }

    #[test]
    fn typed_phenomenon_state_and_evolution_use_the_content_selected_scale() {
        let selected = SpatialScale::new(2);
        let other_scale = SpatialScale::new(1);
        let mut universe = Universe::create(
            |definition| {
                definition.set_spatial_scales(SpatialScale::new(0)..=SpatialScale::new(3));
                definition.install_phenomena(
                    other_scale,
                    vec![MarkerPhenomenon {
                        id: PhenomenonId::new(8),
                        updates: 0,
                    }],
                );
                definition.add_phenomenon_system::<MarkerPhenomenon>(|values| {
                    values[0].updates += 1;
                });
                definition.install_phenomena(
                    selected,
                    vec![PointMass {
                        phenomenon: PhenomenonId::new(7),
                        mass: 1.0,
                        position: Vec3([0.0; 3]),
                        velocity: Vec3([0.0; 3]),
                    }],
                );
                definition.add_phenomenon_system::<PointMass>(|masses| {
                    masses[0].velocity.0[1] += 1.0;
                });
            },
            UniverseSeed(0),
        );

        assert_eq!(universe.phenomena::<PointMass>(SpatialScale::new(1)), None);
        assert_eq!(
            universe.phenomena::<MarkerPhenomenon>(other_scale).unwrap()[0].updates,
            0
        );
        assert_eq!(
            universe.phenomena::<PointMass>(selected).unwrap()[0].velocity,
            Vec3([0.0; 3])
        );
        universe.update();
        assert_eq!(
            universe.phenomena::<PointMass>(selected).unwrap()[0].velocity,
            Vec3([0.0, 1.0, 0.0])
        );
        assert_eq!(
            universe.phenomena::<MarkerPhenomenon>(other_scale).unwrap()[0].updates,
            1
        );
    }

    #[derive(bevy_ecs::prelude::Resource)]
    struct TransitionCount(usize);

    #[test]
    fn phenomenon_evolution_can_update_its_integration_resource_together() {
        let scale = SpatialScale::new(0);
        let mut universe = Universe::create(
            |definition| {
                definition.set_spatial_scales(scale..=scale);
                definition.install_phenomena(
                    scale,
                    vec![MarkerPhenomenon {
                        id: PhenomenonId::new(7),
                        updates: 0,
                    }],
                );
                definition.insert_resource(TransitionCount(0));
                definition
                    .add_phenomenon_system_with_resource::<MarkerPhenomenon, TransitionCount>(
                        |phenomena, transitions| {
                            phenomena[0].updates += 1;
                            transitions.0 += 1;
                        },
                    );
            },
            UniverseSeed(1),
        );

        universe.update();

        assert_eq!(
            universe.phenomena::<MarkerPhenomenon>(scale),
            Some(
                &[MarkerPhenomenon {
                    id: PhenomenonId::new(7),
                    updates: 1,
                }][..]
            )
        );
        assert_eq!(
            universe.with_resource::<TransitionCount, _>(|count| count.0),
            1
        );
    }

    #[test]
    #[should_panic(expected = "outside the configured spatial-scale traversal")]
    fn phenomenon_installation_rejects_scales_the_host_never_visits() {
        let _universe = Universe::create(
            |definition| {
                definition.set_spatial_scales(SpatialScale::new(0)..=SpatialScale::new(1));
                definition.install_phenomena(
                    SpatialScale::new(2),
                    vec![MarkerPhenomenon {
                        id: PhenomenonId::new(1),
                        updates: 0,
                    }],
                );
            },
            UniverseSeed(0),
        );
    }
}
