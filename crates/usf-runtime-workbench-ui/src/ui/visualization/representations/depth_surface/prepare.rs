use super::super::screen_space_detail::{ScreenFootprint, ScreenSpaceDetailPolicy};
use super::{rgba, view_depth, world_to_clip, SurfaceGroup};
use crate::ui::chart_transform::ChartTransform;
use crate::ui::scale_navigation::apply_view_transform;
use crate::ui::viewport::{self, ViewMode, ViewState};
use crate::ui::visualization::GeometryRenderMapping;
use eframe::egui::Rect;
use std::collections::BTreeMap;
use usf_core::phenomenon::SpatialChartId;

#[derive(Clone, Copy)]
pub(super) struct Vertex {
    clip: [f32; 4],
    color: [f32; 4],
    depth: f32,
}

pub(super) struct PreparedGroup {
    pub(super) vertices: Vec<f32>,
    pub(super) triangle_count: i32,
    pub(super) line_start: i32,
    pub(super) line_count: i32,
    pub(super) selected_line_start: i32,
    pub(super) selected_line_count: i32,
    pub(super) depth: DepthEncoding,
    pub(super) aperture: Vec<f32>,
    pub(super) children: Vec<PreparedGroup>,
}

#[derive(Clone, Copy)]
pub(super) struct DepthEncoding {
    pub(super) perspective: bool,
    // Perspective vertices store depth / depth_scale in both clip.w and the
    // depth varying. The geometric midpoint keeps the full accepted depth span
    // balanced around 1 instead of forcing the nearest depth toward zero.
    pub(super) depth_scale: f64,
    pub(super) log_depth_scale: f32,
    pub(super) log_far_depth: f32,
    pub(super) near: f64,
    pub(super) far: f64,
    pub(super) ortho_min: f64,
    pub(super) ortho_span: f64,
}

pub(super) struct SurfaceGroupTree {
    pub(super) roots: Vec<usize>,
    children_by_parent: BTreeMap<usize, Vec<usize>>,
}

impl SurfaceGroupTree {
    pub(super) fn build(groups: &[SurfaceGroup]) -> Self {
        let mut chart_groups = BTreeMap::<SpatialChartId, usize>::new();
        for (index, group) in groups.iter().enumerate() {
            if let Some(chart) = group.chart_id {
                chart_groups.entry(chart).or_insert(index);
            }
        }
        let mut roots = Vec::new();
        let mut children_by_parent = BTreeMap::<usize, Vec<usize>>::new();
        for (index, group) in groups.iter().enumerate() {
            let parent = group
                .mapping
                .as_ref()
                .and_then(|mapping| chart_groups.get(&mapping.target))
                .copied();
            if let Some(parent) = parent {
                children_by_parent.entry(parent).or_default().push(index);
            } else {
                roots.push(index);
            }
        }
        if roots.is_empty() {
            roots.extend(0..groups.len());
        }
        Self {
            roots,
            children_by_parent,
        }
    }
}

