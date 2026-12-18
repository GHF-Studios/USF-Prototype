use bevy_app::{App, TaskPoolPlugin, Update};
use bevy_ecs::{prelude::*, schedule::ScheduleLabel};
use std::ops::RangeInclusive;
use crate::{field::{Field, FieldHandle, FieldKey}, scale::SpatialScale};

pub struct UniverseSeed(pub u64);

#[derive(Resource)]
pub struct ScaleContext {
    pub scale: SpatialScale,
    pub parent_scale: Option<SpatialScale>,
}

#[derive(Resource)]
struct Scales(RangeInclusive<SpatialScale>);

#[derive(ScheduleLabel, Clone, Debug, PartialEq, Eq, Hash)]
struct ScaleUpdate;

pub struct UniverseBuilder<'a>(&'a mut App);

impl UniverseBuilder<'_> {
    pub fn set_scales(&mut self, scales: RangeInclusive<SpatialScale>) {
        self.0.insert_resource(Scales(scales));
    }

    pub fn add_field<K: FieldKey>(&mut self) -> FieldHandle<K> {
        assert!(!self.0.world().contains_resource::<Field<K>>(), "Field already declared");
        self.0.init_resource::<Field<K>>();
        FieldHandle::new()
    }

    pub fn add_system<K: FieldKey>(
        &mut self,
        scales: RangeInclusive<SpatialScale>,
        _field_handle: &FieldHandle<K>,
        mut run: impl FnMut(&ScaleContext, &mut Field<K>) + Send + Sync + 'static,
    ) {
        self.0.add_systems(ScaleUpdate, move |ctx: Res<ScaleContext>, mut field: ResMut<Field<K>>| {
            if scales.contains(&ctx.scale) {
                run(&ctx, &mut field);
            }
        });
    }
}

pub struct Universe {
    seed: UniverseSeed,
    app: App,
}

impl Universe {
    pub fn create(define: impl FnOnce(&mut UniverseBuilder<'_>), seed: UniverseSeed) -> Self {
        let mut app = App::new();
        app.add_plugins(TaskPoolPlugin::default())
            .init_schedule(ScaleUpdate)
            .add_systems(Update, update_scales);
        define(&mut UniverseBuilder(&mut app));
        assert!(app.world().contains_resource::<Scales>(), "Scales not declared");
        Self { seed, app }
    }

    pub fn seed(&self) -> u64 {
        self.seed.0
    }

    /// Advances one host Update.
    pub fn run(&mut self) {
        self.app.update();
    }

    pub fn field<K: FieldKey>(&self) -> &Field<K> {
        self.app.world().resource::<Field<K>>()
    }
}

fn update_scales(world: &mut World) {
    let scales = &world.resource::<Scales>().0;
    let min = scales.start().index();
    let max = scales.end().index();

    for index in (min..=max).rev() {
        world.insert_resource(ScaleContext {
            scale: SpatialScale::new(index),
            parent_scale: (index < max).then(|| SpatialScale::new(index + 1)),
        });
        world.run_schedule(ScaleUpdate);
    }
}
