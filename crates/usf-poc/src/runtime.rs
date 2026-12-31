//! Typed observation and navigation of the single authoritative POC world.
use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
};

use usf_app::App;
use usf_core::{
    definition::DefinitionInventory,
    runtime::{
        InspectableValue, ObservationContext, PhenomenonModelSnapshot, PhenomenonSnapshot,
        RealizationRelationSnapshot, RuntimeAccess, RuntimeCommand, RuntimeCommandOutcome,
        ScaleSelection, SpatialExtent, SpatialGeometrySnapshot, UniverseSnapshot,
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
    // Derived meshes are requested by scale from immutable observations.
    // Cache them here so a UI redraw does not rerun fractal extraction.
    geometry_cache: Mutex<HashMap<ScalePathAddress, SurfaceMesh>>,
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
    pub phenomenon: Option<PhenomenonId>,
    pub name: String,
    pub selected_scale: Scale,
    /// Coarse to fine; these are subvolumes of one solid, not separate cubes.
    pub models: Vec<ModelView>,
}

impl PocUniverseState {
    pub fn new(definition: PocUniverseDefinition) -> Result<Self, RuntimeError> {
        let mut app = App::new();
        app.add_plugins(PocPlugins::new(definition)?);
        Ok(Self {
            app,
            geometry_cache: Mutex::new(HashMap::new()),
        })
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
                let bounds = *world.get::<GeometryBounds, TableStorage>(entity).unwrap();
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
                    bounds,
                    mesh: if model.scale == state.selected_scale {
                        state
                            .definition
                            .phenomenon
                            .as_ref()
                            .map(|phenomenon| {
                                self.geometry_cache
                                    .lock()
                                    .expect("geometry cache lock")
                                    .entry(model.address.clone())
                                    .or_insert_with(|| {
                                        phenomenon.geometry.mesh(&model.address, bounds)
                                    })
                                    .clone()
                            })
                            .unwrap_or_default()
                    } else {
                        SurfaceMesh::default()
                    },
                }
            })
            .collect();
        PocView {
            phenomenon: state.definition.phenomenon.as_ref().map(|item| item.id),
            name: state
                .definition
                .phenomenon
                .as_ref()
                .map_or_else(|| "Empty Universe".into(), |item| item.name.clone()),
            selected_scale: state.selected_scale,
            models,
        }
    }

    pub fn apply(&mut self, command: PocCommand) -> Result<(), RuntimeError> {
        match command {
            PocCommand::SelectScale(scale) => {
                let mut world = self.app.world_mut();
                world
                    .get_resource_mut::<InstalledUniverse>()
                    .unwrap()
                    .selected_scale = scale;
                let state = world.get_resource::<InstalledUniverse>().unwrap();
                if state.entities.is_empty() {
                    return Ok(());
                }
            }
            PocCommand::SetAnchor(anchor) => {
                let mut world = self.app.world_mut();
                let state = world.get_resource::<InstalledUniverse>().unwrap();
                if state.entities.is_empty() {
                    return Err(RuntimeError(
                        "the empty Universe has no Phenomenon Model to anchor".into(),
                    ));
                }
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
                self.geometry_cache
                    .lock()
                    .expect("geometry cache lock")
                    .clear();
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
/// A composite observation anchors at the selected scale and includes only
/// its coarser realization ancestors. The finer descendants remain unloaded.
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
            ScaleSelection::Specific(label) => label
                .parse::<i8>()
                .ok()
                .and_then(Scale::new)
                .or(Some(state.selected_scale)),
        };
        let name = state
            .definition
            .phenomenon
            .as_ref()
            .map_or_else(|| "Empty Universe".to_owned(), |item| item.name.clone());
        let geometry = state
            .definition
            .phenomenon
            .as_ref()
            .map(|item| &item.geometry);
        let models = state
            .entities
            .iter()
            .filter_map(|&entity| {
                let model = world.get::<PhenomenonModel, TableStorage>(entity)?;
                let included = requested_scale.is_none_or(|scale| {
                    model.scale == scale
                        || (context.is_composite() && model.scale.exponent() > scale.exponent())
                });
                included.then(|| {
                    let bounds = *world
                        .get::<GeometryBounds, TableStorage>(entity)
                        .expect("realization bounds exist");
                    let mesh = if context.include_spatial_geometry {
                        geometry.map_or_else(SurfaceMesh::default, |geometry| {
                            self.geometry_cache
                                .lock()
                                .expect("geometry cache lock")
                                .entry(model.address.clone())
                                .or_insert_with(|| geometry.mesh(&model.address, bounds))
                                .clone()
                        })
                    } else {
                        SurfaceMesh::default()
                    };
                    ModelView {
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
                        bounds,
                        mesh,
                    }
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
        let realization_relations = models
            .windows(2)
            .filter_map(|pair| {
                let [parent, child] = pair else {
                    unreachable!()
                };
                if child.parent != Some(parent.realization) {
                    return None;
                }
                let cell = child.address.path().last()?;
                let digits = cell.digits();
                Some(RealizationRelationSnapshot {
                    kind: "refines".into(),
                    source: child.realization,
                    target: parent.realization,
                    source_region_center: Some(digits.map(|digit| (f64::from(digit) + 0.5) / 10.0)),
                    source_region_half_extent: Some([0.05; 3]),
                    source_basis_in_target: Some([
                        [1.0, 0.0, 0.0],
                        [0.0, 1.0, 0.0],
                        [0.0, 0.0, 1.0],
                    ]),
                })
            })
            .collect();
        let observed_scale = requested_scale.map(|scale| scale.exponent().to_string());
        let spatial_geometry = if context.include_spatial_geometry {
            models
                .iter()
                .map(|model| SpatialGeometrySnapshot {
                    phenomenon_id: model.phenomenon,
                    realization_id: Some(model.realization),
                    realization_address: Some(model.address.clone()),
                    scale: model.scale.exponent().to_string(),
                    name: name.clone(),
                    local_bounds: Some([model.bounds.min, model.bounds.max]),
                    vertices: Arc::clone(&model.mesh.vertices),
                    triangles: Arc::clone(&model.mesh.triangles),
                    vertex_colors: Arc::clone(&model.mesh.vertex_colors),
                })
                .collect()
        } else {
            Vec::new()
        };
        UniverseSnapshot {
            seed: 0,
            update_count: 0,
            status: if models.is_empty() {
                String::from("Ready · Empty Universe")
            } else if requested_scale.is_some() {
                String::from("Ready · one scale-local region of the same authored geometry")
            } else {
                String::from("Ready · select one scale to evaluate its local fractal region")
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
            phenomena: if models.is_empty() {
                Vec::new()
            } else {
                vec![PhenomenonSnapshot {
                    id: models[0].phenomenon,
                    type_id: None,
                    properties: vec![],
                    name: name.clone(),
                    kind: "Phenomenon".into(),
                    parent_id: None,
                    representation_targets: vec![],
                }]
            },
            phenomenon_models: models
                .iter()
                .zip(&extents)
                .map(|(model, extent)| PhenomenonModelSnapshot {
                    phenomenon_id: model.phenomenon,
                    realization_id: model.realization,
                    scale: model.scale.exponent().to_string(),
                    spatial_extent: Some(*extent),
                    local_bounds: Some([model.bounds.min, model.bounds.max]),
                })
                .collect(),
            spatial_geometry,
            phenomenon_relations: vec![],
            realization_relations,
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
