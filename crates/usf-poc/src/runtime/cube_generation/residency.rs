use super::*;

impl CubeUniverseState {
    fn local_bounds(
        &self,
        index: &CubeViewIndex,
        id: RealizationId,
    ) -> Option<([f64; 3], [f64; 3])> {
        let procedure = index.procedures.get(&id)?;
        Some((procedure.center, procedure.half_extent))
    }

    pub(super) fn unload_outside_view(
        &mut self,
        index: &CubeViewIndex,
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
            let Some(mapping) = index.mappings.get(&pinned) else {
                break;
            };
            pinned = mapping.target;
        }
        for id in &loaded {
            if streaming.pinned.contains(id) {
                let mut cursor = *id;
                keep.insert(cursor);
                while cursor != anchor {
                    let Some(mapping) = index.mappings.get(&cursor) else {
                        break;
                    };
                    cursor = mapping.target;
                    keep.insert(cursor);
                }
                continue;
            }
            let (Some(local_demand), Some((center, half_extent))) = (
                self.demand_in_realization_chart(index, demand, anchor, *id),
                self.local_bounds(index, *id),
            ) else {
                continue;
            };
            let is_at_or_above_floor = index
                .realizations
                .get(id)
                .map(|realization| realization.scale.label() >= requested_floor)
                .unwrap_or(false);
            if is_at_or_above_floor
                && self
                    .definition
                    .region_is_demanded(&local_demand, center, half_extent)
            {
                let mut cursor = *id;
                keep.insert(cursor);
                while cursor != anchor {
                    let Some(mapping) = index.mappings.get(&cursor) else {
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
                        .demand_in_realization_chart(index, demand, anchor, *id)
                        .is_some()
            })
            .collect::<BTreeSet<_>>();
        let roots = stale
            .iter()
            .copied()
            .filter(|id| {
                index
                    .mappings
                    .get(id)
                    .is_none_or(|mapping| !stale.contains(&mapping.target))
            })
            .collect::<Vec<_>>();
        let mut removed_any = false;
        if !roots.is_empty() {
            // The parent's refinement eligibility remains in the durable
            // expandable inventory even while generated children are evicted.
            self.remove_realizations(&roots, false)?;
            removed_any = true;
        }
        Ok(removed_any)
    }
}