pub(super) fn prepare_group(
    groups: &[SurfaceGroup],
    index: usize,
    group_tree: &SurfaceGroupTree,
    parent_view: Option<&ViewState>,
    parent_depth: Option<DepthEncoding>,
    view: &ViewState,
    anchored_views: &BTreeMap<SpatialChartId, ViewState>,
    rect: Rect,
    inherited_screen_region: &[[f64; 2]],
    ancestors: &mut Vec<SpatialChartId>,
    lod_detail_visible: &mut BTreeMap<(u64, u64), bool>,
) -> PreparedGroup {
    let group = &groups[index];
    let anchored_view = group.chart_id.and_then(|id| anchored_views.get(&id));
    let mut local_view = anchored_view
        .cloned()
        .or_else(|| parent_view.cloned())
        .unwrap_or_else(|| view.clone());
    if parent_view.is_some() && anchored_view.is_none() {
        if let (Some(parent_view), Some(mapping)) = (parent_view, group.mapping.as_ref()) {
            let mapped = ChartTransform::from_render_mapping(mapping)
                .and_then(ChartTransform::inverse)
                .is_some_and(|transform| {
                    local_view = parent_view.clone();
                    apply_view_transform(&mut local_view, transform).is_some()
                });
            if !mapped {
                if let Some((center, half)) = group_bounds(group) {
                    let radius = half.iter().map(|value| value * value).sum::<f64>().sqrt();
                    local_view.focus_extent(center, radius, rect.width() / rect.height().max(1.0));
                }
            }
        }
    }
    // A pass-through chart can have no triangles of its own while still
    // carrying child apertures. Use those aperture corners to establish its
    // local depth interval; otherwise the generic empty-geometry fallback can
    // clip a valid descendant to an arbitrary 0.1–1.1 range.
    let child_aperture_points = group_tree
        .children_by_parent
        .get(&index)
        .into_iter()
        .flatten()
        .filter_map(|child_index| groups[*child_index].mapping.as_ref())
        .flat_map(mapped_aperture_corners)
        .collect::<Vec<_>>();
    let prepared = prepare_vertices(group, &local_view, rect, &child_aperture_points);
    if let Some(id) = group.chart_id {
        ancestors.push(id);
    }
    let mut direct_children = group_tree
        .children_by_parent
        .get(&index)
        .into_iter()
        .flatten()
        .filter_map(|child_index| {
            let child = &groups[*child_index];
            let mapping = child.mapping.as_ref()?;
            if child.chart_id.is_some_and(|id| ancestors.contains(&id)) {
                return None;
            }
            let relation = (mapping.source.get(), mapping.target.get());
            let child_screen_region = child_detail_region(
                mapping,
                &local_view,
                rect,
                inherited_screen_region,
                relation,
                lod_detail_visible,
            )?;
            Some((*child_index, child_screen_region))
        })
        .collect::<Vec<_>>();
    direct_children.sort_by(|left, right| {
        let left_depth = groups[left.0]
            .mapping
            .as_ref()
            .map(|mapping| view_depth(mapping.target_center, &local_view))
            .unwrap_or_default();
        let right_depth = groups[right.0]
            .mapping
            .as_ref()
            .map(|mapping| view_depth(mapping.target_center, &local_view))
            .unwrap_or_default();
        match local_view.mode {
            ViewMode::Perspective => right_depth.total_cmp(&left_depth),
            ViewMode::Xy | ViewMode::Xz | ViewMode::Yz => left_depth.total_cmp(&right_depth),
        }
    });
    let children = direct_children
        .iter()
        .map(|(child_index, child_screen_region)| {
            prepare_group(
                groups,
                *child_index,
                group_tree,
                Some(&local_view),
                Some(prepared.depth),
                view,
                anchored_views,
                rect,
                child_screen_region,
                ancestors,
                lod_detail_visible,
            )
        })
        .collect();
    if group.chart_id.is_some() {
        ancestors.pop();
    }
    let aperture = group
        .mapping
        .as_ref()
        .and_then(|mapping| {
            aperture_vertices(
                mapping,
                parent_view.unwrap_or(view),
                rect,
                parent_depth.unwrap_or(prepared.depth),
            )
        })
        .unwrap_or_default();
    PreparedGroup {
        vertices: prepared.vertices,
        triangle_count: prepared.triangle_count,
        line_start: prepared.line_start,
        line_count: prepared.line_count,
        selected_line_start: prepared.selected_line_start,
        selected_line_count: prepared.selected_line_count,
        depth: prepared.depth,
        aperture,
        children,
    }
}

/// A nested scale chart is presentation detail: only open it when the mapped
/// region can occupy enough *visible* pixels to show that detail. The region
/// is intersected with every ancestor aperture before measuring it, and the
/// distinct enter and exit thresholds keep it from flickering at the boundary.
fn child_detail_region(
    mapping: &GeometryRenderMapping,
    view: &ViewState,
    rect: Rect,
    inherited_screen_region: &[[f64; 2]],
    relation: (u64, u64),
    state: &mut BTreeMap<(u64, u64), bool>,
) -> Option<Vec<[f64; 2]>> {
    let corners = mapped_aperture_corners(mapping);
    let candidate = projected_box_polygon(&corners, view, rect);
    let visible = clip_polygon_to_convex_polygon(candidate, inherited_screen_region);
    let Some(footprint) = polygon_footprint(&visible, rect) else {
        state.insert(relation, false);
        return None;
    };
    let was_visible = state.get(&relation).copied().unwrap_or(false);
    let is_visible = ScreenSpaceDetailPolicy::WORKBENCH_DEFAULT.resolves(footprint, was_visible);
    state.insert(relation, is_visible);
    is_visible.then_some(visible)
}

