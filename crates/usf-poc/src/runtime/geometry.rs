//! Runtime integration for geometry content in the POC Universe.
//!
//! This path deliberately uses the same USF App, ECS, and observation
//! contracts as the gravity content, while installing no gravity machinery.
use super::PocUniverseState;
use std::collections::{BTreeMap, BTreeSet};

#[path = "geometry/surface_chunks.rs"]
pub(crate) mod surface_chunks;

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
use topology::{CubeChartIds, CubeRuntimeTopology};

#[path = "geometry/commands.rs"]
pub(crate) mod commands;
#[path = "geometry/observation.rs"]
pub(crate) mod observation;
use field_sampling::parse_scale;
use observation::{field_entity, logical_phenomenon_entity, realization_entity, semantic_entity};

use usf_core::{
    field::{Field, FieldId, FieldInstance},
    phenomenon::{PhenomenonId, RealizationId, SpatialChartId},
    runtime::{
        FieldContributionSnapshot, FieldProcedureSnapshot, FieldSampleContext, FieldSnapshot,
        InspectableValue, ObservationContext, PhenomenonPropertySnapshot, PhenomenonSnapshot,
        RuntimeCommand, RuntimeCommandOutcome, RuntimeError, ScaleSelection, SemanticStateSnapshot,
        SemanticSubjectSnapshot, SpatialExtent, SpatialGeometrySnapshot, UniverseSnapshot,
    },
    Classifier,
};
use usf_ecs::{
    semantic::{AcceptedSemanticState, FieldRepresentation, Phenomenon},
    TableStorage, WorldRef,
};

use crate::usf_content::{
    classifiers::boxes::BoxClassifier,
    fields::boxes::{BoxAddress, BoxField, BoxProcedure},
    phenomena::cube::{
        self, Cube, CubeName, CubeRealization, CubeRealizationName, GeometryMesh,
        RealizationSubject,
    },
    scenarios::cubes::CubeContent,
    semantic_states::solid_geometry::{self, SolidGeometry, SolidGeometryState},
    universes::poc::{PocScale, PocScaleDomain, PocScaleMembership},
};

/// Runtime chart record derived from accepted geometry realizations. It is
/// registry state, not an independently authored geometry definition.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct RuntimeCubeChart {
    id: SpatialChartId,
    scale: PocScale,
    name: String,
    local_center: [f64; 3],
    local_half_extent: [f64; 3],
}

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
    phenomenon: PhenomenonId,
    mut classifier: BoxClassifier,
    procedure: &BoxProcedure,
) -> (
    CubeRealization,
    solid_geometry::SolidGeometryState,
    CubeRealizationName,
    GeometryMesh,
) {
    let accepted = classifier.classify(procedure);
    let (name, mesh) = cube::manifestation(name, accepted.state());
    let realization = CubeRealization {
        id: realization,
        phenomenon,
        chart_id: procedure.chart_id,
        scale,
        procedure_id: procedure.id.clone(),
    };
    (realization, accepted, name, mesh)
}

fn classify_box_procedure(
    mut classifier: BoxClassifier,
    procedure: &BoxProcedure,
) -> SolidGeometryState {
    classifier.classify(procedure)
}
