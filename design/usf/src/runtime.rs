use crate::{
    field::{Field, FieldKey},
    scale::SpatialScale,
};
use bevy_app::{App, TaskPoolPlugin, Update};
use bevy_ecs::{prelude::*, schedule::ScheduleLabel};
use std::ops::RangeInclusive;

pub struct UniverseSeed(pub u64);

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
    pub fn set_spatial_scales(&mut self, scales: RangeInclusive<SpatialScale>) {
        self.0.insert_resource(SpatialScaleRange(scales));
    }

    pub fn add_field<K: FieldKey>(&mut self, field: Field<K>) {
        assert!(
            !self.0.world().contains_resource::<Field<K>>(),
            "Field already declared"
        );
        self.0.insert_resource(field);
    }

    pub fn add_scale_system<K: FieldKey>(
        &mut self,
        scales: RangeInclusive<SpatialScale>,
        mut run: impl FnMut(&ScaleContext, &mut Field<K>) + Send + Sync + 'static,
    ) {
        self.0.add_systems(
            ScaleUpdate,
            move |ctx: Res<ScaleContext>, mut field: ResMut<Field<K>>| {
                if scales.contains(&ctx.scale) {
                    run(&ctx, &mut field);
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

    /// Returns the spatial-scale indices declared by this Universe definition.
    pub fn spatial_scale_indices(&self) -> RangeInclusive<i32> {
        let scales = &self.app.world().resource::<SpatialScaleRange>().0;
        scales.start().index()..=scales.end().index()
    }

    /// Advances one host Update.
    pub fn update(&mut self) {
        self.app.update();
    }

    pub fn field<K: FieldKey>(&self) -> &Field<K> {
        self.app.world().resource::<Field<K>>()
    }

    pub fn field_mut<K: FieldKey>(&mut self) -> &mut Field<K> {
        self.app.world_mut().resource_mut::<Field<K>>().into_inner()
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
    use super::{Universe, UniverseSeed};
    use crate::scale::SpatialScale;

    #[test]
    fn universe_exposes_the_authored_spatial_scale_range() {
        let universe = Universe::create(
            |definition| {
                definition.set_spatial_scales(SpatialScale::new(2)..=SpatialScale::new(4));
            },
            UniverseSeed(1),
        );

        let indices: Vec<_> = universe.spatial_scale_indices().collect();
        assert_eq!(indices, [2, 3, 4]);
    }
}
