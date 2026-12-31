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
                        .get::<GeometryMesh, TableStorage>(entity)
                        .unwrap()
                        .clone(),
                }
            })
            .collect();
        PocView {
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

/// Backend-neutral inspection of the selected scale-local model.
///
/// Scale selection is observation context; it does not mutate simulation
/// state. The POC exposes its scale path as separate local models and does not
/// claim an all-scales composite projection yet.
impl RuntimeAccess for PocUniverseState {
    fn definition_inventory(&self) -> DefinitionInventory {
        DefinitionInventory::default()
    }

    fn observe(&self, context: &ObservationContext) -> UniverseSnapshot {
        let view = self.view();
        let requested_scale = match &context.scale {
            ScaleSelection::Default | ScaleSelection::All => view.selected_scale,
            ScaleSelection::Specific(label) => label
                .parse::<i8>()
                .ok()
                .and_then(Scale::new)
                .unwrap_or(view.selected_scale),
        };
        let model = view
            .models
            .iter()
            .find(|model| model.scale == requested_scale)
            .expect("POC path covers every Core scale");
        let bounds = model.bounds;
        let center = bounds.center();
        let half_extent = bounds.half_extent();
        let radius = half_extent
            .iter()
            .fold(0.0_f64, |length, component| length.hypot(*component));
        let extent = SpatialExtent { center, radius };
        let mut status = String::from("Ready · one scale-local model of the same cube");
        if context.scale.is_all() {
            status.push_str(" · composite all-scales rendering is not part of this proof");
        }
        UniverseSnapshot {
            seed: 0,
            update_count: 0,
            status,
            scales: SCALES
                .iter()
                .map(|scale| scale.exponent().to_string())
                .collect(),
            // This proof exposes spatial scale labels but does not yet claim
            // authored clock or coordinate-frame mappings.
            scale_contexts: vec![],
            selected_scale: Some(requested_scale.exponent().to_string()),
            spatial_extent: Some(extent),
            fields: vec![],
            field_contributions: vec![],
            semantic_states: Vec::new(),
            mechanism_states: Vec::new(),
            phenomena: vec![PhenomenonSnapshot {
                id: model.phenomenon,
                realization_id: Some(model.realization),
                scale: model.scale.exponent().to_string(),
                type_id: None,
                properties: vec![],
                name: view.name.clone(),
                kind: "Phenomenon Model".into(),
                parent_id: None,
                spatial_extent: Some(extent),
                representation_targets: vec![],
            }],
            spatial_geometry: vec![SpatialGeometrySnapshot {
                phenomenon_id: model.phenomenon,
                realization_id: Some(model.realization),
                scale: model.scale.exponent().to_string(),
                name: view.name,
                vertices: model.mesh.vertices.to_vec(),
                triangles: model.mesh.triangles.to_vec(),
            }],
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
        Err(RuntimeError("the cube POC has no Fields".into()))
    }

    fn apply(&mut self, _command: RuntimeCommand) -> Result<RuntimeCommandOutcome, RuntimeError> {
        Err(RuntimeError(
            "the cube POC exposes scale-local inspection only".into(),
        ))
    }
}