/// Measure the visible screen silhouette rather than its axis-aligned bounds.
/// The latter overstates detail demand for a narrow or edge-on region.
fn projected_box_polygon(corners: &[[f64; 3]], view: &ViewState, rect: Rect) -> Vec<[f64; 2]> {
    let near = viewport::VIEW_NEAR_CLIP;
    let far = viewport::VIEW_DEMAND_FAR;
    const EDGES: [[usize; 2]; 12] = [
        [0, 1],
        [0, 2],
        [0, 4],
        [1, 3],
        [1, 5],
        [2, 3],
        [2, 6],
        [3, 7],
        [4, 5],
        [4, 6],
        [5, 7],
        [6, 7],
    ];

    let mut projected = corners
        .iter()
        .filter(|point| {
            view.mode != ViewMode::Perspective
                || (view_depth(**point, view) >= near && view_depth(**point, view) <= far)
        })
        .filter_map(|point| projected_xy(*point, view, rect))
        .collect::<Vec<_>>();

    // Include edges crossing either perspective depth bound. Without their
    // intersections, a clipped sliver can disappear from the silhouette and
    // make an otherwise visible aperture fail its detail threshold.
    if view.mode == ViewMode::Perspective {
        for [start, end] in EDGES {
            let a = corners[start];
            let b = corners[end];
            let depth_a = view_depth(a, view);
            let depth_b = view_depth(b, view);
            for clip_depth in [near, far] {
                if (depth_a < clip_depth && depth_b > clip_depth)
                    || (depth_b < clip_depth && depth_a > clip_depth)
                {
                    let t = (clip_depth - depth_a) / (depth_b - depth_a);
                    let point = std::array::from_fn(|axis| a[axis] + (b[axis] - a[axis]) * t);
                    if let Some(point) = projected_xy(point, view, rect) {
                        projected.push(point);
                    }
                }
            }
        }
    }

    let hull = convex_hull(projected);
    if hull.len() < 3 {
        return Vec::new();
    }
    clip_polygon_to_viewport(hull)
}

fn polygon_footprint(polygon: &[[f64; 2]], rect: Rect) -> Option<ScreenFootprint> {
    if polygon.len() < 3 {
        return None;
    }
    let visible = polygon;
    if visible.len() < 3 {
        return None;
    }
    let min_x = visible
        .iter()
        .map(|point| point[0])
        .fold(f64::INFINITY, f64::min);
    let max_x = visible
        .iter()
        .map(|point| point[0])
        .fold(f64::NEG_INFINITY, f64::max);
    let min_y = visible
        .iter()
        .map(|point| point[1])
        .fold(f64::INFINITY, f64::min);
    let max_y = visible
        .iter()
        .map(|point| point[1])
        .fold(f64::NEG_INFINITY, f64::max);
    let width = (max_x - min_x) * 0.5 * f64::from(rect.width());
    let height = (max_y - min_y) * 0.5 * f64::from(rect.height());
    let twice_area = visible
        .iter()
        .zip(visible.iter().cycle().skip(1))
        .take(visible.len())
        .map(|(a, b)| a[0] * b[1] - b[0] * a[1])
        .sum::<f64>()
        .abs();
    let area = twice_area * 0.125 * f64::from(rect.width()) * f64::from(rect.height());
    (width.is_finite() && height.is_finite() && area.is_finite()).then_some(ScreenFootprint {
        width,
        height,
        area,
    })
}

