use std::sync::Arc;

use super::*;

impl CubeUniverseState {
    pub(super) fn planned_children(
        &self,
        index: &CubeViewIndex,
        task: GenerationTask,
    ) -> Result<Vec<PlannedChild>, RuntimeError> {
        if task.depth >= self.definition.generation.generation_depth {
            return Ok(Vec::new());
        }
        let parent = index
            .realizations
            .get(&task.parent)
            .ok_or_else(|| RuntimeError("expandable realization disappeared".into()))?;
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
        let parent_procedure = index
            .procedures
            .get(&parent.id)
            .ok_or_else(|| RuntimeError("generation parent procedure disappeared".into()))?
            .clone();
        let scale_ratio = 10_f64.powi(child_scale.label() - parent.scale.label());
        if !scale_ratio.is_finite() || scale_ratio <= 0.0 {
            return Err(RuntimeError("invalid cube face-generation output".into()));
        }
        let children = self.definition.face_children(
            parent_procedure.center,
            parent_procedure.half_extent,
            scale_ratio,
        );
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
                    identity: GeneratedPath {
                        parent: parent.id,
                        parent_scale: parent.scale.label(),
                        face: child.key,
                    },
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

    pub(super) fn expand_generation_task(
        &mut self,
        index: &mut CubeViewIndex,
        task: GenerationTask,
        children: &[PlannedChild],
        demanded_child_keys: &[u8],
    ) -> Result<bool, RuntimeError> {
        let parent = index
            .realizations
            .get(&task.parent)
            .ok_or_else(|| RuntimeError("expandable realization disappeared".into()))?;
        let parent = parent.clone();
        let child_depth = task.depth + 1;
        let existing_streaming = self.streaming_state();
        let visible_children = children
            .iter()
            .filter(|child| {
                !self.generated_child_exists(&existing_streaming, task.parent, child.realization)
                    && demanded_child_keys.contains(&child.key)
            })
            .collect::<Vec<_>>();
        let streaming = existing_streaming;
        let mut remaining_residency = self
            .definition
            .generation
            .max_generated_realizations
            .saturating_sub(streaming.generated_parent.len());
        let mut admitted_children = Vec::with_capacity(visible_children.len());
        for child in visible_children {
            if remaining_residency == 0 {
                continue;
            }
            remaining_residency -= 1;
            admitted_children.push(child);
        }
        let visible_children = admitted_children;
        let expanded_any = !visible_children.is_empty();
        let child_scale = PocScale::new(parent.scale.label() - 1);
        let child_field_entity = if visible_children.is_empty() {
            None
        } else {
            Some(
                *index
                    .fields
                    .get(&child_scale)
                    .ok_or_else(|| RuntimeError("child-scale Box Field is unavailable".into()))?,
            )
        };
        let mut planned_phenomena = BTreeSet::new();
        let mut planned_realizations = BTreeSet::new();
        for child in &visible_children {
            let realization_path_matches = streaming
                .generated_realization_paths
                .get(&child.realization)
                .is_none_or(|path| *path == child.identity);
            let phenomenon_path_matches = streaming
                .generated_phenomenon_paths
                .get(&child.phenomenon)
                .is_none_or(|path| *path == child.identity);
            if index.logical_phenomena.contains(&child.phenomenon)
                || index.realizations.contains_key(&child.realization)
                || index.generated_realizations.contains(&child.realization)
                || !realization_path_matches
                || !phenomenon_path_matches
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
        drop(streaming);
        if !visible_children.is_empty() {
            let additions = visible_children
                .iter()
                .map(|child| RealizationAddition {
                    phenomenon: child.phenomenon,
                    realization: child.realization,
                    scale: child_scale,
                    name: format!(
                        "S{} generated cube {} from {}",
                        child_scale.label(),
                        u64::from(child.key) + 1,
                        parent.phenomenon.get()
                    ),
                    center: child.local_center,
                    half_extent: child.local_half_extent,
                    spawn_logical: true,
                })
                .collect();
            self.add_realizations_with_field_entity(
                child_field_entity.expect("visible children require their Field entity"),
                additions,
            )?;
        }
        for child in &visible_children {
            index.logical_phenomena.insert(child.phenomenon);
            index.generated_realizations.insert(child.realization);
            let mut world = self.app.world_mut();
            let mut topology = world
                .get_resource_mut::<CubeRuntimeTopology>()
                .expect("cube app installs runtime topology");
            topology.link_realization(
                CubePhenomenonRelation {
                    kind: child.relation,
                    source: child.phenomenon,
                    target: parent.phenomenon,
                    source_realization: child.realization,
                    target_realization: parent.id,
                    source_scale: child_scale,
                    target_scale: parent.scale,
                },
                CubeSpatialChartMapping {
                    source: child.realization,
                    target: parent.id,
                    source_region_in_target: child.region_in_parent,
                },
            );
        }
        if expanded_any {
            let mut world = self.app.world_mut();
            let mut streaming = world
                .get_resource_mut::<CubeStreamingState>()
                .expect("cube app installs its streaming state resource");
            for child in &visible_children {
                Arc::make_mut(&mut streaming.generated_parent)
                    .insert(child.realization, task.parent);
                Arc::make_mut(&mut streaming.generated_realization_paths)
                    .insert(child.realization, child.identity);
                Arc::make_mut(&mut streaming.generated_phenomenon_paths)
                    .insert(child.phenomenon, child.identity);
                if child_depth < self.definition.generation.generation_depth {
                    Arc::make_mut(&mut streaming.expandable).insert(child.realization, child_depth);
                }
            }
            streaming.pending_view_service = None;
            streaming.last_view_service = None;
        }
        Ok(expanded_any)
    }
}
