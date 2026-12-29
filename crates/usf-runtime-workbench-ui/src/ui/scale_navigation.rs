//! Observer navigation through adjacent, content-authored spatial charts.
use crate::runtime::{SpatialGeometrySnapshot, UniverseSnapshot};
use crate::ui::chart_transform::{ChartTransform, apply_linear, geometry_bounds, inverse_linear};
use crate::ui::viewport::{ViewMode, ViewState, camera_basis};
use usf_core::phenomenon::RealizationId;
use usf_core::runtime::SpatialChartMappingSnapshot;

/// Choose the realization at `scale` nearest the current observation origin.
pub fn anchor_for_scale(
    view: &ViewState,
    snapshot: &UniverseSnapshot,
    scale: &str,
) -> Option<RealizationId> {
    let origin = view.observation_origin();
    snapshot
        .spatial_geometry
        .iter()
        .filter(|geometry| geometry.scale == scale)
        .filter_map(|geometry| {
            let id = geometry.realization_id?;
            let (center, _) = geometry_bounds(geometry)?;
            Some((id, squared_distance(center, origin)))
        })
        .min_by(|left, right| left.1.total_cmp(&right.1))
        .map(|(id, _)| id)
}

/// Recover a composite observer after its active realization was removed.
/// Returns false when an existing chart was lost and no valid replacement is
/// available: the camera pose still belongs to the old chart and must not be
/// published as an unanchored demand.
pub fn reconcile_anchor(view: &mut ViewState, snapshot: &UniverseSnapshot, aspect: f32) -> bool {
    let floor = view
        .composite_scale_floor
        .as_deref()
        .and_then(parse_scale_label)
        .unwrap_or(i32::MIN);
    if view.composite_chart_anchor.is_some_and(|anchor| {
        geometry_for(snapshot, anchor).is_some_and(|geometry| {
            parse_scale_label(&geometry.scale).is_some_and(|scale| scale >= floor)
        })
    }) {
        return true;
    }
    let had_chart = view.composite_chart_anchor.is_some();
    let replacement = snapshot
        .spatial_geometry
        .iter()
        .filter_map(|geometry| {
            let id = geometry.realization_id?;
            let scale = parse_scale_label(&geometry.scale)?;
            let bounds = geometry_bounds(geometry)?;
            (scale >= floor).then_some((scale, id, bounds))
        })
        .max_by(|left, right| left.0.cmp(&right.0).then_with(|| right.1.cmp(&left.1)));
    let Some((_, id, (center, half_extent))) = replacement else {
        return !had_chart;
    };
    view.composite_chart_anchor = Some(id);
    view.focus_extent(center, length(half_extent).max(0.01), aspect.max(0.01));
    true
}

/// Move the observer through exactly one authored chart mapping.
/// Finer navigation enters the first direct child region along the viewport's
/// center ray. If the ray misses every child, navigation stays in the current
/// chart instead of choosing an unrelated nearest region. Coarser navigation
/// follows the active child's direct mapping back to its parent chart.
pub fn step(
    view: &mut ViewState,
    snapshot: &UniverseSnapshot,
    toward_finer: bool,
    aspect: f32,
) -> Option<String> {
    let anchor = view.composite_chart_anchor?;
    if toward_finer {
        let current_scale = realization_scale(snapshot, anchor)?;
        let current_scale_number = parse_scale_label(&current_scale)?;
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
                realization_scale(snapshot, mapping.source)
                    .and_then(|scale| parse_scale_label(&scale))
                    .is_some_and(|scale| scale < current_scale_number)
            })
            .filter_map(|mapping| {
                region_ray_distance(mapping, view.position, ray_direction)
                    .map(|distance| (mapping, distance))
            })
            .min_by(
                |(left_mapping, left_distance), (right_mapping, right_distance)| {
                    left_distance
                        .total_cmp(right_distance)
                        .then_with(|| left_mapping.source.cmp(&right_mapping.source))
                },
            )
            .map(|(mapping, _)| mapping)?;
        let source_geometry = geometry_for(snapshot, mapping.source)?;
        let transform = ChartTransform::from_mapping(source_geometry, mapping)?;
        apply_view_transform(view, transform.inverse()?)?;
        let (center, half) = geometry_bounds(source_geometry)?;
        let radius = length(half).max(0.01);
        view.focus_extent(center, radius, aspect.max(0.01));
        view.composite_chart_anchor = Some(mapping.source);
        realization_scale(snapshot, mapping.source)
    } else {
        let current_scale = realization_scale(snapshot, anchor)?;
        let current_scale_number = parse_scale_label(&current_scale)?;
        let mapping = snapshot.spatial_chart_mappings.iter().find(|mapping| {
            mapping.source == anchor
                && realization_scale(snapshot, mapping.target)
                    .and_then(|scale| parse_scale_label(&scale))
                    .is_some_and(|scale| scale > current_scale_number)
        })?;
        let source_geometry = geometry_for(snapshot, mapping.source)?;
        let transform = ChartTransform::from_mapping(source_geometry, mapping)?;
        apply_view_transform(view, transform)?;
        view.composite_chart_anchor = Some(mapping.target);
        realization_scale(snapshot, mapping.target)
    }
}