/// Intersect two convex polygons in normalized viewport coordinates. Both
/// inputs are convex screen-space silhouettes, so Sutherland–Hodgman clipping
/// gives the exact aperture overlap needed by the LOD estimate.
fn clip_polygon_to_convex_polygon(mut subject: Vec<[f64; 2]>, clip: &[[f64; 2]]) -> Vec<[f64; 2]> {
    if subject.len() < 3 || clip.len() < 3 {
        return Vec::new();
    }
    let signed_area = clip
        .iter()
        .zip(clip.iter().cycle().skip(1))
        .take(clip.len())
        .map(|(a, b)| a[0] * b[1] - b[0] * a[1])
        .sum::<f64>();
    let orientation = if signed_area >= 0.0 { 1.0 } else { -1.0 };
    for (a, b) in clip
        .iter()
        .copied()
        .zip(clip.iter().copied().cycle().skip(1))
        .take(clip.len())
    {
        if subject.is_empty() {
            break;
        }
        let input = std::mem::take(&mut subject);
        let signed_distance = |point: [f64; 2]| {
            orientation * ((b[0] - a[0]) * (point[1] - a[1]) - (b[1] - a[1]) * (point[0] - a[0]))
        };
        let mut previous = *input.last().expect("non-empty subject checked");
        let mut previous_distance = signed_distance(previous);
        for current in input {
            let current_distance = signed_distance(current);
            let previous_inside = previous_distance >= -1.0e-12;
            let current_inside = current_distance >= -1.0e-12;
            if previous_inside != current_inside {
                let denominator = previous_distance - current_distance;
                if denominator.abs() > f64::EPSILON {
                    let t = (previous_distance / denominator).clamp(0.0, 1.0);
                    subject.push([
                        previous[0] + (current[0] - previous[0]) * t,
                        previous[1] + (current[1] - previous[1]) * t,
                    ]);
                }
            }
            if current_inside {
                subject.push(current);
            }
            previous = current;
            previous_distance = current_distance;
        }
    }
    subject
}

fn projected_xy(point: [f64; 3], view: &ViewState, rect: Rect) -> Option<[f64; 2]> {
    let near = viewport::VIEW_NEAR_CLIP;
    let far = viewport::VIEW_DEMAND_FAR;
    let clip = world_to_clip(
        point,
        view,
        rect,
        near,
        far,
        projection_depth_scale(near, far),
    )?;
    if !clip.iter().all(|coordinate| coordinate.is_finite()) || clip[3] <= 0.0 {
        return None;
    }
    let point = [f64::from(clip[0] / clip[3]), f64::from(clip[1] / clip[3])];
    point
        .iter()
        .all(|coordinate| coordinate.is_finite())
        .then_some(point)
}

fn convex_hull(mut points: Vec<[f64; 2]>) -> Vec<[f64; 2]> {
    points.sort_by(|a, b| a[0].total_cmp(&b[0]).then_with(|| a[1].total_cmp(&b[1])));
    points.dedup_by(|a, b| (a[0] - b[0]).abs() <= 1.0e-12 && (a[1] - b[1]).abs() <= 1.0e-12);
    if points.len() <= 2 {
        return points;
    }
    let cross = |origin: [f64; 2], a: [f64; 2], b: [f64; 2]| {
        (a[0] - origin[0]) * (b[1] - origin[1]) - (a[1] - origin[1]) * (b[0] - origin[0])
    };
    let mut lower = Vec::new();
    for point in points.iter().copied() {
        while lower.len() >= 2
            && cross(lower[lower.len() - 2], lower[lower.len() - 1], point) <= 0.0
        {
            lower.pop();
        }
        lower.push(point);
    }
    let mut upper = Vec::new();
    for point in points.iter().copied().rev() {
        while upper.len() >= 2
            && cross(upper[upper.len() - 2], upper[upper.len() - 1], point) <= 0.0
        {
            upper.pop();
        }
        upper.push(point);
    }
    lower.pop();
    upper.pop();
    lower.extend(upper);
    lower
}

