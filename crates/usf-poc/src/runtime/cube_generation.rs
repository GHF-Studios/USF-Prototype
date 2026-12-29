use std::collections::{BTreeMap, BTreeSet, VecDeque};

use super::*;
use usf_app::{exclusive_system, App, Schedule};
use usf_core::runtime::ViewDemand;
use usf_ecs::{ScheduleLabel, WorldMut};

#[derive(Clone, Copy, Debug)]
pub(super) struct GenerationTask {
    pub parent: RealizationId,
    pub depth: usize,
}

/// Persistent residency bookkeeping belongs to the Bevy-backed POC world.
/// View demand can rebuild this state after reset; it is not simulation time.
#[derive(Clone, Debug, Default)]
pub(super) struct CubeStreamingState {
    pub frontier: VecDeque<GenerationTask>,
    pub expandable: BTreeSet<RealizationId>,
    /// Generated resident child → owning generation parent.
    pub generated_parent: BTreeMap<RealizationId, RealizationId>,
    /// Runtime-edited generated realizations stay resident so moving the view
    /// cannot silently discard accepted edits.
    pub pinned: BTreeSet<RealizationId>,
    /// Round-robin position for bounded view servicing. This is scheduling
    /// state, not simulation state or a change to the tick schedule.
    last_scheduled_parent: Option<RealizationId>,
    pub(super) last_view_service: Option<ViewServiceKey>,
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct ViewServiceKey {
    demand: ViewDemand,
    anchor: RealizationId,
    requested_floor: i32,
}

impl CubeStreamingState {
    pub fn from_definition(definition: &CubeUniverseDefinition) -> Self {
        let frontier = initial_generation_frontier(definition);
        let expandable = frontier.iter().map(|task| task.parent).collect();
        Self {
            frontier,
            expandable,
            generated_parent: BTreeMap::new(),
            pinned: BTreeSet::new(),
            last_scheduled_parent: None,
            last_view_service: None,
        }
    }
}

#[derive(Clone, Debug)]
struct StreamCandidate {
    task: GenerationTask,
    demanded_child_keys: Vec<u8>,
}

#[derive(Clone, Debug)]
struct PlannedChild {
    key: u8,
    scale: PocScale,
    phenomenon: PhenomenonId,
    realization: RealizationId,
    local_center: [f64; 3],
    local_half_extent: [f64; 3],
    region_in_parent: crate::usf_content::universes::cubes::ScaleRegion,
    relation: CubePhenomenonRelationKind,
}

#[derive(Clone, Debug)]
struct StreamScheduleInput {
    budget: usize,
    candidates: Vec<StreamCandidate>,
    start_after: Option<RealizationId>,
}

#[derive(Clone, Debug, Default)]
struct StreamScheduleOutput(Vec<StreamCandidate>);

#[derive(Clone, Debug, PartialEq, Eq, Hash, ScheduleLabel)]
struct CubeStreamingSchedule;

pub(super) fn register_streaming_schedule(app: &mut App) {
    let mut schedule = Schedule::new(CubeStreamingSchedule);
    schedule.add_systems(exclusive_system(select_visible_generation));
    app.add_schedule(schedule);
}

fn select_visible_generation(world: &mut WorldMut<'_>) {
    let Some(input) = world.get_resource::<StreamScheduleInput>().cloned() else {
        return;
    };
    let candidates = input
        .candidates
        .into_iter()
        .filter(|candidate| !candidate.demanded_child_keys.is_empty())
        .collect::<Vec<_>>();
    let split = input
        .start_after
        .and_then(|last| {
            candidates
                .iter()
                .position(|candidate| candidate.task.parent > last)
        })
        .unwrap_or(0);
    let selected = candidates
        .iter()
        .skip(split)
        .chain(candidates.iter().take(split))
        .take(input.budget)
        .cloned()
        .collect();
    world.insert_resource(StreamScheduleOutput(selected));
}

fn transform_planes_to_parent(
    planes: [[f64; 4]; 6],
    mapping: &CubeSpatialChartMapping,
    source: &BoxProcedure,
) -> Option<[[f64; 4]; 6]> {
    let region = mapping.source_region_in_target;
    let ratio = std::array::from_fn::<_, 3, _>(|axis| {
        region.half_extent_in_target[axis] / source.half_extent[axis]
    });
    if ratio
        .iter()
        .any(|value| !value.is_finite() || *value <= 0.0)
    {
        return None;
    }
    Some(std::array::from_fn(|index| {
        let normal = std::array::from_fn::<_, 3, _>(|target_axis| {
            (0..3)
                .map(|source_axis| {
                    region.basis_in_target[target_axis][source_axis] * planes[index][source_axis]
                        / ratio[source_axis]
                })
                .sum::<f64>()
        });
        normalize_plane([
            normal[0],
            normal[1],
            normal[2],
            planes[index][3]
                + dot(
                    [planes[index][0], planes[index][1], planes[index][2]],
                    source.center,
                )
                - dot(normal, region.center_in_target),
        ])
    }))
}

fn transform_planes_to_child(
    planes: [[f64; 4]; 6],
    mapping: &CubeSpatialChartMapping,
    source: &BoxProcedure,
) -> Option<[[f64; 4]; 6]> {
    let region = mapping.source_region_in_target;
    let ratio = std::array::from_fn::<_, 3, _>(|axis| {
        region.half_extent_in_target[axis] / source.half_extent[axis]
    });
    if ratio
        .iter()
        .any(|value| !value.is_finite() || *value <= 0.0)
    {
        return None;
    }
    Some(std::array::from_fn(|index| {
        let normal = std::array::from_fn::<_, 3, _>(|source_axis| {
            ratio[source_axis]
                * (0..3)
                    .map(|target_axis| {
                        region.basis_in_target[target_axis][source_axis]
                            * planes[index][target_axis]
                    })
                    .sum::<f64>()
        });
        normalize_plane([
            normal[0],
            normal[1],
            normal[2],
            dot(
                [planes[index][0], planes[index][1], planes[index][2]],
                region.center_in_target,
            ) + planes[index][3]
                - dot(normal, source.center),
        ])
    }))
}

fn normalize_plane(plane: [f64; 4]) -> [f64; 4] {
    let length = plane[0].hypot(plane[1]).hypot(plane[2]);
    if length.is_finite() && length > f64::EPSILON {
        plane.map(|component| component / length)
    } else {
        plane
    }
}

fn dot(left: [f64; 3], right: [f64; 3]) -> f64 {
    left[0] * right[0] + left[1] * right[1] + left[2] * right[2]
}

pub(super) fn initial_generation_frontier(
    definition: &CubeUniverseDefinition,
) -> VecDeque<GenerationTask> {
    let mut frontier = VecDeque::new();
    if definition.generation.generation_depth == 0 {
        return frontier;
    }
    if definition
        .realizations
        .iter()
        .any(|item| item.id == definition.generation.root_realization)
    {
        frontier.push_back(GenerationTask {
            parent: definition.generation.root_realization,
            depth: 0,
        });
    }
    frontier
}

fn generated_path_id(
    seed: u64,
    parent_path: u64,
    parent_scale: i32,
    face: u64,
    domain: u64,
) -> u64 {
    let mut value = seed ^ domain.rotate_left(17) ^ parent_path.rotate_left(31);
    value ^= (parent_scale as i64 as u64).rotate_left(11);
    value = value.wrapping_add(face.wrapping_mul(0x9e37_79b9_7f4a_7c15));
    value ^= value >> 30;
    value = value.wrapping_mul(0xbf58_476d_1ce4_e5b9);
    value ^= value >> 27;
    value = value.wrapping_mul(0x94d0_49bb_1331_11eb);
    value ^= value >> 31;
    (1_u64 << 62) | (value & ((1_u64 << 62) - 1))
}

impl CubeUniverseState {
    pub(super) fn service_generation_view(
        &mut self,
        context: &ObservationContext,
    ) -> Result<bool, RuntimeError> {
        let Some(demand) = context.view_demand.as_ref() else {
            return Ok(false);
        };
        // Invalid demand is not evidence that an empty view was requested.
        // Ignoring it here prevents malformed planes from unloading residency.
        if !demand.is_valid() {
            return Ok(false);
        }
        // The view names the finest chart it is currently asking content to
        // realize. A single-scale view must not quietly generate detail below
        // that chart; `All` can request the complete content floor explicitly.
        let requested_floor = match demand.scale_floor.as_deref() {
            Some(label) => {
                let Ok(label) = label.parse::<i32>() else {
                    return Ok(false);
                };
                if !self
                    .definition
                    .scales
                    .iter()
                    .any(|scale| scale.scale.label() == label)
                {
                    return Ok(false);
                }
                label.max(self.definition.generation.generation_floor.label())
            }
            None => self.definition.generation.generation_floor.label(),
        };
        let requested_scale = context
            .scale
            .specific()
            .and_then(|label| label.parse::<i32>().ok());
        // A tab can retain an anchor after an explicit removal. Its planes are
        // still expressed in that chart, so reinterpreting them in a fallback
        // chart would silently stream the wrong region. Normal eviction pins
        // this anchor; external removal waits for the workbench to publish a
        // fresh demand in a live chart.
        let anchor = match demand.chart_anchor {
            Some(id) if realization_entity(&self.app.world(), id).is_some() => Some(id),
            Some(_) => return Ok(false),
            None => context
                .selected_realization
                .filter(|id| realization_entity(&self.app.world(), *id).is_some())
                .or_else(|| {
                    self.definition
                        .realizations
                        .iter()
                        .filter(|item| {
                            requested_scale.is_none_or(|scale| item.scale.label() == scale)
                        })
                        .max_by_key(|item| item.scale)
                        .map(|item| item.id)
                        .filter(|id| realization_entity(&self.app.world(), *id).is_some())
                })
                .or_else(|| {
                    self.definition
                        .realizations
                        .iter()
                        .max_by_key(|item| item.scale)
                        .map(|item| item.id)
                        .filter(|id| realization_entity(&self.app.world(), *id).is_some())
                }),
        };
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
            .get_resource::<CubeStreamingState>()
            .is_some_and(|streaming| streaming.last_view_service.as_ref() == Some(&service_key))
        {
            return Ok(false);
        }
        let streaming = self.streaming_state();
        let mut candidates = Vec::new();
        for task in streaming.frontier.iter().copied() {
            if let Some(task_demand) = self.demand_in_realization_chart(demand, anchor, task.parent)
            {
                let demanded_child_keys = self
                    .planned_children(task)?
                    .into_iter()
                    .filter(|child| {
                        child.scale.label() >= requested_floor
                            && !self.generated_child_exists(
                                &streaming,
                                task.parent,
                                child.realization,
                            )
                            && self.definition.region_is_demanded(
                                &task_demand,
                                child.region_in_parent.center_in_target,
                                child.region_in_parent.half_extent_in_target,
                            )
                    })
                    .map(|child| child.key)
                    .collect::<Vec<_>>();
                if demanded_child_keys.is_empty() {
                    continue;
                }
                candidates.push(StreamCandidate {
                    task,
                    demanded_child_keys,
                });
            }
        }
        let candidate_count = candidates.len();
        let start_after = streaming.last_scheduled_parent;
        candidates.sort_by_key(|candidate| candidate.task.parent);
        self.app.insert_resource(StreamScheduleInput {
            budget: self.definition.generation.work_budget_per_view_pass.max(1),
            candidates,
            start_after,
        });
        self.app.run_schedule(CubeStreamingSchedule);
        let selected = self
            .app
            .world()
            .get_resource::<StreamScheduleOutput>()
            .cloned()
            .unwrap_or_default()
            .0;
        self.app
            .world_mut()
            .remove_resource::<StreamScheduleInput>();
        self.app
            .world_mut()
            .remove_resource::<StreamScheduleOutput>();
        if let Some(last) = selected.last().map(|candidate| candidate.task.parent) {
            if let Some(mut streaming) = self
                .app
                .world_mut()
                .get_resource_mut::<CubeStreamingState>()
            {
                streaming.last_scheduled_parent = Some(last);
            }
        }
        if selected.is_empty() {
            let changed = self.unload_outside_view(demand, anchor, requested_floor)?;
            if !changed && candidate_count == 0 {
                self.record_view_service(service_key);
            }
            return Ok(changed);
        }
        let mut changed = false;
        for candidate in &selected {
            let (expanded, has_unseen_children) =
                self.expand_generation_task(candidate.task, &candidate.demanded_child_keys)?;
            changed |= expanded;
            if !has_unseen_children {
                self.remove_generation_task(candidate.task.parent);
            }
        }
        changed |= self.unload_outside_view(demand, anchor, requested_floor)?;
        // A selected task can be blocked by frontier capacity while later
        // visible candidates in the queue could still complete and free it.
        // Do not cache that view as settled until every current candidate got
        // a turn; otherwise the same demand would permanently strand work.
        if !changed && candidate_count <= selected.len() {
            self.record_view_service(service_key);
        }
        Ok(changed)
    }

