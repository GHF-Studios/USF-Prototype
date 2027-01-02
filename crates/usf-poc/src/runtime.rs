//! Typed observation and navigation of the single authoritative POC world.
use std::{
    collections::{HashMap, HashSet},
    sync::{Arc, Mutex},
    thread,
};

use usf_app::App;
use usf_core::{
    LocalPosition, PhenomenonId, RealizationId, RuntimeError, Scale, ScalePathAddress,
    UniverseDefinition, UniverseState,
    definition::DefinitionInventory,
    runtime::{
        InspectableValue, ObservationContext, PhenomenonModelSnapshot, PhenomenonSnapshot,
        RealizationRelationSnapshot, RuntimeAccess, RuntimeCommand, RuntimeCommandOutcome,
        ScaleSelection, SpatialExtent, SpatialGeometrySnapshot, SurfaceMeshMorphSnapshot,
        UniverseSnapshot,
    },
};
use usf_ecs::TableStorage;

use crate::{
    PocPlugins, PocUniverseDefinition,
    geometry::{GeometryBounds, GeometryDefinition, SurfaceMesh},
    materialization::InstalledUniverse,
    model::{Phenomenon, PhenomenonModel},
};

pub struct PocUniverseState {
    app: App,
    // Cache each independently sampled chart so redraws do not remesh it.
    geometry_cache: Mutex<HashMap<ScalePathAddress, SurfaceMesh>>,
    // Cache adjacent-scale correspondence separately from the base meshes.
    transition_cache: Mutex<
        HashMap<
            (ScalePathAddress, ScalePathAddress),
            (SurfaceMeshMorphSnapshot, SurfaceMeshMorphSnapshot),
        >,
    >,
}

fn parallel_map<T, R, F>(items: &[T], map: F) -> Vec<R>
where
    T: Sync,
    R: Send,
    F: Fn(&T) -> R + Sync,
{
    let workers = thread::available_parallelism()
        .map_or(1, usize::from)
        .min(8)
        .min(items.len());
    if workers < 2 {
        return items.iter().map(map).collect();
    }
    let chunk_size = items.len().div_ceil(workers);
    thread::scope(|scope| {
        let handles = items
            .chunks(chunk_size)
            .map(|chunk| {
                let map = &map;
                scope.spawn(move || chunk.iter().map(map).collect::<Vec<_>>())
            })
            .collect::<Vec<_>>();
        handles
            .into_iter()
            .flat_map(|handle| handle.join().expect("parallel geometry worker panicked"))
            .collect()
    })
}

