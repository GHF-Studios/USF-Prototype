use super::*;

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

impl CubeUniverseState {
    pub(super) fn generated_child_exists(
        &self,
        streaming: &CubeStreamingState,
        parent: RealizationId,
        child: RealizationId,
    ) -> bool {
        streaming.generated_parent.get(&child) == Some(&parent)
    }

    pub(super) fn demand_in_realization_chart(
        &self,
        index: &CubeViewIndex,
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
        let anchor_path = Self::ancestor_mappings(index, anchor);
        let target_path = Self::ancestor_mappings(index, target);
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
            let procedure = index.procedures.get(&mapping.source)?;
            planes = transform_planes_to_parent(planes, mapping, &procedure)?;
        }
        for mapping in target_path.iter().take(target_to_common).rev() {
            let procedure = index.procedures.get(&mapping.source)?;
            planes = transform_planes_to_child(planes, &mapping, &procedure)?;
        }
        Some(ViewDemand {
            chart_anchor: Some(target),
            planes,
            ..demand.clone()
        })
    }

    fn ancestor_mappings(
        index: &CubeViewIndex,
        from: RealizationId,
    ) -> Vec<CubeSpatialChartMapping> {
        let mut path = Vec::new();
        let mut current = from;
        let mut visited = BTreeSet::new();
        while visited.insert(current) {
            let Some(mapping) = index.mappings.get(&current).cloned() else {
                break;
            };
            current = mapping.target;
            path.push(mapping);
        }
        path
    }
}