    fn record_view_service(&mut self, key: ViewServiceKey) {
        if let Some(mut streaming) = self
            .app
            .world_mut()
            .get_resource_mut::<CubeStreamingState>()
        {
            streaming.last_view_service = Some(key);
        }
    }

    fn unload_outside_view(
        &mut self,
        demand: &ViewDemand,
        anchor: RealizationId,
        requested_floor: i32,
    ) -> Result<bool, RuntimeError> {
        let streaming = self.streaming_state();
        let loaded = streaming
            .generated_parent
            .keys()
            .copied()
            .collect::<Vec<_>>();
        let mut keep = BTreeSet::new();
        // Preserve the active chart and its authored ancestry even when the
        // camera's local frustum happens to lie outside their local geometry.
        let mut pinned = anchor;
        let mut visited = BTreeSet::new();
        while visited.insert(pinned) {
            keep.insert(pinned);
            let Some(mapping) = self
                .spatial_chart_mappings
                .iter()
                .find(|item| item.source == pinned)
            else {
                break;
            };
            pinned = mapping.target;
        }
        for id in &loaded {
            if streaming.pinned.contains(id) {
                let mut cursor = *id;
                keep.insert(cursor);
                while cursor != anchor {
                    let Some(mapping) = self
                        .spatial_chart_mappings
                        .iter()
                        .find(|mapping| mapping.source == cursor)
                    else {
                        break;
                    };
                    cursor = mapping.target;
                    keep.insert(cursor);
                }
                continue;
            }
            let (Some(local_demand), Some((center, half_extent))) = (
                self.demand_in_realization_chart(demand, anchor, *id),
                self.local_bounds(*id),
            ) else {
                continue;
            };
            let is_at_or_above_floor = realization_entity(&self.app.world(), *id)
                .and_then(|entity| {
                    self.app
                        .world()
                        .entity(entity)
                        .get::<CubeRealization, TableStorage>()
                        .map(|realization| realization.scale.label() >= requested_floor)
                })
                .unwrap_or(false);
            if is_at_or_above_floor
                && self
                    .definition
                    .region_is_demanded(&local_demand, center, half_extent)
            {
                let mut cursor = *id;
                keep.insert(cursor);
                while cursor != anchor {
                    let Some(mapping) = self
                        .spatial_chart_mappings
                        .iter()
                        .find(|item| item.source == cursor)
                    else {
                        break;
                    };
                    cursor = mapping.target;
                    keep.insert(cursor);
                }
            }
        }
        let stale = loaded
            .into_iter()
            .filter(|id| {
                !keep.contains(id)
                    && self
                        .demand_in_realization_chart(demand, anchor, *id)
                        .is_some()
            })
            .collect::<BTreeSet<_>>();
        let roots = stale
            .iter()
            .copied()
            .filter(|id| {
                self.spatial_chart_mappings
                    .iter()
                    .find(|mapping| mapping.source == *id)
                    .is_none_or(|mapping| !stale.contains(&mapping.target))
            })
            .collect::<Vec<_>>();
        let mut removed_any = false;
        for id in roots {
            let parent = self
                .spatial_chart_mappings
                .iter()
                .find(|mapping| mapping.source == id)
                .map(|mapping| mapping.target);
            if let Some(parent) = parent {
                if !self.requeue_expandable_parent(parent)? {
                    // Keep the resident subtree until its owner can be put
                    // back on the bounded work frontier.
                    continue;
                }
            }
            self.remove_realization(id)?;
            removed_any = true;
        }
        Ok(removed_any)
    }

