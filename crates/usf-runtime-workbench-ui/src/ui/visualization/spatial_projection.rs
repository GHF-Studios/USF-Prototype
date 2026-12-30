use crate::runtime::{SpatialExtent, UniverseSnapshot};
use crate::ui::chart_transform::{ChartTransform, apply_linear, multiply_linear};
use crate::ui::visualization::{GeometryRenderMapping, GeometryViewProjection};
use usf_core::{phenomenon::SpatialChartId, runtime::SpatialGeometrySnapshot};

/// Inspection offsets are used only for disconnected charts. Authored chart
/// mappings are the only source of physical placement in a composite view.
pub fn scale_chart_offsets(snapshot: &UniverseSnapshot) -> std::collections::BTreeMap<String, f64> {
    let mut offsets = std::collections::BTreeMap::new();
    let mut cursor = 0.0;
    for context in &snapshot.scale_contexts {
        let radius = scale_region(snapshot, &context.scale).map_or(1.0, |(_, radius)| radius);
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

/// Project geometry through chart mappings. The transform belongs to the
/// chart pair and never depends on which Phenomenon happens to occupy either.
pub fn geometry_projection(
    snapshot: &UniverseSnapshot,
    geometry: &SpatialGeometrySnapshot,
    composite: bool,
) -> GeometryViewProjection {
    let Some(chart) = geometry.chart_id else {
        return disconnected_projection(snapshot, &geometry.scale, composite);
    };
    project_chart(snapshot, chart, composite)
}

/// Project a chart into another chart connected by authored mappings.
/// Disconnected charts are omitted instead of being overlaid at local origin.
pub fn geometry_projection_in_chart(
    snapshot: &UniverseSnapshot,
    geometry: &SpatialGeometrySnapshot,
    anchor: SpatialChartId,
) -> GeometryViewProjection {
    let Some(source) = geometry.chart_id else {
        return GeometryViewProjection {
            visible: false,
            omission_reason: Some("Geometry has no chart mapping to the view anchor.".into()),
            ..identity_projection()
        };
    };
    chart_projection_in_chart(snapshot, source, anchor)
}

pub fn scale_extent_in_chart(
    snapshot: &UniverseSnapshot,
    scale: &str,
    anchor: SpatialChartId,
) -> Option<SpatialExtent> {
    geometry_extent_in_chart(
        snapshot,
        anchor,
        snapshot
            .spatial_geometry
            .iter()
            .filter(|geometry| geometry.scale == scale),
        0.01,
    )
}

pub fn scale_composite_extent_in_chart(
    snapshot: &UniverseSnapshot,
    anchor: SpatialChartId,
    scale_floor: Option<&str>,
) -> Option<SpatialExtent> {
    let floor = scale_floor.and_then(crate::ui::scale_navigation::parse_scale_label);
    geometry_extent_in_chart(
        snapshot,
        anchor,
        snapshot.spatial_geometry.iter().filter(|geometry| {
            floor.is_none_or(|floor| {
                crate::ui::scale_navigation::parse_scale_label(&geometry.scale)
                    .is_none_or(|scale| scale >= floor)
            })
        }),
        1.0,
    )
}

fn geometry_extent_in_chart<'a>(
    snapshot: &UniverseSnapshot,
    anchor: SpatialChartId,
    geometries: impl Iterator<Item = &'a SpatialGeometrySnapshot>,
    minimum_radius: f64,
) -> Option<SpatialExtent> {
    let mut minimum = [f64::INFINITY; 3];
    let mut maximum = [f64::NEG_INFINITY; 3];
    let mut found = false;
    for geometry in geometries {
        let projection = geometry_projection_in_chart(snapshot, geometry, anchor);
        if !projection.visible {
            continue;
        }
        for vertex in &geometry.vertices {
            let Some(point) = projection.point(*vertex) else {
                continue;
            };
            found = true;
            for axis in 0..3 {
                minimum[axis] = minimum[axis].min(point[axis]);
                maximum[axis] = maximum[axis].max(point[axis]);
            }
        }
    }
    if !found {
        return None;
    }
    let center = std::array::from_fn(|axis| (minimum[axis] + maximum[axis]) * 0.5);
    let radius = (0..3)
        .map(|axis| (maximum[axis] - center[axis]).powi(2))
        .sum::<f64>()
        .sqrt()
        .max(minimum_radius);
    Some(SpatialExtent {
        chart_id: Some(anchor),
        center,
        radius,
    })
}

pub fn chart_projection_in_chart(
    snapshot: &UniverseSnapshot,
    source: SpatialChartId,
    anchor: SpatialChartId,
) -> GeometryViewProjection {
    chart_transform_between(snapshot, source, anchor).map_or_else(
        || GeometryViewProjection {
            visible: false,
            omission_reason: Some("Spatial chart has no authored path to the view anchor.".into()),
            ..identity_projection()
        },
        |transform| GeometryViewProjection {
            linear: transform.linear,
            translation: transform.translation,
            draw_order: 0,
            visible: true,
            omission_reason: None,
        },
    )
}

fn chart_transform_between(
    snapshot: &UniverseSnapshot,
    source: SpatialChartId,
    anchor: SpatialChartId,
) -> Option<ChartTransform> {
    let mut queue = std::collections::VecDeque::from([(source, ChartTransform::identity())]);
    let mut visited = std::collections::BTreeSet::new();
    while let Some((current, source_to_current)) = queue.pop_front() {
        if current == anchor {
            return Some(source_to_current);
        }
        if !visited.insert(current) {
            continue;
        }
        for mapping in &snapshot.spatial_chart_mappings {
            let (next, step) = if mapping.source == current {
                (mapping.target, ChartTransform::from_chart_mapping(mapping))
            } else if mapping.target == current {
                (
                    mapping.source,
                    ChartTransform::from_chart_mapping(mapping).and_then(ChartTransform::inverse),
                )
            } else {
                continue;
            };
            let Some(step) = step else { continue };
            queue.push_back((next, step.compose(source_to_current)));
        }
    }
    None
}

pub(super) struct SpatialChartIndex<'a> {
    mappings_by_source: std::collections::BTreeMap<
        SpatialChartId,
        &'a usf_core::runtime::SpatialChartMappingSnapshot,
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
        }
    }

    /// Return the authored path even when intermediate charts have no mesh.
    pub(super) fn chart_path(
        &self,
        geometry: &SpatialGeometrySnapshot,
    ) -> Vec<GeometryRenderMapping> {
        let Some(mut current) = geometry.chart_id else {
            return Vec::new();
        };
        let mut path = Vec::new();
        let mut visited = std::collections::BTreeSet::new();
        while visited.insert(current) {
            let Some(relation) = self.mappings_by_source.get(&current) else {
                break;
            };
            let (Some(target_center), Some(target_half_extent), Some(source_basis_in_target)) = (
                relation.source_region_center,
                relation.source_region_half_extent,
                relation.source_basis_in_target,
            ) else {
                break;
            };
            let units = relation.source_units_in_target;
            if !units.is_finite()
                || units <= 0.0
                || target_half_extent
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
                source_units_in_target: units,
                source_center: [0.0; 3],
                source_half_extent: target_half_extent.map(|extent| extent / units),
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
    phenomenon_id: usf_core::phenomenon::PhenomenonId,
    realization_id: Option<usf_core::phenomenon::RealizationId>,
    scale: &str,
    composite: bool,
) -> GeometryViewProjection {
    let chart = realization_id
        .and_then(|realization| {
            snapshot.spatial_geometry.iter().find(|geometry| {
                geometry.realization_id == Some(realization)
                    && geometry.phenomenon_id == phenomenon_id
            })
        })
        .and_then(|geometry| geometry.chart_id)
        .or_else(|| {
            snapshot
                .spatial_geometry
                .iter()
                .find(|geometry| geometry.phenomenon_id == phenomenon_id && geometry.scale == scale)
                .and_then(|geometry| geometry.chart_id)
        });
    chart.map_or_else(
        || disconnected_projection(snapshot, scale, composite),
        |chart| project_chart(snapshot, chart, composite),
    )
}

pub(super) fn phenomenon_projection_in_chart(
    snapshot: &UniverseSnapshot,
    phenomenon_id: usf_core::phenomenon::PhenomenonId,
    realization_id: Option<usf_core::phenomenon::RealizationId>,
    scale: &str,
    anchor: SpatialChartId,
) -> GeometryViewProjection {
    let chart = realization_id
        .and_then(|realization| {
            snapshot.spatial_geometry.iter().find(|geometry| {
                geometry.realization_id == Some(realization)
                    && geometry.phenomenon_id == phenomenon_id
            })
        })
        .and_then(|geometry| geometry.chart_id)
        .or_else(|| {
            snapshot
                .spatial_geometry
                .iter()
                .find(|geometry| geometry.phenomenon_id == phenomenon_id && geometry.scale == scale)
                .and_then(|geometry| geometry.chart_id)
        });
    chart.map_or_else(
        || GeometryViewProjection {
            visible: false,
            omission_reason: Some("Phenomenon has no authored spatial chart.".into()),
            ..identity_projection()
        },
        |chart| chart_projection_in_chart(snapshot, chart, anchor),
    )
}

pub fn scale_projection(
    snapshot: &UniverseSnapshot,
    scale: &str,
    composite: bool,
) -> GeometryViewProjection {
    let chart = snapshot
        .spatial_charts
        .iter()
        .find(|chart| chart.scale == scale)
        .map(|chart| chart.id);
    chart.map_or_else(
        || disconnected_projection(snapshot, scale, composite),
        |chart| project_chart(snapshot, chart, composite),
    )
}

fn project_chart(
    snapshot: &UniverseSnapshot,
    chart: SpatialChartId,
    composite: bool,
) -> GeometryViewProjection {
    let mut projection = identity_projection();
    if !composite {
        return projection;
    }
    let mappings = snapshot
        .spatial_chart_mappings
        .iter()
        .map(|mapping| (mapping.source, mapping))
        .collect::<std::collections::BTreeMap<_, _>>();
    let mut current = chart;
    let mut visited = std::collections::BTreeSet::new();
    while let Some(mapping) = mappings.get(&current) {
        if !visited.insert(current) {
            projection.visible = false;
            projection.omission_reason = Some("Spatial chart mapping contains a cycle.".into());
            return projection;
        }
        let Some(step) = ChartTransform::from_chart_mapping(mapping) else {
            projection.visible = false;
            projection.omission_reason = Some("Spatial chart mapping is invalid.".into());
            return projection;
        };
        projection.translation = add(
            apply_linear(step.linear, projection.translation),
            step.translation,
        );
        projection.linear = multiply_linear(step.linear, projection.linear);
        projection.draw_order += 1;
        current = mapping.target;
    }
    projection
}

fn disconnected_projection(
    snapshot: &UniverseSnapshot,
    scale: &str,
    composite: bool,
) -> GeometryViewProjection {
    let mut projection = identity_projection();
    if composite {
        if let Some(offset) = scale_chart_offsets(snapshot).get(scale).copied() {
            projection.translation[0] = offset;
            projection.omission_reason =
                Some("Disconnected chart shown in inspection layout.".into());
        } else {
            projection.visible = false;
            projection.omission_reason =
                Some("No spatial chart is available for this scale.".into());
        }
    }
    projection
}

fn identity_projection() -> GeometryViewProjection {
    GeometryViewProjection {
        linear: identity_basis(),
        translation: [0.0; 3],
        draw_order: 0,
        visible: true,
        omission_reason: None,
    }
}

pub(super) fn identity_basis() -> [[f64; 3]; 3] {
    [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]
}

pub(super) fn scale_region(snapshot: &UniverseSnapshot, scale: &str) -> Option<([f64; 3], f64)> {
    region(snapshot, scale)
}

pub(super) fn chart_for_scale(
    snapshot: &UniverseSnapshot,
    anchor: Option<SpatialChartId>,
    scale: &str,
) -> Option<SpatialChartId> {
    let candidates = snapshot
        .spatial_charts
        .iter()
        .filter(|chart| chart.scale == scale)
        .map(|chart| chart.id)
        .collect::<std::collections::BTreeSet<_>>();
    if candidates.is_empty() {
        return None;
    }
    let Some(anchor) = anchor else {
        return candidates.into_iter().next();
    };
    let mut queue = std::collections::VecDeque::from([anchor]);
    let mut visited = std::collections::BTreeSet::new();
    while let Some(current) = queue.pop_front() {
        if !visited.insert(current) {
            continue;
        }
        if candidates.contains(&current) {
            return Some(current);
        }
        for mapping in &snapshot.spatial_chart_mappings {
            let next = if mapping.source == current {
                Some(mapping.target)
            } else if mapping.target == current {
                Some(mapping.source)
            } else {
                None
            };
            if let Some(next) = next {
                queue.push_back(next);
            }
        }
    }
    None
}

pub(super) fn chart_region(
    snapshot: &UniverseSnapshot,
    chart: Option<SpatialChartId>,
) -> Option<([f64; 3], f64)> {
    let chart = chart?;
    snapshot
        .spatial_charts
        .iter()
        .find(|definition| definition.id == chart)
        .and_then(|definition| {
            definition.local_bounds.map(|bounds| {
                let radius = bounds
                    .half_extent
                    .iter()
                    .map(|value| value * value)
                    .sum::<f64>()
                    .sqrt();
                (bounds.center, radius.max(0.01))
            })
        })
        .or_else(|| {
            snapshot
                .spatial_chart_mappings
                .iter()
                .find(|mapping| mapping.source == chart)
                .and_then(|mapping| {
                    let units = mapping.source_units_in_target;
                    let half = mapping.source_region_half_extent?;
                    (units.is_finite() && units > 0.0).then(|| {
                        let radius = half
                            .iter()
                            .map(|value| (value / units).powi(2))
                            .sum::<f64>()
                            .sqrt();
                        ([0.0; 3], radius.max(0.01))
                    })
                })
        })
}

fn region(snapshot: &UniverseSnapshot, scale: &str) -> Option<([f64; 3], f64)> {
    let geometries = snapshot
        .spatial_geometry
        .iter()
        .filter(|geometry| geometry.scale == scale)
        .collect::<Vec<_>>();
    if geometries
        .iter()
        .map(|geometry| geometry.chart_id)
        .collect::<std::collections::BTreeSet<_>>()
        .len()
        > 1
    {
        return None;
    }
    let mut minimum = [f64::INFINITY; 3];
    let mut maximum = [f64::NEG_INFINITY; 3];
    let mut found = false;
    for geometry in geometries {
        for point in &geometry.vertices {
            for axis in 0..3 {
                minimum[axis] = minimum[axis].min(point[axis]);
                maximum[axis] = maximum[axis].max(point[axis]);
            }
            found = true;
        }
    }
    found.then(|| {
        let center = std::array::from_fn(|axis| (minimum[axis] + maximum[axis]) * 0.5);
        let radius = (0..3)
            .map(|axis| (maximum[axis] - center[axis]).powi(2))
            .sum::<f64>()
            .sqrt()
            .max(1.0);
        (center, radius)
    })
}

pub fn scale_extent(snapshot: &UniverseSnapshot, scale: &str) -> Option<SpatialExtent> {
    let chart_id = chart_for_scale(snapshot, None, scale);
    let (center, radius) = chart_id
        .and_then(|chart| chart_region(snapshot, Some(chart)))
        .or_else(|| scale_region(snapshot, scale))?;
    Some(SpatialExtent {
        chart_id,
        center,
        radius,
    })
}

pub fn scale_composite_extent(
    snapshot: &UniverseSnapshot,
    scale_floor: Option<&str>,
) -> Option<SpatialExtent> {
    let floor = scale_floor.and_then(crate::ui::scale_navigation::parse_scale_label);
    let mut minimum = [f64::INFINITY; 3];
    let mut maximum = [f64::NEG_INFINITY; 3];
    let mut found = false;
    for geometry in snapshot.spatial_geometry.iter().filter(|geometry| {
        floor.is_none_or(|floor| {
            crate::ui::scale_navigation::parse_scale_label(&geometry.scale)
                .is_none_or(|scale| scale >= floor)
        })
    }) {
        let projection = geometry_projection(snapshot, geometry, true);
        if !projection.visible {
            continue;
        }
        for point in &geometry.vertices {
            let Some(point) = projection.point(*point) else {
                continue;
            };
            for axis in 0..3 {
                minimum[axis] = minimum[axis].min(point[axis]);
                maximum[axis] = maximum[axis].max(point[axis]);
            }
            found = true;
        }
    }
    found.then(|| {
        let center = std::array::from_fn(|axis| (minimum[axis] + maximum[axis]) * 0.5);
        let radius = (0..3)
            .map(|axis| (maximum[axis] - center[axis]).powi(2))
            .sum::<f64>()
            .sqrt()
            .max(1.0);
        SpatialExtent {
            chart_id: composite_root_chart(snapshot),
            center,
            radius,
        }
    })
}

fn composite_root_chart(snapshot: &UniverseSnapshot) -> Option<SpatialChartId> {
    let mapped_sources = snapshot
        .spatial_chart_mappings
        .iter()
        .map(|mapping| mapping.source)
        .collect::<std::collections::BTreeSet<_>>();
    let roots = snapshot
        .spatial_charts
        .iter()
        .map(|chart| chart.id)
        .filter(|chart| !mapped_sources.contains(chart))
        .collect::<std::collections::BTreeSet<_>>();
    (roots.len() == 1).then(|| *roots.first().expect("one root chart"))
}

fn add(left: [f64; 3], right: [f64; 3]) -> [f64; 3] {
    std::array::from_fn(|axis| left[axis] + right[axis])
}