fn clip_polygon_to_viewport(mut polygon: Vec<[f64; 2]>) -> Vec<[f64; 2]> {
    for (axis, bound, keep_greater) in [
        (0, -1.0, true),
        (0, 1.0, false),
        (1, -1.0, true),
        (1, 1.0, false),
    ] {
        if polygon.is_empty() {
            return polygon;
        }
        let input = std::mem::take(&mut polygon);
        let mut previous = *input.last().expect("non-empty polygon checked");
        let mut previous_inside = if keep_greater {
            previous[axis] >= bound
        } else {
            previous[axis] <= bound
        };
        for current in input {
            let current_inside = if keep_greater {
                current[axis] >= bound
            } else {
                current[axis] <= bound
            };
            if current_inside != previous_inside {
                let delta = current[axis] - previous[axis];
                if delta.abs() > f64::EPSILON {
                    let t = (bound - previous[axis]) / delta;
                    polygon.push([
                        previous[0] + (current[0] - previous[0]) * t,
                        previous[1] + (current[1] - previous[1]) * t,
                    ]);
                }
            }
            if current_inside {
                polygon.push(current);
            }
            previous = current;
            previous_inside = current_inside;
        }
    }
    polygon
}

fn group_bounds(group: &SurfaceGroup) -> Option<([f64; 3], [f64; 3])> {
    let points = group
        .triangles
        .iter()
        .flat_map(|triangle| triangle.points)
        .chain(group.edges.iter().flat_map(|edge| [edge.start, edge.end]))
        .collect::<Vec<_>>();
    if points.is_empty() {
        return group
            .mapping
            .as_ref()
            .map(|mapping| (mapping.source_center, mapping.source_half_extent));
    }
    let min: [f64; 3] = std::array::from_fn(|axis| {
        points
            .iter()
            .map(|point| point[axis])
            .fold(f64::INFINITY, f64::min)
    });
    let max: [f64; 3] = std::array::from_fn(|axis| {
        points
            .iter()
            .map(|point| point[axis])
            .fold(f64::NEG_INFINITY, f64::max)
    });
    let center = std::array::from_fn(|axis| (min[axis] + max[axis]) * 0.5);
    let half = std::array::from_fn(|axis| ((max[axis] - min[axis]) * 0.5).max(1.0e-6));
    Some((center, half))
}

struct PreparedGeometry {
    vertices: Vec<f32>,
    triangle_count: i32,
    line_start: i32,
    line_count: i32,
    selected_line_start: i32,
    selected_line_count: i32,
    depth: DepthEncoding,
}

