use super::*;

impl CubeContent {
    pub fn validate(&self, scales: &[PocScaleDomain]) -> Result<(), &'static str> {
        if !scales
            .iter()
            .any(|entry| entry.scale == self.generation.generation_floor)
        {
            return Err("generation floor is not in the scale ancestry");
        }
        if self.generation.generation_depth == 0 && self.generation.kernel.is_some() {
            return Err("a non-recursive scenario cannot register a generation Kernel");
        }
        if self.generation.generation_depth > 0 {
            let Some(kernel) = self.generation.kernel else {
                return Err("recursive generation has no authored Kernel");
            };
            if self.generation.work_budget_per_view_pass == 0
                || self.generation.max_generated_realizations == 0
                || !kernel.child_half_extent_ratio.is_finite()
                || kernel.child_half_extent_ratio <= 0.0
                || kernel.child_half_extent_ratio >= 1.0
            {
                return Err("invalid recursive generation bounds");
            }
            let generation_depth = i32::try_from(self.generation.generation_depth)
                .map_err(|_| "generation depth is outside the Scale label range")?;
            let start_scale = self
                .generation
                .generation_floor
                .label()
                .checked_add(generation_depth)
                .ok_or("generation depth is outside the Scale label range")?;
            let Some(_root) = self
                .realizations
                .iter()
                .find(|realization| realization.id == self.generation.root_realization)
                .filter(|realization| realization.scale.label() == start_scale)
            else {
                return Err("generation entry has no realization at its declared scale");
            };
            let coarsest_scale = scales
                .iter()
                .map(|entry| entry.scale.label())
                .max()
                .ok_or("Universe has no scale domains")?;
            let finest_scale = scales
                .iter()
                .map(|entry| entry.scale.label())
                .min()
                .ok_or("Universe has no scale domains")?;
            for label in start_scale..coarsest_scale {
                let Some(finer) = self
                    .charts
                    .iter()
                    .find(|chart| chart.scale.label() == label)
                else {
                    return Err("generation root is missing a finer chart ancestor");
                };
                let Some(coarser) = self
                    .charts
                    .iter()
                    .find(|chart| chart.scale.label() == label + 1)
                else {
                    return Err("generation root is missing a coarser chart ancestor");
                };
                if !self
                    .spatial_chart_mappings
                    .iter()
                    .any(|mapping| mapping.source == finer.id && mapping.target == coarser.id)
                {
                    return Err("generation root chart ancestry is incomplete");
                }
            }
            for label in finest_scale..coarsest_scale {
                let Some(scale) = scales.iter().find(|entry| entry.scale.label() == label) else {
                    return Err("recursive generation requires every adjacent scale");
                };
                let expected_parent = (label < coarsest_scale).then_some(PocScale::new(label + 1));
                if scale.parent != expected_parent {
                    return Err("recursive generation scales must form one adjacent ancestry");
                }
            }
        }
        let mut realization_keys = std::collections::BTreeSet::new();
        let mut realization_ids = std::collections::BTreeSet::new();
        let mut procedure_ids = std::collections::BTreeSet::new();
        let charts = self
            .charts
            .iter()
            .map(|chart| (chart.id, chart.scale))
            .collect::<std::collections::BTreeMap<_, _>>();
        if charts.len() != self.charts.len()
            || self.charts.iter().any(|chart| {
                !scales.iter().any(|scale| scale.scale == chart.scale)
                    || chart.name.trim().is_empty()
                    || !chart.is_valid()
            })
        {
            return Err("invalid or duplicate spatial chart definition");
        }
        for item in &self.realizations {
            if !scales.iter().any(|scale| scale.scale == item.scale)
                || item.scale.label() < self.generation.generation_floor.label()
                || charts.get(&item.chart_id) != Some(&item.scale)
                || !item.procedure.is_valid()
                || !procedure_ids.insert(item.procedure.id.clone())
                || !realization_ids.insert(item.id)
                || !realization_keys.insert(item.id)
            {
                return Err("invalid or duplicate scale-local manifestation");
            }
        }
        let mut relation_keys = std::collections::BTreeSet::new();
        for relation in &self.phenomenon_relations {
            let source = self
                .realizations
                .iter()
                .find(|item| item.id == relation.source_realization);
            let target = self
                .realizations
                .iter()
                .find(|item| item.id == relation.target_realization);
            if source.is_none_or(|item| {
                item.phenomenon != relation.source || item.scale != relation.source_scale
            }) || target.is_none_or(|item| {
                item.phenomenon != relation.target || item.scale != relation.target_scale
            }) || relation.source == relation.target
                || !relation_keys.insert((
                    relation.kind,
                    relation.source_realization,
                    relation.target_realization,
                ))
            {
                return Err("logical relation refers to a missing realization");
            }
        }
        let mut mapping_sources = std::collections::BTreeSet::new();
        for mapping in &self.spatial_chart_mappings {
            let source = charts.get(&mapping.source).copied();
            let target = charts.get(&mapping.target).copied();
            if mapping.source == mapping.target
                || source.zip(target).is_none_or(|(source, target)| {
                    source != target
                        && scales
                            .iter()
                            .find(|scale| scale.scale == source)
                            .and_then(|scale| scale.parent)
                            != Some(target)
                })
                || !mapping_sources.insert(mapping.source)
                || !mapping.source_region_in_target.is_valid()
                || !mapping.source_units_in_target.is_finite()
                || mapping.source_units_in_target <= 0.0
            {
                return Err("invalid spatial chart mapping");
            }
        }
        for source in &mapping_sources {
            let mut cursor = *source;
            let mut visited = std::collections::BTreeSet::new();
            loop {
                if !visited.insert(cursor) {
                    return Err("spatial chart mappings must not contain a cycle");
                }
                let Some(mapping) = self
                    .spatial_chart_mappings
                    .iter()
                    .find(|mapping| mapping.source == cursor)
                else {
                    break;
                };
                cursor = mapping.target;
            }
        }
        for relation in self
            .phenomenon_relations
            .iter()
            .filter(|relation| relation.kind == CubePhenomenonRelationKind::PartOf)
        {
            let source = self
                .realizations
                .iter()
                .find(|item| item.id == relation.source_realization)
                .expect("relation realization was checked above");
            let target = self
                .realizations
                .iter()
                .find(|item| item.id == relation.target_realization)
                .expect("relation realization was checked above");
            let Some(mapping) = self.spatial_chart_mappings.iter().find(|mapping| {
                mapping.source == source.chart_id && mapping.target == target.chart_id
            }) else {
                return Err("an intrinsic part needs a mapping into its whole");
            };
            if !mapping
                .source_region_in_target
                .is_contained_in_box(target.procedure.center, target.procedure.half_extent)
            {
                return Err("an intrinsic part must lie within its whole's region");
            }
        }
        Ok(())
    }
}