    pub(super) fn requeue_expandable_parent(
        &mut self,
        parent: RealizationId,
    ) -> Result<bool, RuntimeError> {
        let mut streaming = self.streaming_state();
        if !streaming.expandable.contains(&parent)
            || streaming.frontier.iter().any(|task| task.parent == parent)
        {
            return Ok(true);
        }
        let entity = realization_entity(&self.app.world(), parent)
            .ok_or_else(|| RuntimeError("streaming parent disappeared during eviction".into()))?;
        let scale = self
            .app
            .world()
            .entity(entity)
            .get::<CubeRealization, TableStorage>()
            .expect("resolved realization entity has its component")
            .scale
            .label();
        let start_scale = self.definition.generation.generation_floor.label()
            + self.definition.generation.generation_depth as i32;
        let depth = usize::try_from(start_scale - scale)
            .map_err(|_| RuntimeError("streaming parent is finer than its root".into()))?;
        if depth >= self.definition.generation.generation_depth {
            return Ok(true);
        }
        if streaming.frontier.len() >= self.definition.generation.max_frontier {
            return Ok(false);
        }
        streaming
            .frontier
            .push_front(GenerationTask { parent, depth });
        self.set_streaming_state(streaming);
        Ok(true)
    }

    fn remove_generation_task(&mut self, parent: RealizationId) {
        let mut streaming = self.streaming_state();
        streaming.frontier.retain(|task| task.parent != parent);
        self.set_streaming_state(streaming);
    }

