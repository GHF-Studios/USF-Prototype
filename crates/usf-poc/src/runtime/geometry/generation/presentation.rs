use std::{collections::BTreeSet, sync::Arc};

use super::super::PocUniverseState;
use super::index::CubeViewIndex;
use super::state::CubePresentationState;
use usf_core::{RealizationId, SpatialChartId, runtime::ViewDemand};

impl PocUniverseState {
    fn local_bounds(
        &self,
        index: &CubeViewIndex,
        id: RealizationId,
    ) -> Option<([f64; 3], [f64; 3])> {
        let procedure = index.procedures.get(&id)?;
        Some((procedure.center, procedure.half_extent))
    }

    /// Select which canonical geometry is needed for this view. This updates
    /// only the observation projection; it never creates or removes world facts.
    pub(super) fn update_visible_realizations(
        &mut self,
        index: &CubeViewIndex,
        demand: &ViewDemand,
        anchor: SpatialChartId,
        requested_floor: i32,
    ) -> bool {
        let visible_candidates = index.realizations.keys().copied().collect::<Vec<_>>();
        let mut visible = BTreeSet::new();

        // Keep the active chart and its authored ancestry available as context.
        let mut ancestor = anchor;
        let mut visited = BTreeSet::new();
        while visited.insert(ancestor) {
            if let Some(realizations) = index.realizations_by_chart.get(&ancestor) {
                visible.extend(realizations.iter().copied());
            }
            let Some(mapping) = index.mappings.get(&ancestor) else {
                break;
            };
            ancestor = mapping.target;
        }

        for id in &visible_candidates {
            let Some(target_chart) = index.realizations.get(id).map(|item| item.chart_id) else {
                continue;
            };
            let (Some(local_demand), Some((center, half_extent))) = (
                self.demand_in_realization_chart(index, demand, anchor, target_chart),
                self.local_bounds(index, *id),
            ) else {
                continue;
            };
            let is_at_or_above_floor = index
                .realizations
                .get(id)
                .is_some_and(|realization| realization.scale.label() >= requested_floor);
            if is_at_or_above_floor
                && self
                    .geometry_content()
                    .generation
                    .kernel
                    .is_some_and(|kernel| {
                        kernel.region_is_demanded_in_chart(&local_demand, center, half_extent)
                    })
            {
                visible.insert(*id);
                let mut cursor = target_chart;
                while cursor != anchor {
                    if let Some(realizations) = index.realizations_by_chart.get(&cursor) {
                        visible.extend(realizations.iter().copied());
                    }
                    let Some(mapping) = index.mappings.get(&cursor) else {
                        break;
                    };
                    cursor = mapping.target;
                }
            }
        }

        let mut world = self.app.world_mut();
        let mut streaming = world
            .get_resource_mut::<CubePresentationState>()
            .expect("cube app installs its generation state resource");
        let next = Arc::new(visible);
        let changed = streaming
            .presentation_visible
            .as_ref()
            .is_none_or(|current| current.as_ref() != next.as_ref());
        if changed {
            streaming.presentation_visible = Some(next);
        }
        changed
    }
}
