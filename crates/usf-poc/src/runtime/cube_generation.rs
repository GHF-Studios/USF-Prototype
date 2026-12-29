use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};

#[path = "cube_generation/chart.rs"]
mod chart;
#[path = "cube_generation/realization.rs"]
mod realization;
#[path = "cube_generation/residency.rs"]
mod residency;

use super::*;
use usf_app::{App, Schedule, exclusive_system};
use usf_core::runtime::ViewDemand;
use usf_ecs::{Entity, ScheduleLabel, WorldMut};

#[derive(Clone, Copy, Debug)]
pub(super) struct GenerationTask {
    pub parent: RealizationId,
    pub depth: usize,
}

/// Persistent residency bookkeeping belongs to the Bevy-backed POC world.
/// View demand can rebuild this state after reset; it is not simulation time.
#[derive(Clone, Debug, Default)]
pub(super) struct CubeStreamingState {
    /// Resident realizations that still have a content-authored refinement rule.
    /// This is durable work inventory, not a bounded queue: the per-pass schedule
    /// budget bounds how many parents are serviced at once.
    pub expandable: Arc<BTreeMap<RealizationId, usize>>,
    /// Generated resident child → owning generation parent.
    pub generated_parent: Arc<BTreeMap<RealizationId, RealizationId>>,
    /// Generated identities retain their content paths across eviction. This
    /// detects a hash collision even when the previous path is not resident.
    pub generated_realization_paths: Arc<BTreeMap<RealizationId, GeneratedPath>>,
    pub generated_phenomenon_paths: Arc<BTreeMap<PhenomenonId, GeneratedPath>>,
    /// Generated identities explicitly removed by runtime commands. This is
    /// distinct from eviction: an evicted realization may return when demanded,
    /// while an explicitly removed one stays absent for the current run.
    pub suppressed: Arc<BTreeSet<RealizationId>>,
    /// Runtime-edited generated realizations stay resident so moving the view
    /// cannot silently discard accepted edits.
    pub pinned: Arc<BTreeSet<RealizationId>>,
    /// Round-robin position for bounded view servicing. This is scheduling
    /// state, not simulation state or a change to the tick schedule.
    last_scheduled_parent: Option<RealizationId>,
    /// Progress through one demand's inventory scan. Without this, a demand
    /// with more parents than the per-pass budget could never settle: each
    /// pass would see unselected inventory and restart its no-op decision.
    pub(super) pending_view_service: Option<PendingViewService>,
    pub(super) last_view_service: Option<ViewServiceKey>,
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct ViewServiceKey {
    demand: ViewDemand,
    anchor: RealizationId,
    requested_floor: i32,
}

#[derive(Clone, Debug)]
pub(super) struct PendingViewService {
    key: ViewServiceKey,
    remaining_parents: usize,
}

impl CubeStreamingState {
    pub fn from_definition(definition: &CubeUniverseDefinition) -> Self {
        let expandable = initial_expandable_parents(definition);
        Self {
            expandable: Arc::new(expandable),
            generated_parent: Arc::default(),
            generated_realization_paths: Arc::default(),
            generated_phenomenon_paths: Arc::default(),
            suppressed: Arc::default(),
            pinned: Arc::default(),
            last_scheduled_parent: None,
            pending_view_service: None,
            last_view_service: None,
        }
    }
}

#[derive(Clone, Debug)]
struct StreamCandidate {
    task: GenerationTask,
    planned_children: Vec<PlannedChild>,
    demanded_child_keys: Vec<u8>,
}

#[derive(Clone, Debug)]
struct PlannedChild {
    key: u8,
    identity: GeneratedPath,
    scale: PocScale,
    phenomenon: PhenomenonId,
    realization: RealizationId,
    local_center: [f64; 3],
    local_half_extent: [f64; 3],
    region_in_parent: crate::usf_content::universes::cubes::ScaleRegion,
    relation: CubePhenomenonRelationKind,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct GeneratedPath {
    parent: RealizationId,
    parent_scale: i32,
    face: u8,
}

/// One ECS walk supplies the lookups used while servicing a view. Without this
/// index, each expandable parent repeatedly rescans every entity and Field.
struct CubeViewIndex {
    realizations: BTreeMap<RealizationId, CubeRealization>,
    realization_entities: BTreeMap<RealizationId, Entity>,
    logical_phenomena: BTreeSet<PhenomenonId>,
    generated_realizations: BTreeSet<RealizationId>,
    fields: BTreeMap<PocScale, Entity>,
    procedures: BTreeMap<RealizationId, BoxProcedure>,
    mappings: BTreeMap<RealizationId, CubeSpatialChartMapping>,
}

impl CubeViewIndex {
    fn new(state: &CubeUniverseState) -> Self {
        let world = state.app.world();
        let mut realizations = BTreeMap::new();
        let mut realization_entities = BTreeMap::new();
        let mut logical_phenomena = BTreeSet::new();
        let mut fields = BTreeMap::new();

        for entity in world.entities() {
            let reference = world.entity(entity);
            if let Some(realization) = reference.get::<CubeRealization, TableStorage>() {
                realizations.insert(realization.id, realization.clone());
                realization_entities.insert(realization.id, entity);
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
            realization_entities,
            logical_phenomena,
            generated_realizations: BTreeSet::new(),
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

#[derive(Clone, Debug)]
struct StreamScheduleInput {
    budget: usize,
    expandable: Arc<BTreeMap<RealizationId, usize>>,
    start_after: Option<RealizationId>,
}

#[derive(Clone, Debug, Default)]
struct StreamScheduleOutput {
    tasks: Vec<GenerationTask>,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, ScheduleLabel)]
struct CubeStreamingSchedule;

pub(super) fn register_streaming_schedule(app: &mut App) {
    let mut schedule = Schedule::new(CubeStreamingSchedule);
    schedule.add_systems(exclusive_system(select_generation_work));
    app.add_schedule(schedule);
}

fn select_generation_work(world: &mut WorldMut<'_>) {
    let Some(input) = world.get_resource::<StreamScheduleInput>().cloned() else {
        return;
    };
    let budget = input.budget.min(input.expandable.len());
    let mut tasks = Vec::with_capacity(budget);
    if let Some(cursor) = input.start_after {
        for (&parent, &depth) in input.expandable.range((
            std::ops::Bound::Excluded(cursor),
            std::ops::Bound::Unbounded,
        )) {
            if tasks.len() == budget {
                break;
            }
            tasks.push(GenerationTask { parent, depth });
        }
        for (&parent, &depth) in input.expandable.range(..=cursor) {
            if tasks.len() == budget {
                break;
            }
            tasks.push(GenerationTask { parent, depth });
        }
    } else {
        for (&parent, &depth) in input.expandable.iter().take(budget) {
            tasks.push(GenerationTask { parent, depth });
        }
    }
    world.insert_resource(StreamScheduleOutput { tasks });
}

pub(super) fn initial_expandable_parents(
    definition: &CubeUniverseDefinition,
) -> BTreeMap<RealizationId, usize> {
    let mut expandable = BTreeMap::new();
    if definition.generation.generation_depth == 0 {
        return expandable;
    }
    if definition
        .realizations
        .iter()
        .any(|item| item.id == definition.generation.root_realization)
    {
        expandable.insert(definition.generation.root_realization, 0);
    }
    expandable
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
        // Match the exact scale set returned by observe(): Specific is exact,
        // Default is the content's default (first declared) scale, and All
        // uses the view's active composite floor or the full content floor.
        let requested_scale = match &context.scale {
            ScaleSelection::Specific(label) => {
                let Ok(label) = label.parse::<i32>() else {
                    return Ok(false);
                };
                Some(label)
            }
            ScaleSelection::Default => self
                .definition
                .scales
                .first()
                .map(|entry| entry.scale.label()),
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
                .scales
                .iter()
                .any(|scale| scale.scale.label() == requested)
        }) {
            return Ok(false);
        }
        let requested_floor = requested_scale
            .unwrap_or(self.definition.generation.generation_floor.label())
            .max(self.definition.generation.generation_floor.label());
        let streaming = self.streaming_state();
        // A stale explicit chart anchor cannot be replaced here: its planes
        // belong to the removed chart and would be misread in another one.
        // The workbench must reframe before it can publish a fresh demand.
        let demand_anchor_is_resident = demand.chart_anchor.is_none_or(|id| {
            self.definition
                .realizations
                .iter()
                .any(|realization| realization.id == id)
                || streaming.generated_parent.contains_key(&id)
        });
        if !demand_anchor_is_resident {
            return Ok(false);
        }
        let selected_realization = context.selected_realization.filter(|id| {
            let selected_scale = self
                .definition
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
            let resident = self
                .definition
                .realizations
                .iter()
                .any(|realization| realization.id == *id)
                || streaming.generated_parent.contains_key(id);
            resident
                && selected_scale
                    .is_some_and(|scale| requested_scale.is_none_or(|requested| requested == scale))
        });
        let anchor = match demand.chart_anchor {
            Some(id) => Some(id),
            None => selected_realization
                .or_else(|| {
                    self.definition
                        .realizations
                        .iter()
                        .filter(|item| {
                            requested_scale.is_none_or(|scale| item.scale.label() == scale)
                        })
                        .max_by_key(|item| item.scale)
                        .map(|item| item.id)
                })
                .or_else(|| {
                    self.definition
                        .realizations
                        .iter()
                        .max_by_key(|item| item.scale)
                        .map(|item| item.id)
                }),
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
            .get_resource::<CubeStreamingState>()
            .is_some_and(|streaming| streaming.last_view_service.as_ref() == Some(&service_key))
        {
            return Ok(false);
        }
        // Bound demand transformation and child planning before building the
        // full ECS index. The schedule walks the durable inventory by cursor,
        // selecting at most one pass budget of parents without copying it.
        let streaming = self.streaming_state();
        let pending_for_demand = streaming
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
            streaming.last_scheduled_parent
        } else {
            match self.preferred_generation_parent(&streaming, anchor) {
                Some(preferred) => streaming
                    .expandable
                    .range(..preferred)
                    .next_back()
                    .map(|(&parent, _)| parent),
                None => streaming.last_scheduled_parent,
            }
        };
        self.app.insert_resource(StreamScheduleInput {
            budget: self.definition.generation.work_budget_per_view_pass.max(1),
            expandable: Arc::clone(&streaming.expandable),
            start_after,
        });
        drop(streaming);
        self.app.run_schedule(CubeStreamingSchedule);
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
            .get_resource_mut::<CubeStreamingState>()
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
        if !index.realization_entities.contains_key(&anchor) {
            return Ok(false);
        }
        let streaming = self.streaming_state();
        let mut candidates = Vec::new();
        for task in output.tasks.iter().copied() {
            if let Some(task_demand) =
                self.demand_in_realization_chart(&index, demand, anchor, task.parent)
            {
                let planned_children = self.planned_children(&index, task)?;
                let demanded_child_keys = planned_children
                    .iter()
                    .filter(|child| {
                        child.scale.label() >= requested_floor
                            && !self.generated_child_exists(
                                &streaming,
                                task.parent,
                                child.realization,
                            )
                            && !streaming.suppressed.contains(&child.realization)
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
                    planned_children,
                    demanded_child_keys,
                });
            }
        }
        drop(streaming);
        if candidates.is_empty() {
            let changed = self.unload_outside_view(&index, demand, anchor, requested_floor)?;
            let residency_is_full = self.residency_is_full();
            if !changed && (remaining_after_pass == 0 || residency_is_full) {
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
                &candidate.demanded_child_keys,
            )?;
            changed |= expanded;
        }
        changed |= self.unload_outside_view(&index, demand, anchor, requested_floor)?;
        // Cache any fully serviced no-op result, including residency-cap
        // deferral. Every accepted state/residency mutation invalidates this
        // key, so deferred branches are reconsidered when capacity can change.
        let residency_is_full = self.residency_is_full();
        if !changed && (remaining_after_pass == 0 || residency_is_full) {
            self.record_view_service(service_key);
        }
        Ok(changed)
    }

    fn preferred_generation_parent(
        &self,
        streaming: &CubeStreamingState,
        anchor: RealizationId,
    ) -> Option<RealizationId> {
        let mut current = anchor;
        let mut visited = BTreeSet::new();
        while visited.insert(current) {
            if streaming.expandable.contains_key(&current) {
                return Some(current);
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

    fn residency_is_full(&self) -> bool {
        self.app
            .world()
            .get_resource::<CubeStreamingState>()
            .is_some_and(|streaming| {
                streaming.generated_parent.len()
                    >= self.definition.generation.max_generated_realizations
            })
    }

    fn record_view_service(&mut self, key: ViewServiceKey) {
        if let Some(mut streaming) = self
            .app
            .world_mut()
            .get_resource_mut::<CubeStreamingState>()
        {
            streaming.pending_view_service = None;
            streaming.last_view_service = Some(key);
        }
    }
}