    fn generated_child_exists(
        &self,
        streaming: &CubeStreamingState,
        parent: RealizationId,
        child: RealizationId,
    ) -> bool {
        streaming.generated_parent.get(&child) == Some(&parent)
    }

    fn local_bounds(&self, id: RealizationId) -> Option<([f64; 3], [f64; 3])> {
        let entity = realization_entity(&self.app.world(), id)?;
        let realization = self
            .app
            .world()
            .entity(entity)
            .get::<CubeRealization, TableStorage>()?
            .clone();
        let field = field_instance(self.app.world(), realization.scale)?;
        let procedure = field
            .procedures()
            .find(|procedure| procedure.id == realization.procedure_id)?;
        Some((procedure.center, procedure.half_extent))
    }

    fn demand_in_realization_chart(
        &self,
        demand: &ViewDemand,
        anchor: RealizationId,
        target: RealizationId,
    ) -> Option<ViewDemand> {
        if anchor == target {
            return Some(ViewDemand {
                chart_anchor: Some(target),
                ..demand.clone()
            });
        }
        let anchor_path = self.ancestor_mappings(anchor);
        let target_path = self.ancestor_mappings(target);
        let anchor_ancestors = std::iter::once(anchor)
            .chain(anchor_path.iter().map(|mapping| mapping.target))
            .collect::<Vec<_>>();
        let target_ancestors = std::iter::once(target)
            .chain(target_path.iter().map(|mapping| mapping.target))
            .collect::<Vec<_>>();
        let (anchor_to_common, target_to_common) =
            anchor_ancestors
                .iter()
                .enumerate()
                .find_map(|(anchor_index, ancestor)| {
                    target_ancestors
                        .iter()
                        .position(|candidate| candidate == ancestor)
                        .map(|target_index| (anchor_index, target_index))
                })?;
        let mut planes = demand.planes;
        for mapping in anchor_path.iter().take(anchor_to_common) {
            let procedure = self.procedure(mapping.source)?;
            planes = transform_planes_to_parent(planes, mapping, &procedure)?;
        }
        for mapping in target_path.iter().take(target_to_common).rev() {
            let procedure = self.procedure(mapping.source)?;
            planes = transform_planes_to_child(planes, &mapping, &procedure)?;
        }
        Some(ViewDemand {
            chart_anchor: Some(target),
            planes,
            ..demand.clone()
        })
    }

