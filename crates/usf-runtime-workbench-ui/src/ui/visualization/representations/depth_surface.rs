//! One depth-tested GPU pass shared by all spatial surface layers in a viewport.
use crate::ui::chart_transform::ChartTransform;
use crate::ui::scale_navigation::apply_view_transform;
use crate::ui::viewport::{self, ViewMode, ViewState};
use crate::ui::visualization::GeometryRenderMapping;
use eframe::{egui, egui_glow as egui_gl};
use egui::{Color32, Painter, Rect, Shape};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

mod gpu;
mod prepare;

use gpu::{pack_group, renderer_for};
use prepare::{prepare_group, SurfaceGroupTree};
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

fn lod_detail_visible_id() -> egui::Id {
    egui::Id::unique("usf.depth_buffered_surface.lod_detail_visible")
}

/// Draw geometry recursively through chart nodes, including empty pass-through
/// charts. Each child keeps a local camera/depth chart and enters through its
/// mapped parent aperture; geometry does not define the chart topology.
pub(super) fn paint(painter: &Painter, rect: Rect, view: &ViewState, batch: SurfaceBatch) {
    if batch.is_empty() {
        return;
    }
    let renderer = renderer_for(painter);
    let mut lod_detail_visible = painter.ctx().data_mut(|data| {
        data.get_temp::<BTreeMap<(u64, u64), bool>>(lod_detail_visible_id())
            .unwrap_or_default()
    });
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
            &mut lod_detail_visible,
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
    lod_detail_visible.retain(|relation, _| live_lod_relations.contains(relation));
    painter
        .ctx()
        .data_mut(|data| data.insert_temp(lod_detail_visible_id(), lod_detail_visible));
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

pub(super) fn rgba(color: Color32) -> [f32; 4] {
    let [red, green, blue, alpha] = color.to_normalized_gamma_f32();
    [red, green, blue, alpha]
}

pub(super) fn view_depth(point: [f64; 3], view: &ViewState) -> f64 {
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

pub(super) fn world_to_clip(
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
