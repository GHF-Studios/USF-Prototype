use std::{collections::BTreeSet, sync::Arc};

use super::super::topology::CubeRuntimeTopology;
use super::super::{PocUniverseState, RealizationAddition};
use super::index::CubeViewIndex;
use super::schedule::GenerationTask;
use super::state::CubeGenerationState;
use crate::usf_content::{
    fields::boxes::BoxProcedure,
    geometry::{
        cube_recipe_path::CubeRecipePath,
        cube_relations::{
            CubePhenomenonRelation, CubePhenomenonRelationKind, CubeSpatialChartMapping,
        },
    },
    kernels::cube_face_generation::CubeFaceGenerationInput,
    scales::PocScale,
};
use usf_core::kernel::Kernel;
use usf_core::{PhenomenonId, RealizationId, SpatialChartId, runtime::RuntimeError};

#[derive(Clone, Debug)]
pub(super) struct StreamCandidate {
    pub(super) task: GenerationTask,
    pub(super) planned_children: Vec<PlannedChild>,
}

#[derive(Clone, Debug)]
pub(super) struct PlannedChild {
    pub(super) key: u8,
    pub(super) identity: CubeRecipePath,
    pub(super) scale: PocScale,
    pub(super) phenomenon: PhenomenonId,
    pub(super) realization: RealizationId,
    pub(super) chart: SpatialChartId,
    pub(super) source_units_in_target: f64,
    pub(super) local_center: [f64; 3],
    pub(super) local_half_extent: [f64; 3],
    pub(super) region_in_parent: crate::usf_content::geometry::cube_relations::ScaleRegion,
    pub(super) relation: CubePhenomenonRelationKind,
}

fn generated_path_id(seed: u64, path: &CubeRecipePath, domain: u64) -> u64 {
    let mut value = seed ^ domain.rotate_left(17);
    let root_procedure_id = path.root_procedure_id().as_bytes();
    let scale = path.scale().label().to_le_bytes();
    let faces = path.face_keys();
    for byte in (root_procedure_id.len() as u64)
        .to_le_bytes()
        .into_iter()
        .chain(root_procedure_id.iter().copied())
        .chain(scale)
        .chain((faces.len() as u64).to_le_bytes())
        .chain(faces.iter().copied())
    {
        value ^= u64::from(byte);
        value = value.wrapping_mul(0x100_0000_01b3);
    }
    value ^= value >> 30;
    value = value.wrapping_mul(0xbf58_476d_1ce4_e5b9);
    value ^= value >> 27;
    value = value.wrapping_mul(0x94d0_49bb_1331_11eb);
    value ^= value >> 31;
    (1_u64 << 62) | (value & ((1_u64 << 62) - 1))
}

