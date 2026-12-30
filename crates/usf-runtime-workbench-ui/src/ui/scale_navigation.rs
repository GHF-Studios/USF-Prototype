//! Observer navigation through content-authored coordinate-chart mappings.
use crate::runtime::UniverseSnapshot;
use crate::ui::chart_transform::{apply_linear, inverse_linear, ChartTransform};
use crate::ui::viewport::{camera_basis, ViewMode, ViewState};
use usf_core::phenomenon::SpatialChartId;
use usf_core::runtime::SpatialChartMappingSnapshot;

/// Choose the chart at `scale` whose represented region is nearest the view
/// origin. Empty/pass-through charts remain navigable without geometry.
pub fn anchor_for_scale(
    view: &ViewState,
    snapshot: &UniverseSnapshot,
    scale: &str,
) -> Option<SpatialChartId> {
    let origin = view.observation_origin();
    snapshot
        .spatial_charts
        .iter()
        .filter(|chart| chart.scale == scale)
        .filter_map(|chart| {
            let center = snapshot
                .spatial_geometry
                .iter()
                .find(|geometry| geometry.chart_id == Some(chart.id))
                .and_then(|geometry| geometry_bounds(geometry))
                .map_or([0.0; 3], |(center, _)| center);
            let center = view.chart_anchor.map_or(Some(center), |anchor| {
                crate::ui::visualization::providers::chart_projection_in_chart(
                    snapshot, chart.id, anchor,
                )
                .point(center)
            })?;
            Some((chart.id, squared_distance(center, origin)))
        })
        .min_by(|left, right| left.1.total_cmp(&right.1))
        .map(|(id, _)| id)
}

/// Recover a composite observer after its active chart was removed. Chart
/// ancestry is authoritative here; an absent physical realization is normal.
pub fn reconcile_anchor(view: &mut ViewState, snapshot: &UniverseSnapshot, aspect: f32) -> bool {
    let floor = view
        .composite_scale_floor
        .as_deref()
        .and_then(parse_scale_label)
        .unwrap_or(i32::MIN);
    if view.chart_anchor.is_some_and(|anchor| {
        chart_scale(snapshot, anchor)
            .and_then(|scale| parse_scale_label(&scale))
            .is_some_and(|scale| scale >= floor)
    }) {
        return true;
    }
    let had_chart = view.chart_anchor.is_some();
    let Some(chart) = snapshot
        .spatial_charts
        .iter()
        .filter_map(|chart| {
            let scale = parse_scale_label(&chart.scale)?;
            (scale >= floor).then_some((scale, chart.id))
        })
        .max_by_key(|(scale, _)| *scale)
    else {
        return !had_chart;
    };
    view.chart_anchor = Some(chart.1);
    let (center, radius) = chart_extent(snapshot, chart.1).unwrap_or(([0.0; 3], 1.0));
    view.focus_extent(center, radius, aspect.max(0.01));
    true
}

/// Move through one authored mapping. Aperture geometry selects which child
/// chart is entered; the mapping's unit ratio performs the coordinate change.
pub fn step(
    view: &mut ViewState,
    snapshot: &UniverseSnapshot,
    toward_finer: bool,
) -> Option<String> {
    let anchor = view.chart_anchor?;
    let current_scale = chart_scale(snapshot, anchor)?;
    let current_scale_number = parse_scale_label(&current_scale)?;
    if toward_finer {
        let ray_direction = match view.mode {
            ViewMode::Xy => [0.0, 0.0, 1.0],
            ViewMode::Xz => [0.0, -1.0, 0.0],
            ViewMode::Yz => [1.0, 0.0, 0.0],
            ViewMode::Perspective => camera_basis(view).2,
        };
        let mapping = snapshot
            .spatial_chart_mappings
            .iter()
            .filter(|mapping| mapping.target == anchor)
            .filter(|mapping| {
                chart_scale(snapshot, mapping.source)
                    .and_then(|scale| parse_scale_label(&scale))
                    .is_some_and(|scale| scale < current_scale_number)
            })
            .filter_map(|mapping| {
                region_ray_distance(mapping, view.position, ray_direction)
                    .map(|distance| (mapping, distance))
            })
            .min_by(|(left, left_distance), (right, right_distance)| {
                left_distance
                    .total_cmp(right_distance)
                    .then_with(|| left.source.cmp(&right.source))
            })
            .map(|(mapping, _)| mapping)?;
        let transform = ChartTransform::from_chart_mapping(mapping)?;
        apply_view_transform(view, transform.inverse()?)?;
        view.chart_anchor = Some(mapping.source);
        chart_scale(snapshot, mapping.source)
    } else {
        let mapping = snapshot.spatial_chart_mappings.iter().find(|mapping| {
            mapping.source == anchor
                && chart_scale(snapshot, mapping.target)
                    .and_then(|scale| parse_scale_label(&scale))
                    .is_some_and(|scale| scale > current_scale_number)
        })?;
        let transform = ChartTransform::from_chart_mapping(mapping)?;
        apply_view_transform(view, transform)?;
        view.chart_anchor = Some(mapping.target);
        chart_scale(snapshot, mapping.target)
    }
}