pub fn realization_scale(snapshot: &UniverseSnapshot, id: RealizationId) -> Option<String> {
    geometry_for(snapshot, id).map(|geometry| geometry.scale.clone())
}

fn geometry_for(
    snapshot: &UniverseSnapshot,
    realization: RealizationId,
) -> Option<&SpatialGeometrySnapshot> {
    snapshot
        .spatial_geometry
        .iter()
        .find(|geometry| geometry.realization_id == Some(realization))
}

fn region_ray_distance(
    mapping: &SpatialChartMappingSnapshot,
    origin: [f64; 3],
    direction: [f64; 3],
) -> Option<f64> {
    let (Some(center), Some(half), Some(basis)) = (
        mapping.source_region_center,
        mapping.source_region_half_extent,
        mapping.source_basis_in_target,
    ) else {
        return None;
    };
    let Some(inverse) = inverse_linear(basis) else {
        return None;
    };
    if origin
        .iter()
        .chain(half.iter())
        .any(|value| !value.is_finite())
        || half.iter().any(|extent| *extent <= 0.0)
    {
        return None;
    }
    let local_origin = apply_linear(inverse, subtract(origin, center));
    let local_direction = apply_linear(inverse, direction);
    if local_origin
        .iter()
        .chain(local_direction.iter())
        .any(|value| !value.is_finite())
    {
        return None;
    }
    let mut entry = 0.0_f64;
    let mut exit = f64::INFINITY;
    for axis in 0..3 {
        let extent = half[axis];
        let axis_origin = local_origin[axis];
        let axis_direction = local_direction[axis];
        if axis_direction.abs() <= f64::EPSILON {
            if axis_origin.abs() > extent {
                return None;
            }
            continue;
        }
        let first = (-extent - axis_origin) / axis_direction;
        let second = (extent - axis_origin) / axis_direction;
        entry = entry.max(first.min(second));
        exit = exit.min(first.max(second));
        if entry > exit {
            return None;
        }
    }
    (exit >= 0.0 && entry.is_finite()).then_some(entry.max(0.0))
}

pub(crate) fn apply_view_transform(view: &mut ViewState, transform: ChartTransform) -> Option<()> {
    let (right, up, forward) = camera_basis(view);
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
    let mapped_right = apply_linear(transform.linear, right);
    let scale = length(mapped_up);
    if !scale.is_finite() || scale <= f64::EPSILON || !normalize(mapped_right).is_some() {
        return None;
    }
    view.position = position;
    view.focus_point = focus_point;
    view.yaw = (-forward[1]).atan2(-forward[0]);
    view.pitch = (-forward[2]).asin().clamp(-1.55, 1.55);
    if view.mode == crate::ui::viewport::ViewMode::Perspective {
        view.boom_length = distance(view.position, view.focus_point).max(0.01);
    } else {
        view.range = (view.range * scale).clamp(0.01, 1.0e6);
    }
    Some(())
}

fn normalize(vector: [f64; 3]) -> Option<[f64; 3]> {
    let length = length(vector);
    (length.is_finite() && length > f64::EPSILON).then(|| scale(vector, length.recip()))
}

fn length(vector: [f64; 3]) -> f64 {
    vector.iter().map(|value| value * value).sum::<f64>().sqrt()
}

fn distance(left: [f64; 3], right: [f64; 3]) -> f64 {
    length(subtract(left, right))
}

fn squared_distance(left: [f64; 3], right: [f64; 3]) -> f64 {
    subtract(left, right)
        .iter()
        .map(|value| value * value)
        .sum()
}

fn subtract(left: [f64; 3], right: [f64; 3]) -> [f64; 3] {
    std::array::from_fn(|axis| left[axis] - right[axis])
}

fn scale(vector: [f64; 3], value: f64) -> [f64; 3] {
    vector.map(|component| component * value)
}

pub(crate) fn parse_scale_label(label: &str) -> Option<i32> {
    label.strip_prefix('S').unwrap_or(label).parse().ok()
}
