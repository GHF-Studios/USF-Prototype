//! Typed observation and navigation of the single authoritative POC world.
use usf_app::App;
use usf_core::{
    LocalPosition, PhenomenonId, RealizationId, RuntimeError, Scale, ScalePathAddress,
    UniverseDefinition, UniverseState,
};
use usf_ecs::{TableStorage, WorldRef};

use crate::{
    geometry::{GeometryBounds, GeometryMesh},
    materialization::InstalledUniverse,
    model::PhenomenonModel,
    PocPlugins, PocUniverseDefinition,
};

pub struct PocUniverseState {
    app: App,
}

/// Positions are in the selected model's local chart; navigation cannot leave
/// its current solid subvolume. Choose a coarser scale to change a coarser cell.
#[derive(Clone, Copy, Debug)]
pub enum PocCommand {
    SelectScale(Scale),
    SetAnchor(LocalPosition),
}

#[derive(Clone, Debug)]
pub struct ModelView {
    pub phenomenon: PhenomenonId,
    pub realization: RealizationId,
    pub parent: Option<RealizationId>,
    pub scale: Scale,
    pub address: ScalePathAddress,
    pub anchor: LocalPosition,
    pub bounds: GeometryBounds,
    pub mesh: GeometryMesh,
}

#[derive(Clone, Debug)]
pub struct PocView {
    pub seed: u64,
    pub update_count: u64,
    pub phenomenon: PhenomenonId,
    pub name: String,
    pub selected_scale: Scale,
    /// Coarse to fine; these are subvolumes of one solid, not separate cubes.
    pub models: Vec<ModelView>,
}

impl PocUniverseState {
    pub fn new(seed: u64, definition: PocUniverseDefinition) -> Result<Self, RuntimeError> {
        let mut app = App::new();
        app.add_plugins(PocPlugins::new(definition, seed)?);
        Ok(Self { app })
    }

    pub fn world(&self) -> WorldRef<'_> {
        self.app.world()
    }

    pub fn view(&self) -> PocView {
        let world = self.app.world();
        let state = world
            .get_resource::<InstalledUniverse>()
            .expect("installed Universe");
        let models = state
            .entities
            .iter()
            .map(|&entity| {
                let model = world.get::<PhenomenonModel, TableStorage>(entity).unwrap();
                ModelView {
                    phenomenon: model.phenomenon,
                    realization: model.realization,
                    parent: model.parent.map(|parent| {
                        world
                            .get::<PhenomenonModel, TableStorage>(parent)
                            .unwrap()
                            .realization
                    }),
                    scale: model.scale,
                    address: model.address.clone(),
                    anchor: model.anchor,
                    bounds: *world.get::<GeometryBounds, TableStorage>(entity).unwrap(),
                    mesh: world
                        .get::<GeometryMesh, TableStorage>(entity)
                        .unwrap()
                        .clone(),
                }
            })
            .collect();
        PocView {
            seed: state.seed,
            update_count: state.update_count,
            phenomenon: state.definition.phenomena[0].id,
            name: state.definition.phenomena[0].name.clone(),
            selected_scale: state.selected_scale,
            models,
        }
    }

    pub fn apply(&mut self, command: PocCommand) -> Result<(), RuntimeError> {
        match command {
            PocCommand::SelectScale(scale) => {
                self.app
                    .world_mut()
                    .get_resource_mut::<InstalledUniverse>()
                    .unwrap()
                    .selected_scale = scale;
            }
            PocCommand::SetAnchor(anchor) => {
                let mut world = self.app.world_mut();
                let state = world.get_resource::<InstalledUniverse>().unwrap();
                let index = (Scale::COARSEST.exponent() - state.selected_scale.exponent()) as usize;
                let bounds = world
                    .get::<GeometryBounds, TableStorage>(state.entities[index])
                    .unwrap();
                if !bounds.contains(anchor) {
                    return Err(RuntimeError(
                        "anchor must remain inside the selected solid subvolume".into(),
                    ));
                }
                world
                    .get_resource_mut::<InstalledUniverse>()
                    .unwrap()
                    .pending_anchor = Some(anchor);
                drop(world);
                // Commands publish through the same ordered schedule as stepping.
                self.app.update();
            }
        }
        Ok(())
    }
}

impl UniverseState for PocUniverseState {
    type Error = RuntimeError;
    fn step(&mut self) -> Result<(), Self::Error> {
        self.app.update();
        Ok(())
    }
    fn reset(&mut self) {
        let world = self.app.world();
        let state = world.get_resource::<InstalledUniverse>().unwrap();
        *self =
            Self::new(state.seed, state.definition.clone()).expect("previously validated Universe");
    }
}

const SCALES: [Scale; Scale::COUNT] = {
    let mut scales = [Scale::ZERO; Scale::COUNT];
    let mut index = 0;
    while index < Scale::COUNT {
        scales[index] = match Scale::new(35 - index as i8) {
            Some(scale) => scale,
            None => unreachable!(),
        };
        index += 1;
    }
    scales
};

impl UniverseDefinition for PocUniverseDefinition {
    type State = PocUniverseState;
    type Scale = Scale;
    fn scale_domains(&self) -> &[Scale] {
        &SCALES
    }
    fn instantiate(&self, seed: u64) -> Self::State {
        PocUniverseState::new(seed, self.clone()).expect("authored POC Universe must validate")
    }
}
