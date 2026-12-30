use super::*;

/// Mutable identity registry for authored cube realizations and charts.
/// View-resident surface patches live separately and never enter this registry.
#[derive(Clone, Debug)]
pub(super) struct CubeRuntimeTopology {
    charts: BTreeMap<SpatialChartId, RuntimeCubeChart>,
    chart_by_realization: BTreeMap<RealizationId, SpatialChartId>,
    next_realization_id: u64,
}

/// One POC-local namespace for both accepted realization charts and temporary
/// view-resident charts. IDs are never reused when a patch leaves residency.
#[derive(Clone, Debug)]
pub(super) struct CubeChartIds {
    next: Option<u64>,
}

impl CubeChartIds {
    pub(super) fn after(chart: SpatialChartId) -> Self {
        Self {
            next: chart.get().checked_add(1),
        }
    }

    pub(super) fn allocate(&mut self) -> Result<SpatialChartId, RuntimeError> {
        let id = self
            .next
            .ok_or_else(|| RuntimeError("spatial chart ID space exhausted".into()))?;
        self.next = id.checked_add(1);
        Ok(SpatialChartId::new(id))
    }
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

    pub(super) fn register_realization_chart(
        &mut self,
        realization: RealizationId,
        chart: RuntimeCubeChart,
    ) {
        self.chart_by_realization.insert(realization, chart.id);
        self.charts.insert(chart.id, chart);
    }

    pub(super) fn remove_realizations(&mut self, removed: &BTreeSet<RealizationId>) {
        for id in removed {
            if let Some(chart) = self.chart_by_realization.remove(id) {
                self.charts.remove(&chart);
            }
        }
    }
}
