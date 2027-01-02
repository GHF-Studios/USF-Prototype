//! Surface batches submitted to the Bevy scene renderer.
use crate::ui::viewport::ViewState;
use egui::{Color32, Painter, Rect};
use std::sync::Arc;

const SUBMISSION_ID: &str = "usf.bevy_surface_submission";
const DIAGNOSTIC_ID: &str = "usf.bevy_surface_diagnostic";

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct ApertureVolume {
    pub(super) center: [f64; 3],
    /// Maps parent-chart offsets into the child's normalized `[-1, 1]` box.
    pub(super) world_to_local: [[f64; 3]; 3],
}

#[derive(Clone, Default)]
pub(crate) struct SurfaceBatch {
    /// Immutable per-geometry scene packets. Reusing these across camera-only
    /// frames avoids cloning or rebuilding hundreds of thousands of vertices.
    pub(crate) parts: Vec<Arc<SurfaceGeometry>>,
    pub(crate) diagnostics: Vec<String>,
}

#[derive(Clone, Default)]
pub(crate) struct SurfaceGeometry {
    pub(crate) triangles: Vec<SurfaceTriangle>,
    pub(crate) edges: Vec<SurfaceEdge>,
    pub(crate) labels: Vec<SurfaceLabel>,
    pub(crate) diagnostics: Vec<String>,
}

/// A previous scale-local projection result. Source Arcs are pinned by the
/// geometry value, making pointer-based equality safe while this entry lives.
#[derive(Clone)]
pub(crate) struct CachedSurfacePart {
    pub(crate) source: crate::ui::visualization::SpatialGeometry,
    pub(crate) aperture: Option<ApertureVolume>,
    pub(crate) progress: Option<u64>,
    pub(crate) selected: bool,
    pub(crate) label: bool,
    pub(crate) bypass_aperture: bool,
    pub(crate) geometry: Arc<SurfaceGeometry>,
}

#[derive(Clone, Default)]
pub(crate) struct SurfaceGeometryCache {
    pub(crate) parts: Vec<CachedSurfacePart>,
}

#[derive(Clone)]
pub(crate) struct SurfaceTriangle {
    pub points: [[f64; 3]; 3],
    pub colors: [Color32; 3],
}

#[derive(Clone)]
pub(crate) struct SurfaceEdge {
    pub start: [f64; 3],
    pub end: [f64; 3],
    pub color: Color32,
    #[allow(dead_code)]
    pub width: f32,
}

#[derive(Clone)]
pub(crate) struct SurfaceLabel {
    pub position: [f64; 3],
    pub text: String,
}

#[derive(Clone)]
pub(crate) struct SurfaceSubmission {
    pub rect: Rect,
    pub view: ViewState,
    pub batch: SurfaceBatch,
}

impl SurfaceGeometry {
    pub(super) fn triangle(&mut self, points: [[f64; 3]; 3], colors: [Color32; 3]) {
        self.triangles.push(SurfaceTriangle { points, colors });
    }

    pub(super) fn edge(&mut self, start: [f64; 3], end: [f64; 3], color: Color32, width: f32) {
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

pub(super) fn paint(painter: &Painter, rect: Rect, view: &ViewState, batch: SurfaceBatch) {
    let triangle_count = batch
        .parts
        .iter()
        .map(|part| part.triangles.len())
        .sum::<usize>();
    let edge_count = batch
        .parts
        .iter()
        .map(|part| part.edges.len())
        .sum::<usize>();
    let label_count = batch
        .parts
        .iter()
        .map(|part| part.labels.len())
        .sum::<usize>();
    let mut diagnostic = format!(
        "Backend: Bevy / WGPU\nScene: {triangle_count} triangles, {edge_count} edges, {label_count} labels\nChild-region aperture: exact chart clipping",
    );
    for line in &batch.diagnostics {
        diagnostic.push('\n');
        diagnostic.push_str(line);
    }
    for part in &batch.parts {
        for line in &part.diagnostics {
            diagnostic.push('\n');
            diagnostic.push_str(line);
        }
    }
    for part in &batch.parts {
        for label in &part.labels {
            if let Some(position) = crate::ui::viewport::project_world(label.position, view, rect) {
                painter.text(
                    position,
                    egui::Align2::CENTER_BOTTOM,
                    &label.text,
                    egui::FontId::proportional(11.0),
                    Color32::WHITE,
                );
            }
        }
    }
    painter.ctx().data_mut(|data| {
        data.insert_temp(
            egui::Id::new(SUBMISSION_ID),
            SurfaceSubmission {
                rect,
                view: view.clone(),
                batch,
            },
        );
        data.insert_temp(egui::Id::new(DIAGNOSTIC_ID), diagnostic);
    });
}

pub(crate) fn take_submission(ctx: &egui::Context) -> Option<SurfaceSubmission> {
    ctx.data_mut(|data| {
        let id = egui::Id::new(SUBMISSION_ID);
        let submission = data.get_temp::<SurfaceSubmission>(id);
        data.remove::<SurfaceSubmission>(id);
        submission
    })
}

pub(super) fn diagnostic(ctx: &egui::Context) -> String {
    ctx.data(|data| {
        data.get_temp::<String>(egui::Id::new(DIAGNOSTIC_ID))
            .unwrap_or_else(|| {
                "Backend: Bevy / WGPU\nScene: waiting for viewport submission".into()
            })
    })
}

pub(crate) fn append_diagnostic(ctx: &egui::Context, line: impl AsRef<str>) {
    ctx.data_mut(|data| {
        let id = egui::Id::new(DIAGNOSTIC_ID);
        let mut diagnostic = data.get_temp::<String>(id).unwrap_or_default();
        diagnostic.push('\n');
        diagnostic.push_str(line.as_ref());
        data.insert_temp(id, diagnostic);
    });
}