pub fn chart_scale(snapshot: &UniverseSnapshot, id: SpatialChartId) -> Option<String> {
    snapshot
        .spatial_charts
        .iter()
        .find(|chart| chart.id == id)
        .map(|chart| chart.scale.clone())
}

fn chart_extent(snapshot: &UniverseSnapshot, chart: SpatialChartId) -> Option<([f64; 3], f64)> {
    snapshot
        .spatial_geometry
        .iter()
        .find(|geometry| geometry.chart_id == Some(chart))
        .and_then(geometry_bounds)
        .map(|(center, half)| {
            let radius = half.iter().map(|value| value * value).sum::<f64>().sqrt();
            (center, radius.max(0.01))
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

fn geometry_bounds(
    geometry: &crate::runtime::SpatialGeometrySnapshot,
) -> Option<([f64; 3], [f64; 3])> {
    if geometry.vertices.is_empty() {
        return None;
    }
    let mut minimum = [f64::INFINITY; 3];
    let mut maximum = [f64::NEG_INFINITY; 3];
    for point in &geometry.vertices {
        for axis in 0..3 {
            minimum[axis] = minimum[axis].min(point[axis]);
            maximum[axis] = maximum[axis].max(point[axis]);
        }
    }
    Some((
        std::array::from_fn(|axis| (minimum[axis] + maximum[axis]) * 0.5),
        std::array::from_fn(|axis| (maximum[axis] - minimum[axis]) * 0.5),
    ))
}

fn region_ray_distance(
    mapping: &SpatialChartMappingSnapshot,
    origin: [f64; 3],
    direction: [f64; 3],
) -> Option<f64> {
    let (center, half, basis) = (
        mapping.source_region_center?,
        mapping.source_region_half_extent?,
        mapping.source_basis_in_target?,
    );
    if half
        .iter()
        .any(|extent| !extent.is_finite() || *extent <= 0.0)
    {
        return None;
    }
    let inverse = inverse_linear(basis)?;
    let local_origin = apply_linear(inverse, subtract(origin, center));
    let local_direction = apply_linear(inverse, direction);
    let mut entry = 0.0_f64;
    let mut exit = f64::INFINITY;
    for axis in 0..3 {
        if local_direction[axis].abs() <= f64::EPSILON {
            if local_origin[axis].abs() > half[axis] {
                return None;
            }
            continue;
        }
        let first = (-half[axis] - local_origin[axis]) / local_direction[axis];
        let second = (half[axis] - local_origin[axis]) / local_direction[axis];
        entry = entry.max(first.min(second));
        exit = exit.min(first.max(second));
        if exit < entry {
            return None;
        }
    }
    (exit >= 0.0).then_some(entry.max(0.0))
}

pub(crate) fn parse_scale_label(label: &str) -> Option<i32> {
    label.strip_prefix('S').unwrap_or(label).parse().ok()
}

fn squared_distance(left: [f64; 3], right: [f64; 3]) -> f64 {
    (0..3).map(|axis| (left[axis] - right[axis]).powi(2)).sum()
}

/// Apply the same chart transform to position and the full camera frame.
/// Yaw and pitch determine heading; roll preserves the mapped up direction.
pub(crate) fn apply_view_transform(view: &mut ViewState, transform: ChartTransform) -> Option<()> {
    let (_, up, forward) = camera_basis(view);
    let position = transform.point(view.position);
    let focus_point = transform.point(view.focus_point);
    if position
        .iter()
        .chain(focus_point.iter())
        .any(|value| !value.is_finite())
    {
        return None;
    }
    let forward = normalize(apply_linear(transform.linear, forward))?;
    let mapped_up = apply_linear(transform.linear, up);
    let scale = length(mapped_up);
    if !scale.is_finite() || scale <= f64::EPSILON {
        return None;
    }
    view.position = position;
    view.focus_point = focus_point;
    view.yaw = (-forward[1]).atan2(-forward[0]);
    view.pitch = (-forward[2]).asin().clamp(-1.55, 1.55);
    view.roll = 0.0;
    let (right, up, _) = camera_basis(view);
    let mapped_up = normalize(mapped_up)?;
    view.roll = (-dot(mapped_up, right)).atan2(dot(mapped_up, up));
    if view.mode == ViewMode::Perspective {
        view.boom_length = length(subtract(view.position, view.focus_point)).max(0.01);
    } else {
        view.range = (view.range * scale).clamp(0.01, 1.0e6);
    }
    Some(())
}

fn normalize(vector: [f64; 3]) -> Option<[f64; 3]> {
    let length = length(vector);
    (length.is_finite() && length > f64::EPSILON).then(|| vector.map(|value| value / length))
}

fn subtract(left: [f64; 3], right: [f64; 3]) -> [f64; 3] {
    std::array::from_fn(|axis| left[axis] - right[axis])
}

fn length(value: [f64; 3]) -> f64 {
    value
        .iter()
        .map(|component| component * component)
        .sum::<f64>()
        .sqrt()
}

fn dot(left: [f64; 3], right: [f64; 3]) -> f64 {
    left.iter()
        .zip(right)
        .map(|(left, right)| left * right)
        .sum()
}
