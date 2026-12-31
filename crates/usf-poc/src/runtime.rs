//! Typed observation and navigation of the single authoritative POC world.
use usf_app::App;
use usf_core::{
    definition::DefinitionInventory,
    runtime::{
        InspectableValue, ObservationContext, PhenomenonSnapshot, RuntimeAccess, RuntimeCommand,
        RuntimeCommandOutcome, ScaleSelection, SpatialExtent, SpatialGeometrySnapshot,
        UniverseSnapshot,
    },
    LocalPosition, PhenomenonId, RealizationId, RuntimeError, Scale, ScalePathAddress,
    UniverseDefinition, UniverseState,
};
use usf_ecs::TableStorage;

use crate::{
    geometry::{GeometryBounds, SurfaceMesh},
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
    pub mesh: SurfaceMesh,
}

#[derive(Clone, Debug)]
pub struct PocView {
    pub phenomenon: PhenomenonId,
    pub name: String,
    pub selected_scale: Scale,
    /// Coarse to fine; these are subvolumes of one solid, not separate cubes.
    pub models: Vec<ModelView>,
}

impl PocUniverseState {
    pub fn new(definition: PocUniverseDefinition) -> Result<Self, RuntimeError> {
        let mut app = App::new();
        app.add_plugins(PocPlugins::new(definition)?);
        Ok(Self { app })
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
                        .get::<SurfaceMesh, TableStorage>(entity)
                        .unwrap()
                        .clone(),
                }
            })
            .collect();
        PocView {
            phenomenon: state.definition.phenomenon.id,
            name: state.definition.phenomenon.name.clone(),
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
                // Commands publish through the same schedule as stepping.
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
        *self = Self::new(state.definition.clone()).expect("previously validated Universe");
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
    fn instantiate(&self, _seed: u64) -> Self::State {
        PocUniverseState::new(self.clone()).expect("authored POC Universe must validate")
    }
}

/// Backend-neutral inspection of scale-local models.
///
/// Scale selection is observation context; it does not mutate simulation
/// state. A specific scale returns one model; `All` returns each model in its
/// own local coordinates without inventing a shared extent.
impl RuntimeAccess for PocUniverseState {
    fn definition_inventory(&self) -> DefinitionInventory {
        DefinitionInventory::default()
    }

    fn observe(&self, context: &ObservationContext) -> UniverseSnapshot {
        let world = self.app.world();
        let state = world
            .get_resource::<InstalledUniverse>()
            .expect("installed Universe");
        let requested_scale = match &context.scale {
            ScaleSelection::Default => Some(state.selected_scale),
            ScaleSelection::All => None,
            ScaleSelection::Specific(label) => label
                .parse::<i8>()
                .ok()
                .and_then(Scale::new)
                .or(Some(state.selected_scale)),
        };
        let name = state.definition.phenomenon.name.clone();
        let models = state
            .entities
            .iter()
            .filter_map(|&entity| {
                let model = world.get::<PhenomenonModel, TableStorage>(entity)?;
                requested_scale
                    .is_none_or(|scale| model.scale == scale)
                    .then(|| ModelView {
                        phenomenon: model.phenomenon,
                        realization: model.realization,
                        parent: model.parent.map(|parent| {
                            world
                                .get::<PhenomenonModel, TableStorage>(parent)
                                .expect("parent realization exists")
                                .realization
                        }),
                        scale: model.scale,
                        address: model.address.clone(),
                        anchor: model.anchor,
                        bounds: *world
                            .get::<GeometryBounds, TableStorage>(entity)
                            .expect("realization bounds exist"),
                        mesh: world
                            .get::<SurfaceMesh, TableStorage>(entity)
                            .expect("realization mesh exists")
                            .clone(),
                    })
            })
            .collect::<Vec<_>>();
        let extents = models
            .iter()
            .map(|model| {
                let half_extent = model.bounds.half_extent();
                SpatialExtent {
                    center: model.bounds.center(),
                    radius: half_extent
                        .iter()
                        .fold(0.0_f64, |length, component| length.hypot(*component)),
                }
            })
            .collect::<Vec<_>>();
        let observed_scale = requested_scale.map(|scale| scale.exponent().to_string());
        UniverseSnapshot {
            seed: 0,
            update_count: 0,
            status: if requested_scale.is_some() {
                String::from("Ready · one scale-local model of the same geometry")
            } else {
                String::from("Ready · scale-local models across all supported scales")
            },
            scales: SCALES
                .iter()
                .map(|scale| scale.exponent().to_string())
                .collect(),
            // This proof exposes spatial scale labels but does not yet claim
            // authored clock or coordinate-frame mappings.
            scale_contexts: vec![],
            selected_scale: observed_scale,
            spatial_extent: extents.first().copied().filter(|_| models.len() == 1),
            fields: vec![],
            field_contributions: vec![],
            semantic_states: Vec::new(),
            mechanism_states: Vec::new(),
            phenomena: models
                .iter()
                .zip(&extents)
                .map(|(model, extent)| PhenomenonSnapshot {
                    id: model.phenomenon,
                    realization_id: Some(model.realization),
                    scale: model.scale.exponent().to_string(),
                    type_id: None,
                    properties: vec![],
                    name: name.clone(),
                    kind: "Phenomenon Model".into(),
                    parent_id: None,
                    spatial_extent: Some(*extent),
                    representation_targets: vec![],
                })
                .collect(),
            spatial_geometry: models
                .iter()
                .map(|model| SpatialGeometrySnapshot {
                    phenomenon_id: model.phenomenon,
                    realization_id: Some(model.realization),
                    realization_address: Some(model.address.clone()),
                    scale: model.scale.exponent().to_string(),
                    name: name.clone(),
                    vertices: model.mesh.vertices.to_vec(),
                    triangles: model.mesh.triangles.to_vec(),
                })
                .collect(),
            phenomenon_relations: vec![],
            realization_relations: vec![],
            trajectories: vec![],
        }
    }

    fn sample_field(
        &self,
        _field_id: &str,
        _scale: &str,
        _location: &[f64],
    ) -> Result<Option<InspectableValue>, RuntimeError> {
        Err(RuntimeError("the geometry POC has no Fields".into()))
    }

    fn apply(&mut self, _command: RuntimeCommand) -> Result<RuntimeCommandOutcome, RuntimeError> {
        Err(RuntimeError(
            "the cube POC exposes scale-local inspection only".into(),
        ))
    }
}