    fn ancestor_mappings(&self, from: RealizationId) -> Vec<CubeSpatialChartMapping> {
        let mut path = Vec::new();
        let mut current = from;
        let mut visited = BTreeSet::new();
        while visited.insert(current) {
            let Some(mapping) = self
                .spatial_chart_mappings
                .iter()
                .find(|mapping| mapping.source == current)
                .cloned()
            else {
                break;
            };
            current = mapping.target;
            path.push(mapping);
        }
        path
    }

    fn procedure(&self, id: RealizationId) -> Option<BoxProcedure> {
        let entity = realization_entity(&self.app.world(), id)?;
        let realization = self
            .app
            .world()
            .entity(entity)
            .get::<CubeRealization, TableStorage>()?
            .clone();
        field_instance(self.app.world(), realization.scale)?
            .procedures()
            .find(|procedure| procedure.id == realization.procedure_id)
            .cloned()
    }

    fn planned_children(&self, task: GenerationTask) -> Result<Vec<PlannedChild>, RuntimeError> {
        if task.depth >= self.definition.generation.generation_depth {
            return Ok(Vec::new());
        }
        let parent_entity = realization_entity(&self.app.world(), task.parent)
            .ok_or_else(|| RuntimeError("generation frontier parent disappeared".into()))?;
        let parent = self
            .app
            .world()
            .entity(parent_entity)
            .get::<CubeRealization, TableStorage>()
            .expect("parent realization was resolved")
            .clone();
        let child_scale = PocScale::new(parent.scale.label() - 1);
        if child_scale.label() < self.definition.generation.generation_floor.label() {
            return Ok(Vec::new());
        }
        if !self
            .definition
            .scales
            .iter()
            .any(|entry| entry.scale == child_scale)
        {
            return Ok(Vec::new());
        }
        let parent_field = field_instance(self.app.world(), parent.scale)
            .ok_or_else(|| RuntimeError("generation parent Field is unavailable".into()))?;
        let parent_procedure = parent_field
            .procedures()
            .find(|procedure| procedure.id == parent.procedure_id)
            .ok_or_else(|| RuntimeError("generation parent procedure disappeared".into()))?
            .clone();
        let scale_ratio = 10_f64.powi(child_scale.label() - parent.scale.label());
        if !scale_ratio.is_finite() || scale_ratio <= 0.0 {
            return Err(RuntimeError("invalid cube face-generation output".into()));
        }
        let children = self
            .definition
            .face_children(parent_procedure.half_extent, scale_ratio);
        let mut keys = BTreeSet::new();
        if children.is_empty()
            || children
                .iter()
                .any(|child| !child.is_valid() || !keys.insert(child.key))
        {
            return Err(RuntimeError("invalid cube face-generation output".into()));
        }
        Ok(children
            .into_iter()
            .map(|child| {
                let child_key = u64::from(child.key);
                PlannedChild {
                    key: child.key,
                    scale: child_scale,
                    phenomenon: PhenomenonId::new(generated_path_id(
                        self.seed,
                        parent.id.get(),
                        parent.scale.label(),
                        child_key,
                        0x5048_454e_4f4d_454e,
                    )),
                    realization: RealizationId::new(generated_path_id(
                        self.seed,
                        parent.id.get(),
                        parent.scale.label(),
                        child_key,
                        0x5245_414c_495a_4154,
                    )),
                    local_center: child.local_center,
                    local_half_extent: child.local_half_extent,
                    region_in_parent: child.region_in_parent,
                    relation: child.relation,
                }
            })
            .collect())
    }

