//! Runtime host for the POC's geometry-only cube compositions.
//!
//! This path deliberately uses the same USF App, ECS, and observation
//! contracts as the gravity content, while installing no gravity machinery.
use std::collections::{BTreeMap, BTreeSet};

#[path = "cube_generation.rs"]
mod generation;
use generation::{CubeStreamingState, register_streaming_schedule};

#[path = "cube_universe_state/editing.rs"]
mod editing;
#[path = "cube_universe_state/install.rs"]
mod host_install;
#[path = "cube_universe_state/materialization.rs"]
mod materialization;
#[path = "cube_universe_state/removal.rs"]
mod removal;

#[path = "cube_universe_state/commands.rs"]
mod commands;
#[path = "cube_universe_state/observation.rs"]
mod observation;
use observation::{
    field_entity, field_instance, logical_phenomenon_entity, parse_scale, realization_entity,
    semantic_entity,
};

use usf_app::App;
use usf_core::{
    Classifier, UniverseState,
    definition::DefinitionInventory,
    field::{Field, FieldId, FieldInstance},
    phenomenon::{PhenomenonId, RealizationId},
    runtime::{
        FieldContributionSnapshot, FieldProcedureSnapshot, FieldSnapshot, InspectableValue,
        ObservationContext, PhenomenonPropertySnapshot, PhenomenonRelationSnapshot,
        PhenomenonSnapshot, RuntimeAccess, RuntimeCommand, RuntimeCommandOutcome, RuntimeError,
        ScaleObservationContext, ScaleSelection, SemanticStateSnapshot, SemanticSubjectSnapshot,
        SpatialChartMappingSnapshot, SpatialExtent, SpatialGeometrySnapshot, UniverseSnapshot,
    },
};
use usf_ecs::{
    TableStorage, WorldRef,
    semantic::{AcceptedSemanticState, FieldRepresentation, Phenomenon},
};

use crate::usf_content::{
    classifiers::boxes::BoxClassifier,
    fields::boxes::{BoxField, BoxProcedure},
    phenomena::cube::{
        self, Cube, CubeName, CubeRealization, CubeRealizationName, GeometryMesh,
        RealizationSubject,
    },
    semantic_states::solid_geometry::{self, SolidGeometry},
    universes::{
        cubes::{
            CubePhenomenonRelation, CubePhenomenonRelationKind, CubeSpatialChartMapping,
            CubeUniverseDefinition, region_is_contained_in_box,
        },
        poc::{PocScale, PocScaleMembership},
    },
};

pub struct CubeUniverseState {
    seed: u64,
    definition: CubeUniverseDefinition,
    app: App,
    phenomenon_relations: Vec<CubePhenomenonRelation>,
    spatial_chart_mappings: Vec<CubeSpatialChartMapping>,
    update_count: u64,
    next_phenomenon_id: u64,
    next_realization_id: u64,
}

struct RealizationAddition {
    phenomenon: PhenomenonId,
    realization: RealizationId,
    scale: PocScale,
    name: String,
    center: [f64; 3],
    half_extent: [f64; 3],
    spawn_logical: bool,
}

impl CubeUniverseState {
    fn streaming_state(&self) -> CubeStreamingState {
        self.app
            .world()
            .get_resource::<CubeStreamingState>()
            .cloned()
            .expect("cube app installs its streaming state resource")
    }

    pub fn new(seed: u64, definition: CubeUniverseDefinition) -> Self {
        definition
            .validate()
            .expect("authored cube composition is valid");
        let next_phenomenon_id = definition
            .realizations
            .iter()
            .map(|item| item.phenomenon.get())
            .max()
            .unwrap_or(0)
            .saturating_add(1);
        let phenomenon_relations = definition.phenomenon_relations.clone();
        let spatial_chart_mappings = definition.spatial_chart_mappings.clone();
        let next_realization_id = definition
            .realizations
            .iter()
            .map(|item| item.id.get())
            .max()
            .unwrap_or(0)
            .saturating_add(1);
        let app = host_install::install(&definition, seed);
        Self {
            seed,
            definition,
            app,
            phenomenon_relations,
            spatial_chart_mappings,
            update_count: 0,
            next_phenomenon_id,
            next_realization_id,
        }
    }

    fn restart(&mut self) {
        self.app = host_install::install(&self.definition, self.seed);
        self.phenomenon_relations
            .clone_from(&self.definition.phenomenon_relations);
        self.spatial_chart_mappings
            .clone_from(&self.definition.spatial_chart_mappings);
        self.update_count = 0;
        self.next_phenomenon_id = self
            .definition
            .realizations
            .iter()
            .map(|item| item.phenomenon.get())
            .max()
            .unwrap_or(0)
            .saturating_add(1);
        self.next_realization_id = self
            .definition
            .realizations
            .iter()
            .map(|item| item.id.get())
            .max()
            .unwrap_or(0)
            .saturating_add(1);
    }

    fn selected_scale(&self, context: &ObservationContext) -> Option<PocScale> {
        match &context.scale {
            ScaleSelection::All => None,
            ScaleSelection::Specific(label) => label
                .parse::<i32>()
                .ok()
                .map(PocScale::new)
                .filter(|scale| {
                    self.definition
                        .scales
                        .iter()
                        .any(|entry| entry.scale == *scale)
                })
                .or_else(|| self.definition.scales.first().map(|entry| entry.scale)),
            ScaleSelection::Default => self.definition.scales.first().map(|entry| entry.scale),
        }
    }

    fn selected_scales(&self, context: &ObservationContext) -> Vec<PocScale> {
        match &context.scale {
            ScaleSelection::All => self
                .definition
                .scales
                .iter()
                .map(|entry| entry.scale)
                .collect(),
            ScaleSelection::Default | ScaleSelection::Specific(_) => {
                self.selected_scale(context).into_iter().collect()
            }
        }
    }

    fn sample_box_field(
        &self,
        scale: PocScale,
        address: [f64; 3],
    ) -> Result<Option<bool>, RuntimeError> {
        let field = field_instance(self.app.world(), scale).ok_or_else(|| {
            RuntimeError(format!(
                "Box Field is unavailable at scale {}",
                scale.label()
            ))
        })?;
        field
            .sample(&address)
            .map_err(|error| RuntimeError(format!("Box Field sampling failed: {error:?}")))
    }
}
