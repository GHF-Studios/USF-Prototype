use crate::runtime::{SpatialExtent, UniverseSnapshot};
use crate::ui::chart_transform::{ChartTransform, apply_linear, geometry_bounds, multiply_linear};
use crate::ui::visualization::{GeometryRenderMapping, GeometryViewProjection};
use usf_core::{phenomenon::PhenomenonId, runtime::SpatialGeometrySnapshot};

/// Lay out the distinct local charts side by side for an all-scale overview.
/// This is only an inspection layout; it does not claim a shared physical chart.
pub fn scale_chart_offsets(snapshot: &UniverseSnapshot) -> std::collections::BTreeMap<String, f64> {
    let mut offsets = std::collections::BTreeMap::new();
    let mut cursor = 0.0;
    for context in &snapshot.scale_contexts {
        let Some((_, radius)) = scale_region(snapshot, &context.scale) else {
            continue;
        };
        let offset = if offsets.is_empty() {
            0.0
        } else {
            cursor + radius + 2.0
        };
        offsets.insert(context.scale.clone(), offset);
        cursor = offset + radius;
    }
    offsets
}

/// Build a view-only projection for one scale-local geometry snapshot. In a
/// composite observation, authored realization mappings are followed toward
/// their coarser target charts. Unmapped chart groups retain an inspection
/// offset rather than being presented as physically connected.
pub fn geometry_projection(
    snapshot: &UniverseSnapshot,
    geometry: &SpatialGeometrySnapshot,
    composite: bool,
) -> GeometryViewProjection {
    let root_realization = geometry
        .realization_id
        .and_then(|id| root_realization(snapshot, id, &geometry.scale));
    scale_projection_from_root(snapshot, &geometry.scale, composite, root_realization)
}

/// Index the small set of stable relationships once per observation. Composite
/// views otherwise search the full mapping and geometry arrays for every mesh
/// at every step up its scale ancestry.
pub(super) struct SpatialChartIndex<'a> {
    mappings_by_source: std::collections::BTreeMap<
        usf_core::phenomenon::RealizationId,
        &'a usf_core::runtime::SpatialChartMappingSnapshot,
    >,
    geometry_by_realization: std::collections::BTreeMap<
        usf_core::phenomenon::RealizationId,
        &'a SpatialGeometrySnapshot,
    >,
}

impl<'a> SpatialChartIndex<'a> {
    pub(super) fn new(snapshot: &'a UniverseSnapshot) -> Self {
        Self {
            mappings_by_source: snapshot
                .spatial_chart_mappings
                .iter()
                .map(|mapping| (mapping.source, mapping))
                .collect(),
            geometry_by_realization: snapshot
                .spatial_geometry
                .iter()
                .filter_map(|geometry| geometry.realization_id.map(|id| (id, geometry)))
                .collect(),
        }
    }

    /// Preserve every authored adjacent-scale mapping as a render-time path.
    /// Vertices remain in their realization chart; the surface renderer applies
    /// these steps one at a time for projection and stencil nesting.
    pub(super) fn realization_path(
        &self,
        geometry: &SpatialGeometrySnapshot,
    ) -> Vec<GeometryRenderMapping> {
        let Some(mut current) = geometry.realization_id else {
            return Vec::new();
        };
        let mut path = Vec::new();
        let mut visited = std::collections::BTreeSet::new();
        while visited.insert(current) {
            let Some(relation) = self.mappings_by_source.get(&current) else {
                break;
            };
            let Some(source_geometry) = self.geometry_by_realization.get(&current) else {
                break;
            };
            let Some((source_center, source_half_extent)) = geometry_bounds(source_geometry) else {
                break;
            };
            let (Some(target_center), Some(target_half_extent), Some(source_basis_in_target)) = (
                relation.source_region_center,
                relation.source_region_half_extent,
                relation.source_basis_in_target,
            ) else {
                break;
            };
            if target_half_extent
                .iter()
                .any(|value| !value.is_finite() || *value <= 0.0)
                || source_basis_in_target
                    .iter()
                    .flatten()
                    .any(|value| !value.is_finite())
            {
                break;
            }
            path.push(GeometryRenderMapping {
                source: relation.source,
                target: relation.target,
                source_center,
                source_half_extent,
                target_center,
                target_half_extent,
                source_basis_in_target,
            });
            current = relation.target;
        }
        path
    }
}

