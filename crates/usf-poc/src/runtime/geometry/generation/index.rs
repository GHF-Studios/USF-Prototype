use std::collections::{BTreeMap, BTreeSet};

use super::super::{CubeRuntimeTopology, PocUniverseState};
use crate::usf_content::{
    fields::boxes::{BoxField, BoxProcedure},
    geometry::cube_relations::CubeSpatialChartMapping,
    phenomena::cube::{Cube, CubeRealization},
    scales::{PocScale, PocScaleMembership},
};
use usf_core::field::Field;
use usf_core::{PhenomenonId, RealizationId, SpatialChartId};
use usf_ecs::{
    Entity, TableStorage,
    semantic::{FieldRepresentation, Phenomenon},
};

/// One ECS walk supplies the lookups used while servicing a view. Without this
/// index, each expandable parent repeatedly rescans every entity and Field.
pub(crate) struct CubeViewIndex {
    pub(super) realizations: BTreeMap<RealizationId, CubeRealization>,
    pub(super) realizations_by_chart: BTreeMap<SpatialChartId, Vec<RealizationId>>,
    pub(super) chart_scales: BTreeMap<SpatialChartId, PocScale>,
    pub(super) logical_phenomena: BTreeSet<PhenomenonId>,
    pub(super) generated_realizations: BTreeSet<RealizationId>,
    pub(super) fields: BTreeMap<PocScale, Entity>,
    pub(super) procedures: BTreeMap<RealizationId, BoxProcedure>,
    pub(super) mappings: BTreeMap<SpatialChartId, CubeSpatialChartMapping>,
}

impl CubeViewIndex {
    pub(super) fn new(state: &PocUniverseState) -> Self {
        let world = state.app.world();
        let mut realizations = BTreeMap::new();
        let mut logical_phenomena = BTreeSet::new();
        let mut fields = BTreeMap::new();
        let topology = world
            .get_resource::<CubeRuntimeTopology>()
            .expect("cube app installs runtime topology");
        let chart_scales = topology
            .chart_definitions()
            .map(|chart| (chart.id, chart.scale))
            .collect::<BTreeMap<_, _>>();

        for entity in world.entities() {
            let reference = world.entity(entity);
            if let Some(realization) = reference.get::<CubeRealization, TableStorage>() {
                realizations.insert(realization.id, realization.clone());
            }
            if let Some(phenomenon) = reference.get::<Phenomenon<Cube>, TableStorage>() {
                logical_phenomena.insert(phenomenon.id());
            }
            let Some(membership) = reference.get::<PocScaleMembership, TableStorage>() else {
                continue;
            };
            if reference
                .get::<FieldRepresentation<BoxField>, TableStorage>()
                .is_none()
            {
                continue;
            }
            // Match the POC's existing scale lookup contract: the first Field
            // attached to a scale is its canonical Field. A future composition
            // with multiple same-scale Fields needs explicit ownership IDs.
            if fields.contains_key(&membership.0) {
                continue;
            }
            fields.insert(membership.0, entity);
        }

        let mut realizations_by_chart = BTreeMap::<SpatialChartId, Vec<RealizationId>>::new();
        for realization in realizations.values() {
            realizations_by_chart
                .entry(realization.chart_id)
                .or_default()
                .push(realization.id);
        }

        let mut realization_ids_by_procedure =
            BTreeMap::<PocScale, BTreeMap<String, RealizationId>>::new();
        for (&id, realization) in &realizations {
            realization_ids_by_procedure
                .entry(realization.scale)
                .or_default()
                .insert(realization.procedure_id.clone(), id);
        }
        let mut procedures = BTreeMap::new();
        for (&scale, &entity) in &fields {
            let Some(ids_by_procedure) = realization_ids_by_procedure.get(&scale) else {
                continue;
            };
            let reference = world.entity(entity);
            let field = reference
                .get::<FieldRepresentation<BoxField>, TableStorage>()
                .expect("Field entity was indexed from this World");
            for procedure in field.representation().procedures() {
                if let Some(id) = ids_by_procedure.get(&procedure.id) {
                    procedures.insert(*id, procedure.clone());
                }
            }
        }

        Self {
            realizations,
            realizations_by_chart,
            chart_scales,
            logical_phenomena,
            generated_realizations: state
                .generation_state()
                .generated_parent
                .keys()
                .copied()
                .collect(),
            fields,
            procedures,
            mappings: world
                .get_resource::<CubeRuntimeTopology>()
                .expect("cube app installs runtime topology")
                .spatial_chart_mappings()
                .iter()
                .cloned()
                .map(|mapping| (mapping.source, mapping))
                .collect(),
        }
    }
}