fn prepare_vertices(
    group: &SurfaceGroup,
    view: &ViewState,
    rect: Rect,
    pass_through_depth_points: &[[f64; 3]],
) -> PreparedGeometry {
    let perspective = view.mode == ViewMode::Perspective;
    let mut depths = group
        .triangles
        .iter()
        .flat_map(|triangle| triangle.points)
        .chain(group.edges.iter().flat_map(|edge| [edge.start, edge.end]))
        .map(|point| view_depth(point, view))
        .filter(|depth| depth.is_finite() && (!perspective || *depth > 0.0))
        .collect::<Vec<_>>();
    if depths.is_empty() {
        depths.extend(
            pass_through_depth_points
                .iter()
                .map(|point| view_depth(*point, view))
                .filter(|depth| depth.is_finite() && (!perspective || *depth > 0.0)),
        );
    }
    let closest = depths
        .iter()
        .copied()
        .filter(|depth| *depth > 0.0)
        .fold(f64::INFINITY, f64::min);
    let near = if closest.is_finite() {
        (closest * 0.5).max(1.0e-3)
    } else {
        0.1
    };
    let far = depths
        .iter()
        .copied()
        .fold(near + 1.0, f64::max)
        .mul_add(1.01, 0.0)
        .max(near + 1.0);
    // Empty groups still need a finite encoding because their prepared depth
    // is passed to descendant charts even when they have no own vertices.
    let ortho_min = depths.iter().copied().fold(f64::INFINITY, f64::min);
    let ortho_max = depths.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let (ortho_min, ortho_max) = if ortho_min.is_finite() && ortho_max.is_finite() {
        (ortho_min, ortho_max)
    } else {
        (0.0, 1.0)
    };
    let ortho_span = (ortho_max - ortho_min).max(f64::EPSILON);
    // Center the projected depth interval in f32's exponent range. For the
    // supported 70-decade local span, both near and far clip.w remain normal
    // f32 values, so perspective division and the log-depth input retain
    // relative precision at both ends.
    let depth_scale = projection_depth_scale(near, far);
    let log_depth_scale = depth_scale.log2() as f32;
    let log_far_depth = (1.0 + far).log2() as f32;
    let depth_for = |point: [f64; 3]| {
        if perspective {
            (view_depth(point, view).max(0.0) / depth_scale) as f32
        } else {
            ((ortho_max - view_depth(point, view)) / ortho_span) as f32
        }
    };
    let mut vertices = Vec::new();
    for triangle in &group.triangles {
        let clipped = if perspective {
            clip_polygon_to_depth(&triangle.points, view, near, far)
        } else {
            triangle.points.to_vec()
        };
        if clipped.len() < 3 {
            continue;
        }
        let first = clipped[0];
        for index in 1..(clipped.len() - 1) {
            let points = [first, clipped[index], clipped[index + 1]];
            let projected = points
                .into_iter()
                .filter_map(|point| {
                    world_to_clip(point, view, rect, near, far, depth_scale).map(|clip| Vertex {
                        clip,
                        color: rgba(triangle.color),
                        depth: depth_for(point),
                    })
                })
                .collect::<Vec<_>>();
            if projected.len() == 3 {
                vertices.extend(projected);
            }
        }
    }
    let triangle_count = vertices.len() as i32;
    let mut ordinary = Vec::new();
    let mut selected = Vec::new();
    for edge in &group.edges {
        let (start_point, end_point) = if perspective {
            let Some(clipped) = clip_segment_to_depth(edge.start, edge.end, view, near, far) else {
                continue;
            };
            clipped
        } else {
            (edge.start, edge.end)
        };
        let (Some(start), Some(end)) = (
            world_to_clip(start_point, view, rect, near, far, depth_scale),
            world_to_clip(end_point, view, rect, near, far, depth_scale),
        ) else {
            continue;
        };
        let lines = if edge.width > 1.0 {
            &mut selected
        } else {
            &mut ordinary
        };
        lines.extend([
            Vertex {
                clip: start,
                color: rgba(edge.color),
                depth: depth_for(start_point),
            },
            Vertex {
                clip: end,
                color: rgba(edge.color),
                depth: depth_for(end_point),
            },
        ]);
    }
    let line_start = triangle_count;
    let line_count = ordinary.len() as i32;
    let selected_line_start = line_start + line_count;
    let selected_line_count = selected.len() as i32;
    vertices.extend(ordinary);
    vertices.extend(selected);
    let mut packed = Vec::with_capacity(vertices.len() * 9);
    for vertex in vertices {
        packed.extend_from_slice(&vertex.clip);
        packed.extend_from_slice(&vertex.color);
        packed.push(vertex.depth);
    }
    PreparedGeometry {
        depth: DepthEncoding {
            perspective,
            depth_scale,
            log_depth_scale,
            log_far_depth,
            near,
            far,
            ortho_min,
            ortho_span,
        },
        vertices: packed,
        triangle_count,
        line_start,
        line_count,
        selected_line_start,
        selected_line_count,
    }
}

fn clip_polygon_to_depth(
    points: &[[f64; 3]],
    view: &ViewState,
    near: f64,
    far: f64,
) -> Vec<[f64; 3]> {
    let polygon = clip_depth_plane(points.to_vec(), view, near, true);
    clip_depth_plane(polygon, view, far, false)
}

fn clip_depth_plane(
    polygon: Vec<[f64; 3]>,
    view: &ViewState,
    bound: f64,
    keep_greater: bool,
) -> Vec<[f64; 3]> {
    let Some(mut previous) = polygon.last().copied() else {
        return Vec::new();
    };
    let mut previous_depth = view_depth(previous, view);
    let mut previous_inside = if keep_greater {
        previous_depth >= bound
    } else {
        previous_depth <= bound
    };
    let mut clipped = Vec::with_capacity(polygon.len() + 1);
    for current in polygon {
        let current_depth = view_depth(current, view);
        let current_inside = if keep_greater {
            current_depth >= bound
        } else {
            current_depth <= bound
        };
        if previous_inside != current_inside {
            let denominator = current_depth - previous_depth;
            if denominator.is_finite() && denominator.abs() > f64::EPSILON {
                let t = (bound - previous_depth) / denominator;
                clipped.push(std::array::from_fn(|axis| {
                    previous[axis] + (current[axis] - previous[axis]) * t
                }));
            }
        }
        if current_inside {
            clipped.push(current);
        }
        previous = current;
        previous_depth = current_depth;
        previous_inside = current_inside;
    }
    clipped
}

