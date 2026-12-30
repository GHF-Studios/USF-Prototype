//! One depth-tested GPU pass shared by all spatial surface layers in a viewport.
use super::screen_space_detail::{ScreenFootprint, ScreenSpaceDetailPolicy};
use crate::ui::chart_transform::ChartTransform;
use crate::ui::scale_navigation::apply_view_transform;
use crate::ui::viewport::{self, ViewMode, ViewState};
use crate::ui::visualization::GeometryRenderMapping;
use eframe::{egui, egui_glow as egui_gl, glow};
use egui::{Color32, Painter, Rect, Shape};
use glow::HasContext as _;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex};
use usf_core::phenomenon::SpatialChartId;

#[derive(Default)]
pub(crate) struct SurfaceBatch {
    groups: Vec<SurfaceGroup>,
    group_indices: BTreeMap<Option<SpatialChartId>, usize>,
}

#[derive(Default)]
pub(crate) struct SurfaceGroup {
    pub(super) chart_id: Option<SpatialChartId>,
    pub(super) mapping: Option<GeometryRenderMapping>,
    pub(super) triangles: Vec<SurfaceTriangle>,
    pub(super) edges: Vec<SurfaceEdge>,
    pub(super) labels: Vec<SurfaceLabel>,
}

pub(super) struct SurfaceTriangle {
    pub points: [[f64; 3]; 3],
    pub color: Color32,
}

pub(super) struct SurfaceEdge {
    pub start: [f64; 3],
    pub end: [f64; 3],
    pub color: Color32,
    pub width: f32,
}

pub(super) struct SurfaceLabel {
    pub position: [f64; 3],
    pub text: String,
}

impl SurfaceBatch {
    pub fn is_empty(&self) -> bool {
        self.groups.iter().all(|group| {
            group.triangles.is_empty() && group.edges.is_empty() && group.labels.is_empty()
        })
    }

    pub fn group(
        &mut self,
        chart_id: Option<SpatialChartId>,
        path: &[GeometryRenderMapping],
    ) -> &mut SurfaceGroup {
        for mapping in path.iter().rev() {
            self.ensure_chart(Some(mapping.target));
            let group = self.ensure_chart(Some(mapping.source));
            if group.mapping.is_none() {
                group.mapping = Some(mapping.clone());
            }
        }
        self.ensure_chart(chart_id)
    }

    fn ensure_chart(&mut self, chart_id: Option<SpatialChartId>) -> &mut SurfaceGroup {
        if let Some(index) = self.group_indices.get(&chart_id).copied() {
            return &mut self.groups[index];
        }
        let index = self.groups.len();
        self.groups.push(SurfaceGroup {
            chart_id,
            ..SurfaceGroup::default()
        });
        self.group_indices.insert(chart_id, index);
        &mut self.groups[index]
    }
}

impl SurfaceGroup {
    pub fn triangle(&mut self, points: [[f64; 3]; 3], color: Color32) {
        self.triangles.push(SurfaceTriangle { points, color });
    }

    pub fn edge(&mut self, start: [f64; 3], end: [f64; 3], color: Color32, width: f32) {
        self.edges.push(SurfaceEdge {
            start,
            end,
            color,
            width,
        });
    }

    pub fn label(&mut self, position: [f64; 3], text: String) {
        self.labels.push(SurfaceLabel { position, text });
    }
}

#[derive(Clone, Copy)]
struct Vertex {
    clip: [f32; 4],
    color: [f32; 4],
    depth: f32,
}

