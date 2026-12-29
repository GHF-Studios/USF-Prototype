use std::{collections::BTreeSet, sync::Arc};

use super::super::topology::CubeRuntimeTopology;
use super::index::CubeViewIndex;
use super::realization::StreamCandidate;
use super::schedule::{CubeGenerationSchedule, StreamScheduleInput, StreamScheduleOutput};
use super::state::{
    CubeGenerationState, CubePresentationState, PendingViewService, ViewServiceKey,
};
use crate::runtime::PocUniverseState;
use crate::usf_content::scales::PocScale;
use usf_core::{
    RealizationId, SpatialChartId,
    runtime::{ObservationContext, RuntimeError, ScaleSelection},
};

pub(crate) fn service_view(
    state: &mut PocUniverseState,
    context: &ObservationContext,
) -> Result<bool, RuntimeError> {
    state.service_generation_view(context)
}

impl PocUniverseState {
    pub(in crate::runtime::poc_universe_state::geometry_runtime) fn invalidate_view_service(
        &mut self,
    ) {
        if let Some(mut presentation) = self
            .app
            .world_mut()
            .get_resource_mut::<CubePresentationState>()
        {
            presentation.pending_view_service = None;
            presentation.last_view_service = None;
        }
    }

    pub(super) fn service_generation_view(
        &mut self,
        context: &ObservationContext,
    ) -> Result<bool, RuntimeError> {
        let Some(demand) = context.view_demand.as_ref() else {
            let mut world = self.app.world_mut();
            let Some(mut streaming) = world.get_resource_mut::<CubePresentationState>() else {
                return Ok(false);
            };
            let changed = streaming.presentation_visible.take().is_some();
            streaming.pending_view_service = None;
            streaming.last_view_service = None;
            return Ok(changed);
        };
        // Invalid demand is not evidence that an empty view was requested.
        // Ignoring it here preserves the last accepted presentation set.
        if !demand.is_valid() {
            return Ok(false);
        }
        // Match the exact scale set returned by observe(): Specific is exact,
        // Default resolves through the same POC scale policy as observation;
        // All uses the view's active composite floor or the content floor.
        let requested_scale = match &context.scale {
            ScaleSelection::Specific(label) => {
                let Ok(label) = label.parse::<i32>() else {
                    return Ok(false);
                };
                Some(label)
            }
            ScaleSelection::Default => self.selected_scale(context).map(PocScale::label),
            ScaleSelection::All => match demand.scale_floor.as_deref() {
                Some(label) => {
                    let Ok(label) = label.parse::<i32>() else {
                        return Ok(false);
                    };
                    Some(label)
                }
                None => None,
            },
        };
        if requested_scale.is_some_and(|requested| {
            !self
                .definition
                .scale_domains()
                .iter()
                .any(|scale| scale.label() == requested)
        }) {
            return Ok(false);
        }
        let requested_floor = requested_scale
            .unwrap_or(self.geometry_content().generation.generation_floor.label())
            .max(self.geometry_content().generation.generation_floor.label());
        let streaming = self.generation_state();
        // A stale explicit chart anchor cannot be replaced here: its planes
        // belong to the removed chart and would be misread in another one.
        // The workbench must reframe before it can publish a fresh demand.
        let demand_anchor_exists = demand.chart_anchor.is_none_or(|id| {
            self.app
                .world()
                .get_resource::<CubeRuntimeTopology>()
                .is_some_and(|topology| topology.chart_scale(id).is_some())
        });
        if !demand_anchor_exists {
            return Ok(false);
        }
        let selected_realization = context.selected_realization.filter(|id| {
            let selected_scale = self
                .geometry_content()
                .realizations
                .iter()
                .find(|realization| realization.id == *id)
                .map(|realization| realization.scale.label())
                .or_else(|| {
                    streaming
                        .generated_realization_paths
                        .get(id)
                        .map(|path| path.parent_scale - 1)
                });
            let exists = self
                .geometry_content()
                .realizations
                .iter()
                .any(|realization| realization.id == *id)
                || streaming.generated_parent.contains_key(id);
            exists
                && selected_scale
                    .is_some_and(|scale| requested_scale.is_none_or(|requested| requested == scale))
        });
        let anchor = match demand.chart_anchor {
            Some(id) => Some(id),
            None => {
                let world = self.app.world();
                let topology = world
                    .get_resource::<CubeRuntimeTopology>()
                    .expect("cube app installs runtime topology");
                let charts = topology
                    .chart_definitions()
                    .map(|chart| (chart.id, chart.scale))
                    .collect::<Vec<_>>();
                let selected_chart =
                    selected_realization.and_then(|id| topology.chart_for_realization(id));
                selected_realization
                    .and_then(|_| selected_chart)
                    .or_else(|| {
                        charts
                            .iter()
                            .filter(|(_, scale)| {
                                requested_scale.is_none_or(|requested| scale.label() == requested)
                            })
                            .max_by_key(|(_, scale)| *scale)
                            .map(|(id, _)| *id)
                    })
                    .or_else(|| {
                        charts
                            .iter()
                            .max_by_key(|(_, scale)| *scale)
                            .map(|(id, _)| *id)
                    })
            }
        };
        drop(streaming);
        let Some(anchor) = anchor else {
            return Ok(false);
        };
        let service_key = ViewServiceKey {
            demand: demand.clone(),
            anchor,
            requested_floor,
        };
        if self
            .app
            .world()
            .get_resource::<CubePresentationState>()
            .is_some_and(|streaming| streaming.last_view_service.as_ref() == Some(&service_key))
        {
            return Ok(false);
        }
        // Bound demand transformation and child planning before building the
        // full ECS index. The schedule walks the durable inventory by cursor,
        // selecting at most one pass budget of parents without copying it.
        let streaming = self.generation_state();
        let presentation = self.presentation_state();
        let pending_for_demand = presentation
            .pending_view_service
            .as_ref()
            .filter(|pending| pending.key == service_key);
        let remaining_before_pass = pending_for_demand
            .map(|pending| pending.remaining_parents)
            .unwrap_or(streaming.expandable.len());
        // Start a new demand at its closest expandable chart ancestor. This
        // makes the active view's direct refinement responsive even when the
        // global inventory contains thousands of unrelated branches. Continue
        // the ordinary round-robin cursor once this demand has started.
        let start_after = if pending_for_demand.is_some() {
            presentation.last_scheduled_parent
        } else {
            match self.preferred_generation_parent(&streaming, anchor) {
                Some(preferred) => streaming
                    .expandable
                    .range(..preferred)
                    .next_back()
                    .map(|(&parent, _)| parent),
                None => presentation.last_scheduled_parent,
            }
        };
        self.app.insert_resource(StreamScheduleInput {
            budget: self
                .geometry_content()
                .generation
                .work_budget_per_view_pass
                .max(1),
            expandable: Arc::clone(&streaming.expandable),
            start_after,
        });
        drop(streaming);
        drop(presentation);
        self.app.run_schedule(CubeGenerationSchedule);
        let output = self
            .app
            .world()
            .get_resource::<StreamScheduleOutput>()
            .cloned()
            .unwrap_or_default();
        self.app
            .world_mut()
            .remove_resource::<StreamScheduleInput>();
        self.app
            .world_mut()
            .remove_resource::<StreamScheduleOutput>();
        let remaining_after_pass = remaining_before_pass.saturating_sub(output.tasks.len());
        if let Some(mut streaming) = self
            .app
            .world_mut()
            .get_resource_mut::<CubePresentationState>()
        {
            if let Some(last) = output.tasks.last().map(|task| task.parent) {
                streaming.last_scheduled_parent = Some(last);
            }
            streaming.pending_view_service =
                (remaining_after_pass > 0).then(|| PendingViewService {
                    key: service_key.clone(),
                    remaining_parents: remaining_after_pass,
                });
        }

        // Build the temporary lookups only when this view needs servicing.
        // The settled-view fast path above must stay cheaper than a full ECS walk.
        let mut index = CubeViewIndex::new(self);
        if !index.chart_scales.contains_key(&anchor) {
            return Ok(false);
        }
        let streaming = self.generation_state();
        let mut candidates = Vec::new();
        for task in output.tasks.iter().copied() {
            let Some(parent_chart) = index
                .realizations
                .get(&task.parent)
                .map(|realization| realization.chart_id)
            else {
                continue;
            };
            if let Some(task_demand) =
                self.demand_in_realization_chart(&index, demand, anchor, parent_chart)
            {
                let planned_children = self.planned_children(&index, task, &task_demand)?;
                let planned_children = planned_children
                    .into_iter()
                    .filter(|child| {
                        child.scale.label() >= requested_floor
                            && !self.generated_child_exists(
                                &streaming,
                                task.parent,
                                child.realization,
                            )
                            && !streaming.suppressed.contains(&child.realization)
                    })
                    .collect::<Vec<_>>();
                if planned_children.is_empty() {
                    continue;
                }
                candidates.push(StreamCandidate {
                    task,
                    planned_children,
                });
            }
        }
        drop(streaming);
        if candidates.is_empty() {
            let changed = self.update_visible_realizations(&index, demand, anchor, requested_floor);
            let generation_limit_reached = self.generation_limit_reached();
            if !changed && (remaining_after_pass == 0 || generation_limit_reached) {
                self.record_view_service(service_key);
            }
            return Ok(changed);
        }
        let mut changed = false;
        for candidate in &candidates {
            let expanded = self.expand_generation_task(
                &mut index,
                candidate.task,
                &candidate.planned_children,
            )?;
            changed |= expanded;
        }
        changed |= self.update_visible_realizations(&index, demand, anchor, requested_floor);
        // Cache any fully serviced no-op result, including generation-cap
        // deferral. Every accepted state or visible-set mutation invalidates this
        // key, so deferred branches are reconsidered when capacity can change.
        let generation_limit_reached = self.generation_limit_reached();
        if !changed && (remaining_after_pass == 0 || generation_limit_reached) {
            self.record_view_service(service_key);
        }
        Ok(changed)
    }