pub(super) fn phenomenon_projection(
    snapshot: &UniverseSnapshot,
    phenomenon_id: PhenomenonId,
    realization_id: Option<usf_core::phenomenon::RealizationId>,
    scale: &str,
    composite: bool,
) -> GeometryViewProjection {
    let realization_id = realization_id.or_else(|| {
        snapshot
            .phenomena
            .iter()
            .find(|item| item.id == phenomenon_id && item.scale == scale)
            .and_then(|item| item.realization_id)
    });
    let root = realization_id.and_then(|id| root_realization(snapshot, id, scale));
    scale_projection_from_root(snapshot, scale, composite, root)
}

pub fn scale_projection(
    snapshot: &UniverseSnapshot,
    scale: &str,
    composite: bool,
) -> GeometryViewProjection {
    let root = snapshot
        .phenomena
        .iter()
        .find(|item| item.scale == scale && item.parent_id.is_none())
        .and_then(|item| item.realization_id);
    scale_projection_from_root(snapshot, scale, composite, root)
}

fn root_realization(
    snapshot: &UniverseSnapshot,
    realization_id: usf_core::phenomenon::RealizationId,
    scale: &str,
) -> Option<usf_core::phenomenon::RealizationId> {
    let mut current = snapshot
        .phenomena
        .iter()
        .find(|item| item.scale == scale && item.realization_id == Some(realization_id))?;
    let mut visited = std::collections::BTreeSet::new();
    loop {
        if !visited.insert(current.realization_id?) {
            return None;
        }
        let Some(parent_id) = current.parent_id else {
            return current.realization_id;
        };
        current = snapshot
            .phenomena
            .iter()
            .find(|item| item.scale == scale && item.id == parent_id)?;
    }
}

fn scale_projection_from_root(
    snapshot: &UniverseSnapshot,
    scale: &str,
    composite: bool,
    root: Option<usf_core::phenomenon::RealizationId>,
) -> GeometryViewProjection {
    let mut projection = GeometryViewProjection {
        linear: identity_basis(),
        translation: [0.0; 3],
        draw_order: 0,
        visible: true,
        omission_reason: None,
    };
    if !composite {
        return projection;
    }
    let Some(root) = root else {
        if let Some(offset) = scale_chart_offsets(snapshot).get(scale).copied() {
            projection.translation[0] = offset;
            projection.omission_reason = Some(
                "No realization mapping is exposed; shown in local-chart inspection layout.".into(),
            );
        } else {
            projection.visible = false;
            projection.omission_reason =
                Some("This scale has no observed spatial realization.".into());
        }
        return projection;
    };

    let connected = snapshot
        .spatial_chart_mappings
        .iter()
        .any(|mapping| mapping.source == root || mapping.target == root);
    if !connected && snapshot.scale_contexts.len() > 1 {
        projection.translation[0] = scale_chart_offsets(snapshot)
            .get(scale)
            .copied()
            .unwrap_or(0.0);
        projection.omission_reason =
            Some("This chart has no authored realization mapping; shown separately.".into());
        return projection;
    }

    let mut current = root;
    let mut visited = std::collections::BTreeSet::new();
    while let Some(mapping) = snapshot
        .spatial_chart_mappings
        .iter()
        .find(|mapping| mapping.source == current)
    {
        if !visited.insert(current) {
            projection.visible = false;
            projection.omission_reason = Some("Realization mapping contains a cycle.".into());
            return projection;
        }
        let Some(source_root) = snapshot
            .phenomena
            .iter()
            .find(|item| item.realization_id == Some(mapping.source))
        else {
            projection.visible = false;
            projection.omission_reason =
                Some("Mapped source realization is absent from the observation.".into());
            return projection;
        };
        let Some(source_geometry) = snapshot.spatial_geometry.iter().find(|item| {
            item.realization_id == Some(mapping.source) && item.phenomenon_id == source_root.id
        }) else {
            projection.visible = false;
            projection.omission_reason =
                Some("Mapped source geometry is absent from the observation.".into());
            return projection;
        };
        let Some(step) = ChartTransform::from_mapping(source_geometry, mapping) else {
            projection.visible = false;
            projection.omission_reason =
                Some("Realization mapping cannot be represented finitely.".into());
            return projection;
        };
        let transformed_translation = apply_linear(step.linear, projection.translation);
        projection.translation =
            std::array::from_fn(|axis| transformed_translation[axis] + step.translation[axis]);
        projection.linear = multiply_linear(step.linear, projection.linear);
        if projection
            .linear
            .iter()
            .flatten()
            .any(|value| !value.is_finite())
            || projection
                .translation
                .iter()
                .any(|value| !value.is_finite())
        {
            projection.visible = false;
            projection.omission_reason =
                Some("Projected geometry is outside finite view coordinates.".into());
            return projection;
        }
        projection.draw_order += 1;
        current = mapping.target;
    }

    // A realization can be attached to a non-root identity. The root chart
    // mapping applies equally to every participant in that scale-local chart.
    if projection
        .linear
        .iter()
        .flatten()
        .any(|value| !value.is_finite())
        || projection
            .translation
            .iter()
            .any(|value| !value.is_finite())
    {
        projection.visible = false;
        projection.omission_reason =
            Some("Projected geometry is outside finite view coordinates.".into());
    }
    projection
}

