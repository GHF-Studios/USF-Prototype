use super::*;

/// Mutable identity registry for authored cube realizations and charts.
/// View-resident surface patches live separately and never enter this registry.
#[derive(Clone, Debug)]
pub(super) struct CubeRuntimeTopology {
    charts: BTreeMap<SpatialChartId, RuntimeCubeChart>,
    chart_by_realization: BTreeMap<RealizationId, SpatialChartId>,
    next_realization_id: u64,
    next_realization_chart_id: Option<u64>,
}

/// Runtime chart record derived from accepted geometry realizations. It is
/// registry state, not an independently authored geometry definition.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct RuntimeCubeChart {
    pub(super) id: SpatialChartId,
    pub(super) scale: PocScale,
    pub(super) name: String,
    pub(super) local_center: [f64; 3],
    pub(super) local_half_extent: [f64; 3],
}

impl CubeRuntimeTopology {
    pub(super) fn from_content(content: &CubeContent) -> Self {
        Self {
            charts: BTreeMap::from([(
                content.root.procedure.chart_id,
                RuntimeCubeChart {
                    id: content.root.procedure.chart_id,
                    scale: content.root.scale,
                    name: content.root.name.clone(),
                    local_center: content.root.procedure.center,
                    local_half_extent: content.root.procedure.half_extent,
                },
            )]),
            chart_by_realization: BTreeMap::from([(
                content.root.id,
                content.root.procedure.chart_id,
            )]),
            next_realization_id: content.root.id.get().saturating_add(1),
            next_realization_chart_id: content.root.procedure.chart_id.get().checked_add(1),
        }
    }

    pub(super) fn charts(&self) -> impl Iterator<Item = &RuntimeCubeChart> {
        self.charts.values()
    }

    pub(super) fn chart_scale(&self, chart: SpatialChartId) -> Option<PocScale> {
        self.charts.get(&chart).map(|definition| definition.scale)
    }

    pub(super) fn allocate_realization_id(&mut self) -> Result<RealizationId, RuntimeError> {
        let id = RealizationId::new(self.next_realization_id);
        self.next_realization_id = self
            .next_realization_id
            .checked_add(1)
            .ok_or_else(|| RuntimeError("realization ID space exhausted".into()))?;
        Ok(id)
    }

    /// Canonical realization charts are restricted to the lower ID range;
    /// view-resident surface patches own the upper range independently.
    pub(super) fn allocate_realization_chart_id(&mut self) -> Result<SpatialChartId, RuntimeError> {
        let id = self
            .next_realization_chart_id
            .ok_or_else(|| RuntimeError("spatial chart ID space exhausted".into()))?;
        if id >= crate::usf_content::geometry_content::CANONICAL_CHART_ID_LIMIT {
            return Err(RuntimeError(
                "canonical spatial chart ID space exhausted".into(),
            ));
        }
        self.next_realization_chart_id = id.checked_add(1);
        Ok(SpatialChartId::new(id))
    }

    pub(super) fn register_realization_chart(
        &mut self,
        realization: RealizationId,
        chart: RuntimeCubeChart,
    ) {
        self.chart_by_realization.insert(realization, chart.id);
        self.charts.insert(chart.id, chart);
    }

    pub(super) fn update_realization_bounds(
        &mut self,
        realization: RealizationId,
        expected_chart: SpatialChartId,
        center: [f64; 3],
        half_extent: [f64; 3],
    ) -> bool {
        if self.chart_by_realization.get(&realization) != Some(&expected_chart) {
            return false;
        }
        let Some(chart) = self.charts.get_mut(&expected_chart) else {
            return false;
        };
        chart.local_center = center;
        chart.local_half_extent = half_extent;
        true
    }

    pub(super) fn remove_realizations(&mut self, removed: &BTreeSet<RealizationId>) {
        for id in removed {
            if let Some(chart) = self.chart_by_realization.remove(id) {
                self.charts.remove(&chart);
            }
        }
    }
}
