use bevy_app::{App, Update, TaskPoolPlugin};
use bevy_ecs::{prelude::*, schedule::ScheduleLabel};
use std::ops::RangeInclusive;
use crate::{field::{Field, FieldHandle, FieldKey}, scale::SpatialScale};

pub struct UniverseSeed(pub u64);

pub struct KernelDomain {
    pub spatial_scale: RangeInclusive<SpatialScale>,
}

#[derive(Resource)]
pub struct ScaleContext {
    pub scale: SpatialScale,
    pub parent_scale: Option<SpatialScale>,
}

#[derive(Resource)]
struct Scales(RangeInclusive<SpatialScale>);

#[derive(ScheduleLabel, Clone, Debug, PartialEq, Eq, Hash)]
struct ScaleUpdate;

pub struct UniverseDefinition {
    scales: RangeInclusive<SpatialScale>,
    registrations: Vec<Box<dyn FnOnce(&mut App)>>,
}

impl UniverseDefinition {
    pub fn new(scales: RangeInclusive<SpatialScale>) -> Self {
        Self { scales, registrations: Vec::new() }
    }

    pub fn add_field<K: FieldKey>(&mut self) -> FieldHandle<K> {
        self.registrations.push(Box::new(|app| {
            assert!(!app.world().contains_resource::<Field<K>>(), "Field already declared");
            app.init_resource::<Field<K>>();
        }));
        FieldHandle::new()
    }

    pub fn add_system<K: FieldKey>(
        &mut self,
        domain: KernelDomain,
        _field_handle: &FieldHandle<K>,
        mut run: impl FnMut(&ScaleContext, &mut Field<K>) + Send + Sync + 'static,
    ) {
        self.registrations.push(Box::new(move |app| {
            app.add_systems(ScaleUpdate, move |ctx: Res<ScaleContext>, mut field: ResMut<Field<K>>| {
                if domain.spatial_scale.contains(&ctx.scale) {
                    run(&ctx, &mut field);
                }
            });
        }));
    }
}

pub struct Universe {
    seed: UniverseSeed,
    app: App,
}

impl Universe {
    pub fn create(definition: UniverseDefinition, seed: UniverseSeed) -> Self {
        let mut app = App::new();
        app.add_plugins(TaskPoolPlugin::default())
            .insert_resource(Scales(definition.scales))
            .init_schedule(ScaleUpdate)
            .add_systems(Update, update_scales);
        for register in definition.registrations {
            register(&mut app);
        }
        Self { seed, app }
    }

    pub fn seed(&self) -> u64 {
        self.seed.0
    }

    /// Read-only inspection; system access is declared separately.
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

pub struct UsfRuntime {
    universe: Universe,
}

impl UsfRuntime {
    pub fn new(universe: Universe) -> Self {
        Self { universe }
    }

    pub fn run(mut self) -> Universe {
        self.universe.app.update();
        self.universe
    }
}