impl PocUniverseState {
    pub(super) fn planned_children(
        &self,
        index: &CubeViewIndex,
        task: GenerationTask,
        demand: &usf_core::runtime::ViewDemand,
    ) -> Result<Vec<PlannedChild>, RuntimeError> {
        let content = self.geometry_content();
        if task.depth >= content.generation.generation_depth {
            return Ok(Vec::new());
        }
        let parent = index
            .realizations
            .get(&task.parent)
            .ok_or_else(|| RuntimeError("expandable realization disappeared".into()))?;
        let child_scale = PocScale::new(parent.scale.label() - 1);
        if child_scale.label() < content.generation.generation_floor.label() {
            return Ok(Vec::new());
        }
        if !self
            .definition
            .scale_domains()
            .iter()
            .any(|entry| *entry == child_scale)
        {
            return Ok(Vec::new());
        }
        let parent_procedure = index
            .procedures
            .get(&parent.id)
            .ok_or_else(|| RuntimeError("generation parent procedure disappeared".into()))?
            .clone();
        let parent_path = self
            .generation_state()
            .generated_realization_paths
            .get(&parent.id)
            .cloned()
            .or_else(|| {
                (parent.id == content.generation.root_realization)
                    .then(|| CubeRecipePath::root(parent_procedure.id.clone(), parent.scale))
            })
            .ok_or_else(|| RuntimeError("generation parent has no content recipe path".into()))?;
        let scale_ratio = 10_f64.powi(child_scale.label() - parent.scale.label());
        if !scale_ratio.is_finite() || scale_ratio <= 0.0 {
            return Err(RuntimeError("invalid cube face-generation output".into()));
        }
        let Some(mut kernel) = content.generation.kernel else {
            return Ok(Vec::new());
        };
        let children = kernel
            .evaluate(&CubeFaceGenerationInput {
                parent_center: parent_procedure.center,
                parent_half_extent: parent_procedure.half_extent,
                child_units_in_parent: scale_ratio,
            })
            .map_err(|error| RuntimeError(error.into()))?;
        let children = kernel.children_for_demand(children, demand);
        let planned = children
            .into_iter()
            .map(|child| {
                let identity = parent_path
                    .child(child.key, child_scale)
                    .ok_or_else(|| RuntimeError("invalid cube recipe path child".into()))?;
                Ok(PlannedChild {
                    key: child.key,
                    identity: identity.clone(),
                    scale: child_scale,
                    phenomenon: PhenomenonId::new(generated_path_id(
                        self.seed,
                        &identity,
                        0x5048_454e_4f4d_454e,
                    )),
                    realization: RealizationId::new(generated_path_id(
                        self.seed,
                        &identity,
                        0x5245_414c_495a_4154,
                    )),
                    chart: SpatialChartId::new(generated_path_id(
                        self.seed,
                        &identity,
                        0x4348_4152_545f_4944,
                    )),
                    source_units_in_target: child.source_units_in_target,
                    local_center: child.local_center,
                    local_half_extent: child.local_half_extent,
                    region_in_parent: child.region_in_parent,
                    relation: child.relation,
                })
            })
            .collect::<Result<Vec<_>, _>>()?;
        Ok(planned)
    }

    pub(super) fn expand_generation_task(
        &mut self,
        index: &mut CubeViewIndex,
        task: GenerationTask,
        children: &[PlannedChild],
    ) -> Result<bool, RuntimeError> {
        let parent = index
            .realizations
            .get(&task.parent)
            .ok_or_else(|| RuntimeError("expandable realization disappeared".into()))?;
        let parent = parent.clone();
        let child_depth = task.depth + 1;
        let generation_depth = self.geometry_content().generation.generation_depth;
        let existing_streaming = self.generation_state();
        let visible_children = children
            .iter()
            .filter(|child| {
                !self.generated_child_exists(&existing_streaming, task.parent, child.realization)
                    && !existing_streaming.suppressed.contains(&child.realization)
            })
            .collect::<Vec<_>>();
        let streaming = existing_streaming;
        let mut remaining_generation_capacity = self
            .geometry_content()
            .generation
            .max_generated_realizations
            .saturating_sub(streaming.generated_parent.len());
        let mut admitted_children = Vec::with_capacity(visible_children.len());
        for child in visible_children {
            if remaining_generation_capacity == 0 {
                continue;
            }
            remaining_generation_capacity -= 1;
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
                    chart_id: child.chart,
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
                    chart_id: child.chart,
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
                    source: child.chart,
                    target: parent.chart_id,
                    source_units_in_target: child.source_units_in_target,
                    source_region_in_target: child.region_in_parent,
                },
            );
        }
        if expanded_any {
            let mut world = self.app.world_mut();
            let mut streaming = world
                .get_resource_mut::<CubeGenerationState>()
                .expect("cube app installs its streaming state resource");
            for child in &visible_children {
                Arc::make_mut(&mut streaming.generated_parent)
                    .insert(child.realization, task.parent);
                Arc::make_mut(&mut streaming.generated_realization_paths)
                    .insert(child.realization, child.identity.clone());
                Arc::make_mut(&mut streaming.generated_phenomenon_paths)
                    .insert(child.phenomenon, child.identity.clone());
                if child_depth < generation_depth {
                    Arc::make_mut(&mut streaming.expandable).insert(child.realization, child_depth);
                }
            }
        }
        if expanded_any {
            self.invalidate_view_service();
        }
        Ok(expanded_any)
    }
}