pub(super) fn identity_basis() -> [[f64; 3]; 3] {
    [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]
}

pub(super) fn scale_region(snapshot: &UniverseSnapshot, scale: &str) -> Option<([f64; 3], f64)> {
    let mut min = [f64::INFINITY; 3];
    let mut max = [f64::NEG_INFINITY; 3];
    let mut found = false;
    for phenomenon in snapshot.phenomena.iter().filter(|item| item.scale == scale) {
        if let Some(extent) = phenomenon.spatial_extent {
            for axis in 0..3 {
                min[axis] = min[axis].min(extent.center[axis] - extent.radius);
                max[axis] = max[axis].max(extent.center[axis] + extent.radius);
            }
            found = true;
        }
    }
    for mesh in snapshot
        .spatial_geometry
        .iter()
        .filter(|mesh| mesh.scale == scale)
    {
        for point in &mesh.vertices {
            for axis in 0..3 {
                min[axis] = min[axis].min(point[axis]);
                max[axis] = max[axis].max(point[axis]);
            }
            found = true;
        }
    }
    found.then(|| {
        let center = std::array::from_fn(|axis| (min[axis] + max[axis]) * 0.5);
        let radius = (0..3)
            .map(|axis| (max[axis] - center[axis]).powi(2))
            .sum::<f64>()
            .sqrt()
            .max(1.0);
        (center, radius)
    })
}

pub fn scale_extent(snapshot: &UniverseSnapshot, scale: &str) -> Option<SpatialExtent> {
    let (center, radius) = scale_region(snapshot, scale)?;
    Some(SpatialExtent { center, radius })
}
pub fn scale_composite_extent(snapshot: &UniverseSnapshot) -> Option<SpatialExtent> {
    let mut min = [f64::INFINITY; 3];
    let mut max = [f64::NEG_INFINITY; 3];
    let mut found = false;
    for geometry in &snapshot.spatial_geometry {
        let projection = geometry_projection(snapshot, geometry, true);
        if !projection.visible {
            continue;
        }
        let mut projected_any = false;
        for point in &geometry.vertices {
            let Some(point) = projection.point(*point) else {
                continue;
            };
            projected_any = true;
            for axis in 0..3 {
                min[axis] = min[axis].min(point[axis]);
                max[axis] = max[axis].max(point[axis]);
            }
        }
        found |= projected_any;
    }
    if !found {
        return None;
    }
    let center = std::array::from_fn(|axis| (min[axis] + max[axis]) * 0.5);
    let radius = (0..3)
        .map(|axis| (max[axis] - center[axis]).powi(2))
        .sum::<f64>()
        .sqrt()
        .max(1.0);
    Some(SpatialExtent { center, radius })
}