    fn expand_generation_task(
        &mut self,
        task: GenerationTask,
        demanded_child_keys: &[u8],
    ) -> Result<(bool, bool), RuntimeError> {
        let parent_entity = realization_entity(&self.app.world(), task.parent)
            .ok_or_else(|| RuntimeError("generation frontier parent disappeared".into()))?;
        let parent = self
            .app
            .world()
            .entity(parent_entity)
            .get::<CubeRealization, TableStorage>()
            .expect("parent realization was resolved")
            .clone();
        let children = self.planned_children(task)?;
        let child_depth = task.depth + 1;
        let existing_streaming = self.streaming_state();
        let visible_children = children
            .iter()
            .filter(|child| {
                !self.generated_child_exists(&existing_streaming, task.parent, child.realization)
                    && demanded_child_keys.contains(&child.key)
            })
            .collect::<Vec<_>>();
        let mut has_unseen_children = children.iter().any(|child| {
            !self.generated_child_exists(&existing_streaming, task.parent, child.realization)
                && !demanded_child_keys.contains(&child.key)
        });
        let mut streaming = existing_streaming;
        // The currently selected parent still occupies a frontier slot while
        // children are admitted. It may be removed after expansion, but
        // reserving its slot here keeps partial expansions within the bound.
        let child_task_capacity = self
            .definition
            .generation
            .max_frontier
            .saturating_sub(streaming.frontier.len());
        let mut remaining_child_tasks = child_task_capacity;
        let mut admitted_children = Vec::with_capacity(visible_children.len());
        for child in visible_children {
            if child_depth < self.definition.generation.generation_depth {
                if remaining_child_tasks == 0 {
                    has_unseen_children = true;
                    continue;
                }
                remaining_child_tasks -= 1;
            }
            admitted_children.push(child);
        }
        let visible_children = admitted_children;
        let expanded_any = !visible_children.is_empty();
        if !visible_children.is_empty()
            && field_entity(&self.app.world(), PocScale::new(parent.scale.label() - 1)).is_none()
        {
            return Err(RuntimeError("child-scale Box Field is unavailable".into()));
        }
        let mut planned_phenomena = BTreeSet::new();
        let mut planned_realizations = BTreeSet::new();
        for child in &visible_children {
            if logical_phenomenon_entity(&self.app.world(), child.phenomenon).is_some()
                || realization_entity(&self.app.world(), child.realization).is_some()
                || !planned_phenomena.insert(child.phenomenon)
                || !planned_realizations.insert(child.realization)
                || !(BoxProcedure {
                    id: format!("cube-realization-{}", child.realization.get()),
                    phenomenon_id: child.phenomenon,
                    center: child.local_center,
                    half_extent: child.local_half_extent,
                })
                .is_valid()
            {
                return Err(RuntimeError(
                    "deterministic generation identity collision or invalid geometry".into(),
                ));
            }
        }
        for child in visible_children {
            self.add_realization_with_id(
                child.phenomenon,
                child.realization,
                PocScale::new(parent.scale.label() - 1),
                format!(
                    "S{} generated cube {} from {}",
                    parent.scale.label() - 1,
                    u64::from(child.key) + 1,
                    parent.phenomenon.get()
                ),
                child.local_center,
                child.local_half_extent,
            )?;
            let child_scale = PocScale::new(parent.scale.label() - 1);
            self.phenomenon_relations.push(CubePhenomenonRelation {
                kind: child.relation,
                source: child.phenomenon,
                target: parent.phenomenon,
                source_realization: child.realization,
                target_realization: parent.id,
                source_scale: child_scale,
                target_scale: parent.scale,
            });
            self.spatial_chart_mappings.push(CubeSpatialChartMapping {
                source: child.realization,
                target: parent.id,
                source_region_in_target: child.region_in_parent,
            });
            streaming
                .generated_parent
                .insert(child.realization, task.parent);
            if child_depth < self.definition.generation.generation_depth {
                streaming.expandable.insert(child.realization);
                if !streaming
                    .frontier
                    .iter()
                    .any(|queued| queued.parent == child.realization)
                {
                    streaming.frontier.push_back(GenerationTask {
                        parent: child.realization,
                        depth: child_depth,
                    });
                }
            }
        }
        if has_unseen_children {
            if !streaming
                .frontier
                .iter()
                .any(|queued| queued.parent == task.parent)
            {
                streaming.frontier.push_front(task);
            }
        }
        let changed = expanded_any || !has_unseen_children;
        if expanded_any || !has_unseen_children {
            self.set_streaming_state(streaming);
        }
        Ok((changed, has_unseen_children))
    }
}