fn clip_segment_to_depth(
    start: [f64; 3],
    end: [f64; 3],
    view: &ViewState,
    near: f64,
    far: f64,
) -> Option<([f64; 3], [f64; 3])> {
    let start_depth = view_depth(start, view);
    let end_depth = view_depth(end, view);
    if !start_depth.is_finite() || !end_depth.is_finite() {
        return None;
    }
    let delta = end_depth - start_depth;
    if delta.abs() <= f64::EPSILON {
        return (start_depth >= near && start_depth <= far).then_some((start, end));
    }
    let (near_t, far_t) = ((near - start_depth) / delta, (far - start_depth) / delta);
    let (lower_t, upper_t) = if delta > 0.0 {
        (near_t, far_t)
    } else {
        (far_t, near_t)
    };
    let t_min = lower_t.max(0.0);
    let t_max = upper_t.min(1.0);
    if !t_min.is_finite() || !t_max.is_finite() || t_min > t_max {
        return None;
    }
    let interpolate =
        |t: f64| std::array::from_fn(|axis| start[axis] + (end[axis] - start[axis]) * t);
    Some((interpolate(t_min), interpolate(t_max)))
}

fn projection_depth_scale(near: f64, far: f64) -> f64 {
    if near.is_finite() && far.is_finite() && near > 0.0 && far >= near {
        // Avoid near * far: their product can overflow even when the geometric
        // midpoint itself is representable.
        ((near.ln() + far.ln()) * 0.5).exp()
    } else {
        far.max(1.0)
    }
}

fn mapped_aperture_corners(mapping: &GeometryRenderMapping) -> Vec<[f64; 3]> {
    (0..8)
        .map(|bits| {
            std::array::from_fn(|row| {
                mapping.target_center[row]
                    + (0..3)
                        .map(|column| {
                            let sign = if bits & (1 << column) == 0 { -1.0 } else { 1.0 };
                            mapping.source_basis_in_target[row][column]
                                * mapping.target_half_extent[column]
                                * sign
                        })
                        .sum::<f64>()
            })
        })
        .collect()
}

fn aperture_vertices(
    mapping: &GeometryRenderMapping,
    view: &ViewState,
    rect: Rect,
    depth: DepthEncoding,
) -> Option<Vec<f32>> {
    let (near, far) = (depth.near, depth.far);
    let corners = mapped_aperture_corners(mapping);
    const TRIANGLES: [[usize; 3]; 12] = [
        [0, 2, 1],
        [0, 3, 2],
        [4, 5, 6],
        [4, 6, 7],
        [0, 1, 5],
        [0, 5, 4],
        [1, 2, 6],
        [1, 6, 5],
        [2, 3, 7],
        [2, 7, 6],
        [3, 0, 4],
        [3, 4, 7],
    ];
    let color = [1.0, 1.0, 1.0, 1.0];
    let mut packed = Vec::with_capacity(TRIANGLES.len() * 27);
    for triangle in TRIANGLES {
        let points = triangle.map(|corner| corners[corner]);
        let clipped = if depth.perspective {
            clip_polygon_to_depth(&points, view, near, far)
        } else {
            points.to_vec()
        };
        if clipped.len() < 3 {
            continue;
        }
        let first = clipped[0];
        for index in 1..clipped.len() - 1 {
            for point in [first, clipped[index], clipped[index + 1]] {
                let clip = world_to_clip(point, view, rect, near, far, depth.depth_scale)?;
                packed.extend_from_slice(&clip);
                packed.extend_from_slice(&color);
                let point_depth = view_depth(point, view);
                let encoded_depth = if depth.perspective {
                    (point_depth.max(0.0) / depth.depth_scale) as f32
                } else {
                    ((depth.ortho_min + depth.ortho_span - point_depth) / depth.ortho_span) as f32
                };
                packed.push(encoded_depth);
            }
        }
    }
    Some(packed)
}
