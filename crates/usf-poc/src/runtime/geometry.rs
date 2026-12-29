//! Runtime integration for geometry content in the POC Universe.
//!
//! This path deliberately uses the same USF App, ECS, and observation
//! contracts as the gravity content, while installing no gravity machinery.
use super::PocUniverseState;
use std::collections::{BTreeMap, BTreeSet};

#[path = "geometry/generation.rs"]
pub(crate) mod generation;
use generation::{CubeGenerationState, CubePresentationState, register_generation_schedule};

#[path = "geometry/editing.rs"]
mod editing;
#[path = "geometry/field_sampling.rs"]
pub(crate) mod field_sampling;
#[path = "geometry/install.rs"]
pub(crate) mod host_install;
#[path = "geometry/materialization.rs"]
mod materialization;
#[path = "geometry/removal.rs"]
mod removal;
#[path = "geometry/topology.rs"]
mod topology;
use topology::CubeRuntimeTopology;

#[path = "geometry/commands.rs"]
pub(crate) mod commands;
#[path = "geometry/observation.rs"]
pub(crate) mod observation;
use field_sampling::parse_scale;
use observation::{field_entity, logical_phenomenon_entity, realization_entity, semantic_entity};

use usf_app::App;
use usf_core::{
    Classifier,
    field::{Field, FieldId, FieldInstance},
    phenomenon::{PhenomenonId, RealizationId, SpatialChartId},
    runtime::{
        FieldContributionSnapshot, FieldProcedureSnapshot, FieldSampleContext, FieldSnapshot,
        InspectableValue, ObservationContext, PhenomenonPropertySnapshot,
        PhenomenonRelationSnapshot, PhenomenonSnapshot, RuntimeCommand, RuntimeCommandOutcome,
        RuntimeError, ScaleObservationContext, ScaleSelection, SemanticStateSnapshot,
        SemanticSubjectSnapshot, SpatialChartMappingSnapshot, SpatialExtent,
        SpatialGeometrySnapshot, UniverseSnapshot,
    },
};
use usf_ecs::{
    TableStorage, WorldRef,
    semantic::{AcceptedSemanticState, FieldRepresentation, Phenomenon},
};

use crate::usf_content::{
    classifiers::boxes::BoxClassifier,
    fields::boxes::{BoxAddress, BoxField, BoxProcedure},
    geometry::cube_relations::{
        CubeChartDefinition, CubePhenomenonRelation, CubePhenomenonRelationKind,
        CubeSpatialChartMapping,
    },
    geometry::cubes::CubeContent,
    phenomena::cube::{
        self, Cube, CubeName, CubeRealization, CubeRealizationName, GeometryMesh,
        RealizationSubject,
    },
    semantic_states::solid_geometry::{self, SolidGeometry},
    universes::poc::{PocScale, PocScaleDomain, PocScaleMembership},
};

struct RealizationAddition {
    phenomenon: PhenomenonId,
    realization: RealizationId,
    chart_id: SpatialChartId,
    scale: PocScale,
    name: String,
    center: [f64; 3],
    half_extent: [f64; 3],
    spawn_logical: bool,
}

impl PocUniverseState {
    fn generation_state(&self) -> CubeGenerationState {
        self.app
            .world()
            .get_resource::<CubeGenerationState>()
            .cloned()
            .expect("cube app installs canonical generation state")
    }

    fn presentation_state(&self) -> CubePresentationState {
        self.app
            .world()
            .get_resource::<CubePresentationState>()
            .cloned()
            .expect("cube app installs view-service state")
    }

    fn geometry_content(&self) -> &CubeContent {
        self.definition
            .content()
            .geometry
            .as_ref()
            .expect("geometry runtime exists only when geometry content is authored")
    }

    fn selected_geometry_scale(&self, context: &ObservationContext) -> Option<PocScale> {
        self.selected_scale(context)
    }

    fn selected_geometry_scales(&self, context: &ObservationContext) -> Vec<PocScale> {
        match &context.scale {
            ScaleSelection::All => {
                let floor = context
                    .view_demand
                    .as_ref()
                    .and_then(|demand| demand.scale_floor.as_deref());
                let floor = match floor {
                    Some(label) => {
                        let Ok(floor) = label.parse::<i32>() else {
                            return Vec::new();
                        };
                        if !self
                            .definition
                            .scale_domains()
                            .iter()
                            .any(|entry| entry.label() == floor)
                        {
                            return Vec::new();
                        }
                        Some(floor)
                    }
                    None => None,
                };
                self.definition
                    .scale_domains()
                    .iter()
                    .filter(|scale| floor.is_none_or(|floor| scale.label() >= floor))
                    .copied()
                    .collect()
            }
            ScaleSelection::Default | ScaleSelection::Specific(_) => {
                self.selected_geometry_scale(context).into_iter().collect()
            }
        }
    }
}

fn prepare_cube_realization(
    realization: RealizationId,
    scale: PocScale,
    name: String,
    procedure: &BoxProcedure,
) -> (
    CubeRealization,
    solid_geometry::SolidGeometryState,
    CubeRealizationName,
    GeometryMesh,
) {
    let phenomenon = procedure.phenomenon_id;
    let accepted = classify_box_procedure(procedure);
    let semantic =
        solid_geometry::instance(phenomenon, realization, scale.label(), accepted.clone());
    let (name, mesh) = cube::manifestation(phenomenon, procedure.chart_id, name, &accepted);
    let realization = CubeRealization {
        id: realization,
        phenomenon,
        chart_id: procedure.chart_id,
        scale,
        procedure_id: procedure.id.clone(),
    };
    (realization, semantic, name, mesh)
}

fn classify_box_procedure(procedure: &BoxProcedure) -> SolidGeometry {
    BoxClassifier.classify(procedure)
}