    fn preferred_generation_parent(
        &self,
        streaming: &CubeGenerationState,
        anchor: SpatialChartId,
    ) -> Option<RealizationId> {
        let mut current = anchor;
        let mut visited = BTreeSet::new();
        while visited.insert(current) {
            if let Some(parent) = streaming
                .expandable
                .keys()
                .find(|realization| {
                    self.app
                        .world()
                        .get_resource::<CubeRuntimeTopology>()
                        .and_then(|topology| topology.chart_for_realization(**realization))
                        == Some(current)
                })
                .copied()
            {
                return Some(parent);
            }
            let world = self.app.world();
            let mapping = world
                .get_resource::<CubeRuntimeTopology>()
                .expect("cube app installs runtime topology")
                .spatial_chart_mappings()
                .iter()
                .find(|mapping| mapping.source == current)?;
            current = mapping.target;
        }
        None
    }

    fn generation_limit_reached(&self) -> bool {
        self.app
            .world()
            .get_resource::<CubeGenerationState>()
            .is_some_and(|generation| {
                generation.generated_parent.len()
                    >= self
                        .geometry_content()
                        .generation
                        .max_generated_realizations
            })
    }

    fn record_view_service(&mut self, key: ViewServiceKey) {
        if let Some(mut presentation) = self
            .app
            .world_mut()
            .get_resource_mut::<CubePresentationState>()
        {
            presentation.pending_view_service = None;
            presentation.last_view_service = Some(key);
        }
    }
}