/// Draw geometry recursively through chart nodes, including empty pass-through
/// charts. Each child keeps a local camera/depth chart and enters through its
/// mapped parent aperture; geometry does not define the chart topology.
pub(super) fn paint(painter: &Painter, rect: Rect, view: &ViewState, batch: SurfaceBatch) {
    if batch.is_empty() {
        return;
    }
    let renderer = renderer_for(painter);
    let Ok(mut renderer_state) = renderer.lock() else {
        return;
    };
    let live_lod_relations = batch
        .groups
        .iter()
        .filter_map(|group| group.mapping.as_ref())
        .map(|mapping| (mapping.source.get(), mapping.target.get()))
        .collect::<BTreeSet<_>>();
    let group_tree = SurfaceGroupTree::build(&batch.groups);
    let anchored_views = view
        .chart_anchor
        .map(|anchor| anchored_chart_views(view, anchor, &batch.groups))
        .unwrap_or_default();
    let mut prepared = Vec::new();
    let viewport_region = vec![[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]];
    for root in &group_tree.roots {
        prepared.push(prepare_group(
            &batch.groups,
            *root,
            &group_tree,
            None,
            None,
            view,
            &anchored_views,
            rect,
            &viewport_region,
            &mut Vec::new(),
            &mut renderer_state.lod_detail_visible,
        ));
    }
    let background = rgba(
        painter
            .ctx()
            .style_of(painter.ctx().theme())
            .visuals
            .panel_fill,
    );
    let mut packed_vertices = Vec::new();
    let prepared = prepared
        .into_iter()
        .map(|group| pack_group(group, &mut packed_vertices, background))
        .collect::<Vec<_>>();
    renderer_state
        .lod_detail_visible
        .retain(|relation, _| live_lod_relations.contains(relation));
    drop(renderer_state);
    let labels = batch
        .groups
        .iter()
        .filter(|group| group.mapping.is_none())
        .flat_map(|group| {
            group
                .labels
                .iter()
                .map(move |label| (group.chart_id, label))
        })
        .collect::<Vec<_>>();

    let callback = egui_gl::CallbackFn::new(move |info, gl_painter| {
        if let Ok(mut renderer) = renderer.lock() {
            renderer.paint(gl_painter.gl(), info, &prepared, &packed_vertices);
        }
    });
    painter.add(Shape::Callback(egui::PaintCallback {
        rect,
        callback: Arc::new(callback),
    }));

    for (chart_id, label) in labels {
        let label_view = chart_id
            .and_then(|id| anchored_views.get(&id))
            .unwrap_or(view);
        if let Some(position) = viewport::project_world(label.position, label_view, rect) {
            painter.text(
                position,
                egui::Align2::CENTER_BOTTOM,
                label.text.clone(),
                egui::FontId::proportional(11.0),
                Color32::WHITE,
            );
        }
    }
}

fn anchored_chart_views(
    view: &ViewState,
    anchor: SpatialChartId,
    groups: &[SurfaceGroup],
) -> BTreeMap<SpatialChartId, ViewState> {
    let mappings = groups
        .iter()
        .filter_map(|group| Some((group.chart_id?, group.mapping.as_ref()?)))
        .collect::<BTreeMap<_, _>>();
    let mut result = BTreeMap::from([(anchor, view.clone())]);
    let mut queue = vec![anchor];
    while let Some(current) = queue.pop() {
        let current_view = result[&current].clone();
        for mapping in mappings.values() {
            let (next, transform) = if mapping.source == current {
                (mapping.target, ChartTransform::from_render_mapping(mapping))
            } else if mapping.target == current {
                (
                    mapping.source,
                    ChartTransform::from_render_mapping(mapping).and_then(ChartTransform::inverse),
                )
            } else {
                continue;
            };
            if result.contains_key(&next) {
                continue;
            }
            let Some(transform) = transform else { continue };
            let mut next_view = current_view.clone();
            if apply_view_transform(&mut next_view, transform).is_some() {
                result.insert(next, next_view);
                queue.push(next);
            }
        }
    }
    result
}

