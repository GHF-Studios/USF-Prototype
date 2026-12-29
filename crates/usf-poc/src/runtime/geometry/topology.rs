use super::*;

/// Mutable authored and generated topology for one cube runtime. Keeping links,
/// chart mappings, and identity allocation together makes the Bevy world the
/// sole owner of accepted cube topology; the definition remains startup input.
#[derive(Clone, Debug)]
pub(super) struct CubeRuntimeTopology {
    phenomenon_relations: Vec<CubePhenomenonRelation>,
    spatial_chart_mappings: Vec<CubeSpatialChartMapping>,
    charts: std::collections::BTreeMap<SpatialChartId, CubeChartDefinition>,
    chart_by_realization: std::collections::BTreeMap<RealizationId, SpatialChartId>,
    next_realization_id: u64,
    next_chart_id: u64,
}

impl CubeRuntimeTopology {
    pub fn from_definition(definition: &CubeContent) -> Self {
        Self {
            phenomenon_relations: definition.phenomenon_relations.clone(),
            spatial_chart_mappings: definition.spatial_chart_mappings.clone(),
            charts: definition
                .charts
                .iter()
                .cloned()
                .map(|chart| (chart.id, chart))
                .collect(),
            chart_by_realization: definition
                .realizations
                .iter()
                .map(|realization| (realization.id, realization.chart_id))
                .collect(),
            next_realization_id: definition
                .realizations
                .iter()
                .map(|item| item.id.get())
                .max()
                .unwrap_or(0)
                .saturating_add(1),
            next_chart_id: definition
                .charts
                .iter()
                .map(|chart| chart.id.get())
                .max()
                .unwrap_or(0)
                .saturating_add(1),
        }
    }

    pub fn phenomenon_relations(&self) -> &[CubePhenomenonRelation] {
        &self.phenomenon_relations
    }

    pub fn spatial_chart_mappings(&self) -> &[CubeSpatialChartMapping] {
        &self.spatial_chart_mappings
    }

    pub fn chart_definitions(&self) -> impl Iterator<Item = &CubeChartDefinition> {
        self.charts.values()
    }

    pub fn chart_for_realization(&self, realization: RealizationId) -> Option<SpatialChartId> {
        self.chart_by_realization.get(&realization).copied()
    }

    pub fn chart_scale(&self, chart: SpatialChartId) -> Option<PocScale> {
        self.charts.get(&chart).map(|definition| definition.scale)
    }

    pub fn allocate_realization_id(&mut self) -> Result<RealizationId, RuntimeError> {
        let id = RealizationId::new(self.next_realization_id);
        self.next_realization_id = self
            .next_realization_id
            .checked_add(1)
            .ok_or_else(|| RuntimeError("realization ID space exhausted".into()))?;
        Ok(id)
    }

    pub fn allocate_chart_id(&mut self) -> Result<SpatialChartId, RuntimeError> {
        let id = SpatialChartId::new(self.next_chart_id);
        self.next_chart_id = self
            .next_chart_id
            .checked_add(1)
            .ok_or_else(|| RuntimeError("spatial chart ID space exhausted".into()))?;
        Ok(id)
    }

    pub fn register_realization_chart(
        &mut self,
        realization: RealizationId,
        chart: CubeChartDefinition,
    ) {
        self.chart_by_realization.insert(realization, chart.id);
        self.charts.insert(chart.id, chart);
    }

    pub fn link_realization(
        &mut self,
        relation: CubePhenomenonRelation,
        mapping: CubeSpatialChartMapping,
    ) {
        self.phenomenon_relations.push(relation);
        self.spatial_chart_mappings.push(mapping);
    }

    pub fn remove_realizations(
        &mut self,
        removed: &std::collections::BTreeSet<RealizationId>,
        removed_logical: &std::collections::BTreeSet<PhenomenonId>,
    ) {
        for id in removed {
            self.chart_by_realization.remove(id);
        }
        self.phenomenon_relations.retain(|relation| {
            !removed.contains(&relation.source_realization)
                && !removed.contains(&relation.target_realization)
                && !removed_logical.contains(&relation.source)
                && !removed_logical.contains(&relation.target)
        });
    }
}