/// Positions are in the selected model's local chart; navigation cannot leave
/// its current geometry envelope. Choose a coarser scale to change a coarser cell.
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
            transition_cache: Mutex::new(HashMap::new()),
        })
    }

    fn mesh_for_address(
        &self,
        geometry: &GeometryDefinition,
        address: &ScalePathAddress,
    ) -> SurfaceMesh {
        let mut cache = self.geometry_cache.lock().expect("geometry cache lock");
        if let Some(mesh) = cache.get(address) {
            return mesh.clone();
        }
        let mesh = geometry.mesh(address);
        cache.insert(address.clone(), mesh.clone());
        mesh
    }

    fn meshes_for_addresses(&self, geometry: &GeometryDefinition, addresses: &[ScalePathAddress]) {
        let missing = {
            let cache = self.geometry_cache.lock().expect("geometry cache lock");
            addresses
                .iter()
                .filter(|address| !cache.contains_key(*address))
                .cloned()
                .collect::<Vec<_>>()
        };
        let generated = parallel_map(&missing, |address| geometry.mesh(address));
        let mut cache = self.geometry_cache.lock().expect("geometry cache lock");
        for (address, mesh) in missing.into_iter().zip(generated) {
            cache.entry(address).or_insert(mesh);
        }
    }

    fn transitions_for_models(
        &self,
        geometry: &GeometryDefinition,
        models: &[ModelView],
    ) -> Vec<Option<(SurfaceMeshMorphSnapshot, SurfaceMeshMorphSnapshot)>> {
        let mut transitions = vec![None; models.len().saturating_sub(1)];
        let mut missing = Vec::new();
        {
            let cache = self.transition_cache.lock().expect("transition cache lock");
            for (index, pair) in models.windows(2).enumerate() {
                let [parent, child] = pair else {
                    unreachable!()
                };
                if child.parent != Some(parent.realization) || child.mesh.triangles.is_empty() {
                    continue;
                }
                let key = (parent.address.clone(), child.address.clone());
                if let Some(transition) = cache.get(&key) {
                    transitions[index] = Some(transition.clone());
                } else {
                    missing.push((index, parent, child));
                }
            }
        }
        let generated = parallel_map(&missing, |(_, parent, child)| {
            geometry.transition_meshes(&parent.address, &child.address, &parent.mesh, &child.mesh)
        });
        let mut cache = self.transition_cache.lock().expect("transition cache lock");
        for ((index, parent, child), transition) in missing.into_iter().zip(generated) {
            let Some(transition) = transition else {
                continue;
            };
            let key = (parent.address.clone(), child.address.clone());
            let transition = cache.entry(key).or_insert(transition).clone();
            transitions[index] = Some(transition);
        }
        transitions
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
                    phenomenon: world
                        .get::<Phenomenon, TableStorage>(model.owner)
                        .unwrap()
                        .id,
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
                                self.mesh_for_address(&phenomenon.model.geometry, &model.address)
                            })
                            .unwrap_or_default()
                    } else {
                        SurfaceMesh::default()
                    },
                }
            })
            .collect();
        PocView {
            phenomenon: state.phenomenon.map(|entity| {
                world
                    .get::<Phenomenon, TableStorage>(entity)
                    .expect("logical Phenomenon entity exists")
                    .id
            }),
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
                        "anchor must remain inside the selected geometry bounds".into(),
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
            .map(|item| &item.model.geometry);
        if context.include_spatial_geometry {
            if let Some(geometry) = geometry {
                let addresses = state
                    .entities
                    .iter()
                    .filter_map(|&entity| world.get::<PhenomenonModel, TableStorage>(entity))
                    .filter(|model| {
                        requested_scale.is_none_or(|scale| {
                            model.scale == scale
                                || (context.is_composite()
                                    && model.scale.exponent() > scale.exponent())
                                || (context.is_composite()
                                    && model.scale.exponent() == scale.exponent() - 1)
                        })
                    })
                    .map(|model| model.address.clone())
                    .collect::<Vec<_>>();
                self.meshes_for_addresses(geometry, &addresses);
            }
        }
        let models = state
            .entities
            .iter()
            .filter_map(|&entity| {
                let model = world.get::<PhenomenonModel, TableStorage>(entity)?;
                let included = requested_scale.is_none_or(|scale| {
                    model.scale == scale
                        || (context.is_composite() && model.scale.exponent() > scale.exponent())
                        || (context.is_composite()
                            && model.scale.exponent() == scale.exponent() - 1)
                });
                included.then(|| {
                    let bounds = *world
                        .get::<GeometryBounds, TableStorage>(entity)
                        .expect("realization bounds exist");
                    let mesh = if context.include_spatial_geometry {
                        geometry.map_or_else(SurfaceMesh::default, |geometry| {
                            self.mesh_for_address(geometry, &model.address)
                        })
                    } else {
                        SurfaceMesh::default()
                    };
                    ModelView {
                        phenomenon: world
                            .get::<Phenomenon, TableStorage>(model.owner)
                            .expect("logical Phenomenon entity exists")
                            .id,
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
        let transitions = if context.is_composite() && context.include_spatial_geometry {
            geometry.map_or_else(Vec::new, |geometry| {
                self.transitions_for_models(geometry, &models)
            })
        } else {
            Vec::new()
        };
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
                let cell = *child.address.path().last()?;
                Some(RealizationRelationSnapshot {
                    kind: "refines".into(),
                    source: child.realization,
                    target: parent.realization,
                    source_region_center: Some(cell.center_in_parent()),
                    source_region_half_extent: Some(cell.half_extent_in_parent()),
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
                .enumerate()
                .map(|(index, model)| SpatialGeometrySnapshot {
                    phenomenon_id: model.phenomenon,
                    realization_id: Some(model.realization),
                    realization_address: Some(model.address.clone()),
                    scale: model.scale.exponent().to_string(),
                    name: name.clone(),
                    local_bounds: Some([model.bounds.min, model.bounds.max]),
                    sampling_divisions: geometry.map(|geometry| geometry.samples_per_axis),
                    vertices: Arc::clone(&model.mesh.vertices),
                    triangles: Arc::clone(&model.mesh.triangles),
                    vertex_colors: Arc::clone(&model.mesh.vertex_colors),
                    parent_morph: index
                        .checked_sub(1)
                        .and_then(|pair| transitions.get(pair))
                        .and_then(Option::as_ref)
                        .map(|(child_morph, _)| child_morph.clone()),
                    child_transition_strip: transitions
                        .get(index)
                        .and_then(Option::as_ref)
                        .map(|(_, strip)| strip.clone()),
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
                String::from("Ready · select one scale to sample its local shape region")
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
                    id: world
                        .get::<Phenomenon, TableStorage>(state.phenomenon.unwrap())
                        .expect("logical Phenomenon entity exists")
                        .id,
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

    fn prepare_observation(&mut self, context: &ObservationContext) -> bool {
        let Some(position) = context.addressed_location.as_ref() else {
            return false;
        };
        if position.address().root_scale() != Scale::COARSEST
            || position.address().root_cell() != [0; 3]
            || context
                .scale
                .specific()
                .is_some_and(|label| label != position.scale().exponent().to_string())
        {
            return false;
        }

        // The composite view needs the ancestor chain and one finer buffer
        // model. Deeper descendants are not visible yet; materializing them
        // makes even a small pan rebuild most of the 71-scale path.
        let last_scale = position.scale().finer().unwrap_or(position.scale());
        let Ok(last_position) = position.at_scale(last_scale) else {
            return false;
        };
        let mut expected = Vec::with_capacity(Scale::COUNT);
        let mut ancestors = vec![position.address().clone()];
        let mut addressed = position.clone();
        while let Some(coarser) = addressed.scale().coarser() {
            let Ok(next) = addressed.at_scale(coarser) else {
                return false;
            };
            addressed = next;
            ancestors.push(addressed.address().clone());
        }
        expected.extend(ancestors.into_iter().rev());
        if last_scale != position.scale() {
            expected.push(last_position.address().clone());
        }

        let world = self.app.world();
        let installed = world
            .get_resource::<InstalledUniverse>()
            .expect("installed Universe");
        if installed.phenomenon.is_none() {
            return false;
        }
        let common_prefix = installed
            .entities
            .iter()
            .zip(&expected)
            .take_while(|(entity, address)| {
                world
                    .get::<PhenomenonModel, TableStorage>(**entity)
                    .is_some_and(|model| model.address.eq(*address))
            })
            .count();
        let same_path =
            common_prefix == installed.entities.len() && common_prefix == expected.len();
        drop(world);
        if same_path {
            // Changing the active scale does not change the materialized
            // address path. Keep its entities and cached meshes in place so a
            // camera scale handoff cannot briefly drop the geometry.
            self.app
                .world_mut()
                .get_resource_mut::<InstalledUniverse>()
                .expect("installed Universe")
                .selected_scale = position.scale();
            return false;
        }

        let start = common_prefix.saturating_sub(1);
        let mut world = self.app.world_mut();
        world
            .get_resource_mut::<InstalledUniverse>()
            .expect("installed Universe")
            .selected_scale = position.scale();
        crate::materialization::rebuild_addressed(&mut world, position, start);
        let live_addresses = expected.into_iter().collect::<HashSet<_>>();
        self.geometry_cache
            .lock()
            .expect("geometry cache lock")
            .retain(|address, _| live_addresses.contains(address));
        self.transition_cache
            .lock()
            .expect("transition cache lock")
            .retain(|(parent, child), _| {
                live_addresses.contains(parent) && live_addresses.contains(child)
            });
        true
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