fn pack_group(group: PreparedGroup, packed: &mut Vec<f32>, background: [f32; 4]) -> PackedGroup {
    let vertices_start = (packed.len() / 9) as i32;
    packed.extend_from_slice(&group.vertices);

    let aperture_start = (packed.len() / 9) as i32;
    let aperture_count = (group.aperture.len() / 9) as i32;
    packed.extend_from_slice(&group.aperture);

    let aperture_fill_start = (packed.len() / 9) as i32;
    for vertex in group.aperture.chunks_exact(9) {
        packed.extend_from_slice(&vertex[..4]);
        packed.extend_from_slice(&background);
        packed.push(1.0);
    }

    let aperture_far_start = (packed.len() / 9) as i32;
    for vertex in group.aperture.chunks_exact(9) {
        packed.extend_from_slice(&vertex[..8]);
        packed.push(1.0);
    }

    let children = group
        .children
        .into_iter()
        .map(|child| pack_group(child, packed, background))
        .collect();
    PackedGroup {
        vertices_start,
        triangle_count: group.triangle_count,
        line_start: group.line_start,
        line_count: group.line_count,
        selected_line_start: group.selected_line_start,
        selected_line_count: group.selected_line_count,
        depth: group.depth,
        aperture_start,
        aperture_count,
        aperture_fill_start,
        aperture_far_start,
        children,
    }
}

struct PreparedGroup {
    vertices: Vec<f32>,
    triangle_count: i32,
    line_start: i32,
    line_count: i32,
    selected_line_start: i32,
    selected_line_count: i32,
    depth: DepthEncoding,
    aperture: Vec<f32>,
    children: Vec<PreparedGroup>,
}

struct PackedGroup {
    vertices_start: i32,
    triangle_count: i32,
    line_start: i32,
    line_count: i32,
    selected_line_start: i32,
    selected_line_count: i32,
    depth: DepthEncoding,
    aperture_start: i32,
    aperture_count: i32,
    aperture_fill_start: i32,
    aperture_far_start: i32,
    children: Vec<PackedGroup>,
}

#[derive(Clone, Copy)]
struct DepthEncoding {
    perspective: bool,
    // Perspective vertices store depth / depth_scale in both clip.w and the
    // depth varying. The geometric midpoint keeps the full accepted depth span
    // balanced around 1 instead of forcing the nearest depth toward zero.
    depth_scale: f64,
    log_depth_scale: f32,
    log_far_depth: f32,
    near: f64,
    far: f64,
    ortho_min: f64,
    ortho_span: f64,
}

struct SurfaceGroupTree {
    roots: Vec<usize>,
    children_by_parent: BTreeMap<usize, Vec<usize>>,
}

