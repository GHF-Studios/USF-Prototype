//! Surface batches submitted to the Bevy scene renderer.
use crate::ui::viewport::ViewState;
use egui::{Color32, Painter, Rect};
use std::sync::Arc;

const SUBMISSION_ID: &str = "usf.bevy_surface_submission";
const DIAGNOSTIC_ID: &str = "usf.bevy_surface_diagnostic";
const FRAME_DIAGNOSTIC_ID: &str = "usf.bevy_frame_diagnostic";

#[derive(Clone, Copy, Debug)]
pub(crate) struct ApertureVolume {
    pub(super) center: [f64; 3],
    /// Maps parent-chart offsets into the child's normalized `[-1, 1]` box.
    pub(super) world_to_local: [[f64; 3]; 3],
}

#[derive(Clone, Default, PartialEq)]
pub(crate) struct SurfaceBatch {
    pub(crate) triangles: Vec<SurfaceTriangle>,
    pub(crate) edges: Vec<SurfaceEdge>,
    pub(crate) labels: Vec<SurfaceLabel>,
    pub(crate) diagnostics: Vec<String>,
}

#[derive(Clone, PartialEq)]
pub(crate) struct SurfaceTriangle {
    pub points: [[f64; 3]; 3],
    pub colors: [Color32; 3],
}

#[derive(Clone, PartialEq)]
pub(crate) struct SurfaceEdge {
    pub start: [f64; 3],
    pub end: [f64; 3],
    pub color: Color32,
    #[allow(dead_code)]
    pub width: f32,
}

#[derive(Clone, PartialEq)]
pub(crate) struct SurfaceLabel {
    pub position: [f64; 3],
    pub text: String,
}

#[derive(Clone, PartialEq)]
pub(crate) struct SurfaceSubmission {
    pub rect: Rect,
    pub view: ViewState,
    pub batch: Arc<SurfaceBatch>,
}

impl Default for SurfaceSubmission {
    fn default() -> Self {
        Self {
            rect: Rect::NOTHING,
            view: ViewState::default(),
            batch: Arc::new(SurfaceBatch::default()),
        }
    }
}

impl SurfaceBatch {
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

pub(super) fn paint(painter: &Painter, rect: Rect, view: &ViewState, batch: Arc<SurfaceBatch>) {
    let mut diagnostic = format!(
        "Backend: Bevy / WGPU\nScene: {} triangles, {} edges, {} labels\nChild-region aperture: exact chart clipping",
        batch.triangles.len(),
        batch.edges.len(),
        batch.labels.len(),
    );
    for line in &batch.diagnostics {
        diagnostic.push('\n');
        diagnostic.push_str(line);
    }
    painter.ctx().data_mut(|data| {
        data.insert_temp(
            egui::Id::new(SUBMISSION_ID),
            SurfaceSubmission {
                rect,
                view: view.clone(),
                batch: Arc::clone(&batch),
            },
        );
        data.insert_temp(egui::Id::new(DIAGNOSTIC_ID), diagnostic);
    });

    for label in &batch.labels {
        if let Some(position) = crate::ui::viewport::project_world(label.position, view, rect) {
            painter.text(
                position,
                egui::Align2::CENTER_BOTTOM,
                label.text.as_str(),
                egui::FontId::proportional(11.0),
                Color32::WHITE,
            );
        }
    }
}

pub(crate) fn take_submission(ctx: &egui::Context) -> Option<SurfaceSubmission> {
    ctx.data_mut(|data| data.remove_temp::<SurfaceSubmission>(egui::Id::new(SUBMISSION_ID)))
}

pub(super) fn diagnostic(ctx: &egui::Context) -> String {
    ctx.data_mut(|data| {
        let mut diagnostic = data
            .get_temp::<String>(egui::Id::new(DIAGNOSTIC_ID))
            .unwrap_or_else(|| {
                "Backend: Bevy / WGPU\nScene: waiting for viewport submission".into()
            });
        if let Some(frame) = data.get_persisted::<String>(egui::Id::new(FRAME_DIAGNOSTIC_ID)) {
            diagnostic.push('\n');
            diagnostic.push_str(&frame);
        }
        diagnostic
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

pub(crate) fn set_frame_diagnostic(ctx: &egui::Context, line: impl AsRef<str>) {
    ctx.data_mut(|data| {
        data.insert_persisted(egui::Id::new(FRAME_DIAGNOSTIC_ID), line.as_ref().to_owned());
    });
}
