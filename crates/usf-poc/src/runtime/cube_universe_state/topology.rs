use super::*;

/// Mutable authored and generated topology for one cube runtime. Keeping links,
/// chart mappings, and identity allocation together makes the Bevy world the
/// sole owner of accepted cube topology; the definition remains startup input.
#[derive(Clone, Debug)]
pub(super) struct CubeRuntimeTopology {
    phenomenon_relations: Vec<CubePhenomenonRelation>,
    spatial_chart_mappings: Vec<CubeSpatialChartMapping>,
    next_phenomenon_id: u64,
    next_realization_id: u64,
}

impl CubeRuntimeTopology {
    pub fn from_definition(definition: &CubeUniverseDefinition) -> Self {
        Self {
            phenomenon_relations: definition.phenomenon_relations.clone(),
            spatial_chart_mappings: definition.spatial_chart_mappings.clone(),
            next_phenomenon_id: definition
                .realizations
                .iter()
                .map(|item| item.phenomenon.get())
                .max()
                .unwrap_or(0)
                .saturating_add(1),
            next_realization_id: definition
                .realizations
                .iter()
                .map(|item| item.id.get())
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

    pub fn allocate_phenomenon_id(&mut self) -> Result<PhenomenonId, RuntimeError> {
        let id = PhenomenonId::new(self.next_phenomenon_id);
        self.next_phenomenon_id = self
            .next_phenomenon_id
            .checked_add(1)
            .ok_or_else(|| RuntimeError("Phenomenon ID space exhausted".into()))?;
        Ok(id)
    }

    pub fn allocate_realization_id(&mut self) -> Result<RealizationId, RuntimeError> {
        let id = RealizationId::new(self.next_realization_id);
        self.next_realization_id = self
            .next_realization_id
            .checked_add(1)
            .ok_or_else(|| RuntimeError("realization ID space exhausted".into()))?;
        Ok(id)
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
        self.spatial_chart_mappings.retain(|mapping| {
            !removed.contains(&mapping.source) && !removed.contains(&mapping.target)
        });
        self.phenomenon_relations.retain(|relation| {
            !removed.contains(&relation.source_realization)
                && !removed.contains(&relation.target_realization)
                && !removed_logical.contains(&relation.source)
                && !removed_logical.contains(&relation.target)
        });
    }

    pub fn remove_mappings_touching(
        &mut self,
        realizations: &std::collections::BTreeSet<RealizationId>,
    ) {
        self.spatial_chart_mappings.retain(|mapping| {
            !realizations.contains(&mapping.source) && !realizations.contains(&mapping.target)
        });
    }
}