impl SurfaceGroupTree {
    fn build(groups: &[SurfaceGroup]) -> Self {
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

fn prepare_group(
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
    let (
        vertices,
        triangle_count,
        line_start,
        line_count,
        selected_line_start,
        selected_line_count,
        depth_scale,
        log_depth_scale,
        log_far_depth,
        near,
        far,
        ortho_min_depth,
        ortho_depth_span,
    ) = prepare_vertices(group, &local_view, rect);
    let own_depth = DepthEncoding {
        perspective: local_view.mode == ViewMode::Perspective,
        depth_scale,
        log_depth_scale,
        log_far_depth,
        near,
        far,
        ortho_min: ortho_min_depth,
        ortho_span: ortho_depth_span,
    };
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
                Some(own_depth),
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
                parent_depth.unwrap_or(own_depth),
            )
        })
        .unwrap_or_default();
    PreparedGroup {
        vertices,
        triangle_count,
        line_start,
        line_count,
        selected_line_start,
        selected_line_count,
        depth: own_depth,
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
    const NEAR: f64 = 0.01;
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
        .filter(|point| view.mode != ViewMode::Perspective || view_depth(**point, view) >= NEAR)
        .filter_map(|point| projected_xy(*point, view, rect))
        .collect::<Vec<_>>();

    // Include the box edges crossing the perspective near plane; otherwise a
    // close region can disappear from the estimate while most of it is visible.
    if view.mode == ViewMode::Perspective {
        for [start, end] in EDGES {
            let a = corners[start];
            let b = corners[end];
            let depth_a = view_depth(a, view);
            let depth_b = view_depth(b, view);
            if (depth_a < NEAR && depth_b > NEAR) || (depth_b < NEAR && depth_a > NEAR) {
                let t = (NEAR - depth_a) / (depth_b - depth_a);
                let point = std::array::from_fn(|axis| a[axis] + (b[axis] - a[axis]) * t);
                if let Some(point) = projected_xy(point, view, rect) {
                    projected.push(point);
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
    let near = 0.01;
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

fn prepare_vertices(
    group: &SurfaceGroup,
    view: &ViewState,
    rect: Rect,
) -> (
    Vec<f32>,
    i32,
    i32,
    i32,
    i32,
    i32,
    f64,
    f32,
    f32,
    f64,
    f64,
    f64,
    f64,
) {
    let perspective = view.mode == ViewMode::Perspective;
    let depths = group
        .triangles
        .iter()
        .flat_map(|triangle| triangle.points)
        .chain(group.edges.iter().flat_map(|edge| [edge.start, edge.end]))
        .map(|point| view_depth(point, view))
        .filter(|depth| depth.is_finite() && (!perspective || *depth > 0.0))
        .collect::<Vec<_>>();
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
    let ortho_min = depths.iter().copied().fold(f64::INFINITY, f64::min);
    let ortho_max = depths.iter().copied().fold(f64::NEG_INFINITY, f64::max);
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
    (
        packed,
        triangle_count,
        line_start,
        line_count,
        selected_line_start,
        selected_line_count,
        depth_scale,
        log_depth_scale,
        log_far_depth,
        near,
        far,
        ortho_min,
        ortho_span,
    )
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
        for corner in triangle {
            let point = corners[corner];
            let clip = world_to_clip(point, view, rect, near, far, depth.depth_scale)?;
            packed.extend_from_slice(&clip);
            packed.extend_from_slice(&color);
            let point_depth = view_depth(point, view);
            let encoded_depth = if view.mode == ViewMode::Perspective {
                (point_depth.max(0.0) / depth.depth_scale) as f32
            } else {
                ((depth.ortho_min + depth.ortho_span - point_depth) / depth.ortho_span) as f32
            };
            packed.push(encoded_depth);
        }
    }
    Some(packed)
}

fn renderer_for(painter: &Painter) -> Arc<Mutex<GlRenderer>> {
    let id = egui::Id::unique("usf.depth_buffered_surface_renderer");
    painter.ctx().data_mut(|data| {
        data.get_temp::<Arc<Mutex<GlRenderer>>>(id)
            .unwrap_or_else(|| {
                let renderer = Arc::new(Mutex::new(GlRenderer::default()));
                data.insert_temp(id, renderer.clone());
                renderer
            })
    })
}

fn rgba(color: Color32) -> [f32; 4] {
    let [red, green, blue, alpha] = color.to_normalized_gamma_f32();
    [red, green, blue, alpha]
}

fn view_depth(point: [f64; 3], view: &ViewState) -> f64 {
    match view.mode {
        ViewMode::Perspective => {
            let forward = viewport::camera_basis(view).2;
            (0..3)
                .map(|axis| (point[axis] - view.position[axis]) * forward[axis])
                .sum()
        }
        ViewMode::Xy => point[2],
        ViewMode::Xz => point[1],
        ViewMode::Yz => point[0],
    }
}

fn world_to_clip(
    point: [f64; 3],
    view: &ViewState,
    rect: Rect,
    near: f64,
    far: f64,
    depth_scale: f64,
) -> Option<[f32; 4]> {
    if !point.iter().all(|coordinate| coordinate.is_finite())
        || rect.width() <= 0.0
        || rect.height() <= 0.0
    {
        return None;
    }
    match view.mode {
        ViewMode::Perspective => {
            let relative: [f64; 3] = std::array::from_fn(|axis| point[axis] - view.position[axis]);
            let (right, up, forward) = viewport::camera_basis(view);
            let dot = |axis: [f64; 3]| {
                (0..3)
                    .map(|index| relative[index] * axis[index])
                    .sum::<f64>()
            };
            let depth = dot(forward);
            let tangent = (viewport::vertical_fov_radians(view) * 0.5).tan();
            let aspect = rect.width() as f64 / rect.height() as f64;
            if !depth.is_finite()
                || !tangent.is_finite()
                || tangent <= 0.0
                || aspect <= 0.0
                || depth <= 0.0
                || depth > far
            {
                return None;
            }
            let z_scale = (far + near) / (far - near);
            let z_offset = (2.0 * far * near) / (far - near);
            let clip = [
                (dot(right) / (tangent * aspect * depth_scale)) as f32,
                (dot(up) / (tangent * depth_scale)) as f32,
                ((depth * z_scale - z_offset) / depth_scale) as f32,
                (depth / depth_scale) as f32,
            ];
            clip.iter()
                .all(|coordinate| coordinate.is_finite())
                .then_some(clip)
        }
        mode => {
            let relative = std::array::from_fn::<_, 3, _>(|axis| point[axis] - view.position[axis]);
            let (x, y) = match mode {
                ViewMode::Xy => (relative[0], relative[1]),
                ViewMode::Xz => (relative[0], relative[2]),
                ViewMode::Yz => (relative[1], relative[2]),
                ViewMode::Perspective => unreachable!(),
            };
            let range = view.range.abs().max(1.0e-3);
            let aspect = rect.width() as f64 / rect.height() as f64;
            let clip = [(x / (range * aspect)) as f32, (y / range) as f32, 0.0, 1.0];
            clip.iter()
                .all(|coordinate| coordinate.is_finite())
                .then_some(clip)
        }
    }
}

#[derive(Default)]
struct GlRenderer {
    objects: Option<GlObjects>,
    lod_detail_visible: BTreeMap<(u64, u64), bool>,
}

struct GlObjects {
    gl: Arc<glow::Context>,
    program: glow::Program,
    vertex_array: glow::VertexArray,
    buffer: glow::Buffer,
    buffer_capacity: std::cell::Cell<usize>,
    perspective_uniform: Option<glow::UniformLocation>,
    log_depth_scale_uniform: Option<glow::UniformLocation>,
    log_far_depth_uniform: Option<glow::UniformLocation>,
}

impl Drop for GlObjects {
    fn drop(&mut self) {
        unsafe {
            self.gl.delete_buffer(self.buffer);
            self.gl.delete_vertex_array(self.vertex_array);
            self.gl.delete_program(self.program);
        }
    }
}

impl GlRenderer {
    fn paint(
        &mut self,
        gl: &Arc<glow::Context>,
        info: egui::PaintCallbackInfo,
        groups: &[PackedGroup],
        vertices: &[f32],
    ) {
        if self.objects.is_none() {
            self.objects = create_objects(gl.clone()).ok();
        }
        let Some(objects) = self.objects.as_ref() else {
            return;
        };
        let viewport = info.viewport_in_pixels();
        let clip = info.clip_rect_in_pixels();
        let left = viewport.left_px.max(clip.left_px);
        let right = (viewport.left_px + viewport.width_px).min(clip.left_px + clip.width_px);
        let bottom = viewport.from_bottom_px.max(clip.from_bottom_px);
        let top = (viewport.from_bottom_px + viewport.height_px)
            .min(clip.from_bottom_px + clip.height_px);
        if right <= left || top <= bottom {
            return;
        }

        upload_vertices(objects, vertices);
        unsafe {
            objects.gl.enable(glow::SCISSOR_TEST);
            objects.gl.scissor(left, bottom, right - left, top - bottom);
            objects.gl.enable(glow::STENCIL_TEST);
            objects.gl.stencil_mask(0xff);
            objects.gl.clear_stencil(0);
            objects.gl.clear(glow::STENCIL_BUFFER_BIT);
            objects.gl.depth_mask(true);
            objects.gl.clear_depth_f32(1.0);
            objects.gl.clear(glow::DEPTH_BUFFER_BIT);
            objects.gl.enable(glow::DEPTH_TEST);
            objects.gl.disable(glow::CULL_FACE);
            objects.gl.bind_vertex_array(Some(objects.vertex_array));
            objects.gl.use_program(Some(objects.program));
            for group in groups {
                // Root groups without a relation live in independent charts;
                // their depth values cannot be compared with the prior root.
                objects.gl.depth_mask(true);
                objects.gl.clear_depth_f32(1.0);
                objects.gl.clear(glow::DEPTH_BUFFER_BIT);
                draw_group(objects, group, 0);
            }
            objects.gl.disable(glow::STENCIL_TEST);
            objects.gl.disable(glow::DEPTH_TEST);
            objects.gl.disable(glow::SCISSOR_TEST);
            objects.gl.enable(glow::BLEND);
            objects
                .gl
                .blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);
            objects.gl.depth_func(glow::LESS);
            objects.gl.stencil_mask(0xff);
            objects.gl.color_mask(true, true, true, true);
            objects.gl.depth_mask(true);
            objects.gl.use_program(None);
            objects.gl.bind_vertex_array(None);
        }
    }
}

fn set_depth_encoding(objects: &GlObjects, depth: &DepthEncoding) {
    unsafe {
        objects.gl.uniform_1_i32(
            objects.perspective_uniform.as_ref(),
            i32::from(depth.perspective),
        );
        objects.gl.uniform_1_f32(
            objects.log_depth_scale_uniform.as_ref(),
            depth.log_depth_scale,
        );
        objects
            .gl
            .uniform_1_f32(objects.log_far_depth_uniform.as_ref(), depth.log_far_depth);
    }
}

fn draw_group(objects: &GlObjects, group: &PackedGroup, stencil_ref: u8) {
    let gl = &objects.gl;
    unsafe {
        gl.stencil_func(glow::EQUAL, i32::from(stencil_ref), 0xff);
        gl.stencil_op(glow::KEEP, glow::KEEP, glow::KEEP);
        draw_geometry(objects, group);
        if stencil_ref >= 254 {
            return;
        }
        let child_ref = stencil_ref + 1;
        for child in &group.children {
            if child.aperture_count == 0 {
                continue;
            }
            gl.enable(glow::DEPTH_TEST);
            gl.depth_mask(false);
            gl.depth_func(glow::LEQUAL);
            gl.color_mask(false, false, false, false);
            gl.stencil_mask(0xff);
            gl.stencil_func(glow::EQUAL, i32::from(stencil_ref), 0xff);
            gl.stencil_op(glow::KEEP, glow::KEEP, glow::INCR);
            set_depth_encoding(objects, &group.depth);
            gl.draw_arrays(glow::TRIANGLES, child.aperture_start, child.aperture_count);

            gl.color_mask(true, true, true, true);
            gl.stencil_func(glow::EQUAL, i32::from(child_ref), 0xff);
            gl.stencil_op(glow::KEEP, glow::KEEP, glow::KEEP);
            gl.disable(glow::BLEND);
            gl.depth_mask(true);
            gl.depth_func(glow::ALWAYS);
            gl.uniform_1_i32(objects.perspective_uniform.as_ref(), 0);
            gl.draw_arrays(
                glow::TRIANGLES,
                child.aperture_fill_start,
                child.aperture_count,
            );
            gl.enable(glow::DEPTH_TEST);
            draw_group(objects, child, child_ref);
            restore_parent_depth(objects, group, child, child_ref);

            // Stencil IDs are depth-scoped, so siblings can share the next
            // value. Restore this aperture to its parent after its subtree is
            // finished; color remains composited while stencil state is freed.
            gl.disable(glow::DEPTH_TEST);
            gl.depth_mask(false);
            gl.color_mask(false, false, false, false);
            gl.stencil_mask(0xff);
            gl.stencil_func(glow::ALWAYS, i32::from(stencil_ref), 0xff);
            gl.stencil_op(glow::REPLACE, glow::REPLACE, glow::REPLACE);
            gl.draw_arrays(glow::TRIANGLES, child.aperture_start, child.aperture_count);
            gl.stencil_op(glow::KEEP, glow::KEEP, glow::KEEP);
            gl.color_mask(true, true, true, true);
        }
    }
}

fn restore_parent_depth(
    objects: &GlObjects,
    parent: &PackedGroup,
    child: &PackedGroup,
    child_ref: u8,
) {
    let gl = &objects.gl;
    if child.aperture_count == 0 {
        return;
    }
    unsafe {
        gl.enable(glow::DEPTH_TEST);
        gl.disable(glow::BLEND);
        gl.color_mask(false, false, false, false);
        gl.depth_mask(true);
        gl.depth_func(glow::ALWAYS);
        gl.stencil_func(glow::EQUAL, i32::from(child_ref), 0xff);
        gl.stencil_op(glow::KEEP, glow::KEEP, glow::KEEP);

        // Reset just this aperture's depth to far, then replay parent faces.
        // The stencil confines both draws to the aperture, so unrelated parent
        // pixels and neighboring sibling charts keep their own depth values.
        gl.uniform_1_i32(objects.perspective_uniform.as_ref(), 0);
        gl.draw_arrays(
            glow::TRIANGLES,
            child.aperture_far_start,
            child.aperture_count,
        );

        // A synthesized ancestor may have aperture children but no mesh of its
        // own. Its depth must still be removed before the next sibling chart
        // uses the shared depth attachment; only the parent replay is optional.
        if parent.triangle_count > 0 {
            set_depth_encoding(objects, &parent.depth);
            gl.depth_func(glow::LESS);
            gl.draw_arrays(
                glow::TRIANGLES,
                parent.vertices_start,
                parent.triangle_count,
            );
        }
        gl.color_mask(true, true, true, true);
        gl.enable(glow::BLEND);
        gl.blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);
        gl.depth_mask(false);
        gl.depth_func(glow::LEQUAL);
    }
}

fn draw_geometry(objects: &GlObjects, group: &PackedGroup) {
    let gl = &objects.gl;
    unsafe {
        if group.triangle_count == 0 && group.line_count == 0 && group.selected_line_count == 0 {
            return;
        }
        set_depth_encoding(objects, &group.depth);
        if group.triangle_count > 0 {
            gl.disable(glow::BLEND);
            gl.color_mask(false, false, false, false);
            gl.depth_mask(true);
            gl.depth_func(glow::LESS);
            gl.draw_arrays(glow::TRIANGLES, group.vertices_start, group.triangle_count);
            gl.color_mask(true, true, true, true);
            gl.enable(glow::BLEND);
            gl.blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);
            gl.depth_mask(false);
            gl.depth_func(glow::EQUAL);
            gl.draw_arrays(glow::TRIANGLES, group.vertices_start, group.triangle_count);
        }
        gl.enable(glow::BLEND);
        gl.blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);
        gl.depth_mask(false);
        gl.depth_func(glow::LEQUAL);
        if group.line_count > 0 {
            gl.line_width(1.0);
            gl.draw_arrays(
                glow::LINES,
                group.vertices_start + group.line_start,
                group.line_count,
            );
        }
        if group.selected_line_count > 0 {
            gl.line_width(2.0);
            gl.draw_arrays(
                glow::LINES,
                group.vertices_start + group.selected_line_start,
                group.selected_line_count,
            );
        }
    }
}

