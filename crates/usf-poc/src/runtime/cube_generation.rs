use super::*;

#[derive(Clone, Copy, Debug)]
pub(super) struct GenerationTask {
    pub parent: RealizationId,
    pub depth: usize,
}

pub(super) fn initial_generation_frontier(
    definition: &CubeUniverseDefinition,
) -> VecDeque<GenerationTask> {
    let mut frontier = VecDeque::new();
    if definition.generation.generation_depth == 0 {
        return frontier;
    }
    let start_scale = PocScale::new(
        definition.generation.current_scale.label() + definition.generation.generation_depth as i32,
    );
    if let Some(root) = definition
        .realizations
        .iter()
        .find(|item| item.scale == start_scale)
    {
        frontier.push_back(GenerationTask {
            parent: root.id,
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
    pub(super) fn advance_generation(&mut self) -> Result<(), RuntimeError> {
        for _ in 0..self.definition.generation.work_budget_per_step {
            let Some(task) = self.generation_frontier.pop_front() else {
                break;
            };
            self.expand_generation_task(task)?;
        }
        Ok(())
    }

    fn expand_generation_task(&mut self, task: GenerationTask) -> Result<(), RuntimeError> {
        if task.depth >= self.definition.generation.generation_depth {
            return Ok(());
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
        if child_scale.label() < self.definition.generation.current_scale.label() {
            return Ok(());
        }
        if !self
            .definition
            .scales
            .iter()
            .any(|entry| entry.scale == child_scale)
        {
            return Ok(());
        }
        let parent_field = field_instance(self.app.world(), parent.scale)
            .ok_or_else(|| RuntimeError("generation parent Field is unavailable".into()))?;
        let parent_procedure = parent_field
            .procedures()
            .find(|procedure| procedure.id == parent.procedure_id)
            .ok_or_else(|| RuntimeError("generation parent procedure disappeared".into()))?
            .clone();
        let children = self.definition.face_children(parent_procedure.half_extent);
        let scale_ratio = 10_f64.powi(child_scale.label() - parent.scale.label());
        if !scale_ratio.is_finite() || scale_ratio <= 0.0 || children.len() != 6 {
            return Err(RuntimeError("invalid cube face-generation output".into()));
        }
        let children = children
            .into_iter()
            .map(|child| {
                let mapped_half_extent = child.half_extent.map(|extent| extent * scale_ratio);
                let axis = child
                    .direction
                    .iter()
                    .position(|value| *value != 0.0)
                    .expect("authored cube face has a nonzero axis");
                let mut center_in_parent = [0.0; 3];
                center_in_parent[axis] = child.direction[axis]
                    * (parent_procedure.half_extent[axis] + mapped_half_extent[axis]);
                (child, mapped_half_extent, center_in_parent)
            })
            .collect::<Vec<_>>();
        let mut planned_phenomena = BTreeSet::new();
        let mut planned_realizations = BTreeSet::new();
        for (child, _, _) in &children {
            let phenomenon = PhenomenonId::new(generated_path_id(
                self.seed,
                parent.id.get(),
                parent.scale.label(),
                u64::from(child.face),
                0x5048_454e_4f4d_454e,
            ));
            let realization = RealizationId::new(generated_path_id(
                self.seed,
                parent.id.get(),
                parent.scale.label(),
                u64::from(child.face),
                0x5245_414c_495a_4154,
            ));
            if logical_phenomenon_entity(&self.app.world(), phenomenon).is_some()
                || realization_entity(&self.app.world(), realization).is_some()
                || !planned_phenomena.insert(phenomenon)
                || !planned_realizations.insert(realization)
            {
                return Err(RuntimeError(
                    "deterministic generation identity collision".into(),
                ));
            }
            if !(BoxProcedure {
                id: format!("cube-realization-{}", realization.get()),
                phenomenon_id: phenomenon,
                center: [0.0; 3],
                half_extent: child.half_extent,
            })
            .is_valid()
            {
                return Err(RuntimeError(
                    "cube generation produced invalid geometry".into(),
                ));
            }
        }
        let continues = children.iter().any(|(child, _, _)| {
            child.face == self.definition.generation.continuation_face
                && task.depth + 1 < self.definition.generation.generation_depth
        });
        if continues && self.generation_frontier.len() >= self.definition.generation.max_frontier {
            return Err(RuntimeError(
                "recursive generation frontier budget exceeded".into(),
            ));
        }
        if field_entity(&self.app.world(), child_scale).is_none() {
            return Err(RuntimeError("child-scale Box Field is unavailable".into()));
        }
        for (child, mapped_half_extent, center_in_parent) in children {
            let face = u64::from(child.face);
            let phenomenon = PhenomenonId::new(generated_path_id(
                self.seed,
                parent.id.get(),
                parent.scale.label(),
                face,
                0x5048_454e_4f4d_454e,
            ));
            let realization = RealizationId::new(generated_path_id(
                self.seed,
                parent.id.get(),
                parent.scale.label(),
                face,
                0x5245_414c_495a_4154,
            ));
            self.add_realization_with_id(
                phenomenon,
                realization,
                child_scale,
                format!(
                    "S{} face cube {} from {}",
                    child_scale.label(),
                    face + 1,
                    parent.phenomenon.get()
                ),
                [0.0; 3],
                child.half_extent,
            )?;
            self.part_of.push(CubePartOfRelation {
                source: phenomenon,
                target: parent.phenomenon,
                source_scale: child_scale,
                target_scale: parent.scale,
            });
            self.spatial_chart_mappings.push(CubeSpatialChartMapping {
                source: realization,
                target: parent.id,
                source_region_in_target: crate::usf_content::universes::cubes::ScaleRegion {
                    center_in_target: center_in_parent,
                    half_extent_in_target: mapped_half_extent,
                    basis_in_target: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
                },
            });
            let child_depth = task.depth + 1;
            self.generated_realizations.insert(realization);
            if child.face == self.definition.generation.continuation_face
                && child_depth < self.definition.generation.generation_depth
            {
                self.generation_expandable.insert(realization);
                self.generation_frontier.push_back(GenerationTask {
                    parent: realization,
                    depth: child_depth,
                });
            }
        }
        Ok(())
    }
}