fn upload_vertices(objects: &GlObjects, vertices: &[f32]) {
    let bytes = bytemuck::cast_slice(vertices);
    unsafe {
        objects
            .gl
            .bind_buffer(glow::ARRAY_BUFFER, Some(objects.buffer));
        if bytes.len() > objects.buffer_capacity.get() {
            let capacity = bytes.len().next_power_of_two().max(4096);
            objects
                .gl
                .buffer_data_size(glow::ARRAY_BUFFER, capacity as i32, glow::DYNAMIC_DRAW);
            objects.buffer_capacity.set(capacity);
        }
        objects
            .gl
            .buffer_sub_data_u8_slice(glow::ARRAY_BUFFER, 0, bytes);
    }
}

fn create_objects(gl: Arc<glow::Context>) -> Result<GlObjects, String> {
    const VERTEX_SHADER: &str = "#version 150\n\
        in vec4 a_clip;\n\
        in vec4 a_color;\n\
        in float a_depth;\n\
        out vec4 v_color;\n\
        out float v_depth;\n\
        void main() { gl_Position = a_clip; v_color = a_color; v_depth = a_depth; }";
    const FRAGMENT_SHADER: &str = "#version 150\n\
        in vec4 v_color;\n\
        in float v_depth;\n\
        uniform int u_perspective;\n\
        uniform float u_log_depth_scale;\n\
        uniform float u_log_far;\n\
        out vec4 out_color;\n\
        void main() {\n\
            out_color = v_color;\n\
            if (u_perspective != 0) {\n\
                float depth_log = log2(max(v_depth, 1.0e-38)) + u_log_depth_scale;\n\
                float log_one_plus_depth = depth_log >= 0.0\n\
                    ? depth_log + log2(1.0 + exp2(-depth_log))\n\
                    : log2(1.0 + exp2(depth_log));\n\
                gl_FragDepth = clamp(log_one_plus_depth / max(u_log_far, 1.0e-6), 0.0, 1.0);\n\
            } else {\n\
                gl_FragDepth = clamp(v_depth, 0.0, 1.0);\n\
            }\n\
        }";
    unsafe {
        let vertex = compile_shader(&gl, glow::VERTEX_SHADER, VERTEX_SHADER)?;
        let fragment = compile_shader(&gl, glow::FRAGMENT_SHADER, FRAGMENT_SHADER)?;
        let program = gl.create_program().map_err(|error| error.to_string())?;
        gl.attach_shader(program, vertex);
        gl.attach_shader(program, fragment);
        gl.bind_attrib_location(program, 0, "a_clip");
        gl.bind_attrib_location(program, 1, "a_color");
        gl.bind_attrib_location(program, 2, "a_depth");
        gl.link_program(program);
        gl.delete_shader(vertex);
        gl.delete_shader(fragment);
        if !gl.get_program_link_status(program) {
            let error = gl.get_program_info_log(program);
            gl.delete_program(program);
            return Err(error);
        }
        let vertex_array = gl
            .create_vertex_array()
            .map_err(|error| error.to_string())?;
        let buffer = gl.create_buffer().map_err(|error| error.to_string())?;
        gl.bind_vertex_array(Some(vertex_array));
        gl.bind_buffer(glow::ARRAY_BUFFER, Some(buffer));
        gl.buffer_data_size(glow::ARRAY_BUFFER, 4096, glow::DYNAMIC_DRAW);
        let stride = 9 * std::mem::size_of::<f32>() as i32;
        gl.enable_vertex_attrib_array(0);
        gl.vertex_attrib_pointer_f32(0, 4, glow::FLOAT, false, stride, 0);
        gl.enable_vertex_attrib_array(1);
        gl.vertex_attrib_pointer_f32(1, 4, glow::FLOAT, false, stride, 4 * 4);
        gl.enable_vertex_attrib_array(2);
        gl.vertex_attrib_pointer_f32(2, 1, glow::FLOAT, false, stride, 8 * 4);
        gl.bind_vertex_array(None);
        let perspective_uniform = gl.get_uniform_location(program, "u_perspective");
        let log_depth_scale_uniform = gl.get_uniform_location(program, "u_log_depth_scale");
        let log_far_depth_uniform = gl.get_uniform_location(program, "u_log_far");
        Ok(GlObjects {
            gl,
            program,
            vertex_array,
            buffer,
            buffer_capacity: std::cell::Cell::new(4096),
            perspective_uniform,
            log_depth_scale_uniform,
            log_far_depth_uniform,
        })
    }
}

unsafe fn compile_shader(
    gl: &glow::Context,
    kind: u32,
    source: &str,
) -> Result<glow::Shader, String> {
    let shader = gl.create_shader(kind).map_err(|error| error.to_string())?;
    gl.shader_source(shader, source);
    gl.compile_shader(shader);
    if !gl.get_shader_compile_status(shader) {
        let error = gl.get_shader_info_log(shader);
        gl.delete_shader(shader);
        return Err(error);
    }
    Ok(shader)
}
