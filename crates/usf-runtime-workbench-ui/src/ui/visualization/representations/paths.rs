//! Reusable trajectory representation; source coordinates remain untouched.
use super::{DrawContext, MethodDescriptor, MethodId, MethodSettings, PathSettings};
use crate::ui::visualization::Dataset;
use eframe::egui;

pub const DESCRIPTOR: MethodDescriptor = MethodDescriptor {
    id: MethodId::Paths,
    label: "Paths",
    accepts: super::super::DatasetKind::Trajectories,
    defaults,
    draw: draw_dataset,
    show_settings,
};
fn defaults() -> MethodSettings {
    MethodSettings::Paths(PathSettings {
        width_pixels: 1.0,
        history: true,
        prediction: true,
        geometry: true,
    })
}
fn show_settings(ui: &mut egui::Ui, settings: &mut MethodSettings) {
    let MethodSettings::Paths(settings) = settings else {
        return;
    };
    ui.checkbox(&mut settings.history, "History");
    ui.checkbox(&mut settings.prediction, "Prediction");
    ui.checkbox(&mut settings.geometry, "Orbit geometry");
    ui.add(
        crate::ui::slider::ValueSlider::new(&mut settings.width_pixels, 0.5..=6.0)
            .text("Width (pixels)"),
    );
}
fn draw_dataset(context: &mut DrawContext<'_>, settings: MethodSettings) -> Result<(), String> {
    let (Dataset::Trajectories(values), MethodSettings::Paths(settings)) =
        (&context.data.data, settings)
    else {
        return Err("Paths expects trajectory data".into());
    };
    draw(
        context.painter,
        context.rect,
        context.view,
        values,
        settings,
        context.selected,
    );
    Ok(())
}
use crate::{
    runtime::TrajectoryKind,
    ui::viewport::{ViewState, project_world},
    ui::visualization::Trajectory,
};
use eframe::egui::{Color32, Pos2, Rect, Stroke};
use usf_core::phenomenon::PhenomenonId;

pub fn draw(
    painter: &egui::Painter,
    rect: Rect,
    view: &ViewState,
    paths: &[Trajectory],
    settings: PathSettings,
    selected: Option<PhenomenonId>,
) {
    for trajectory in paths {
        let visible = match trajectory.kind {
            TrajectoryKind::History => settings.history,
            TrajectoryKind::Prediction => settings.prediction,
            TrajectoryKind::Geometry => settings.geometry,
        };
        if !visible || trajectory.points.len() < 2 {
            continue;
        }
        let selected_body = selected == Some(trajectory.phenomenon_id);
        let color = match trajectory.kind {
            TrajectoryKind::History => {
                if selected_body {
                    Color32::from_rgb(255, 202, 102)
                } else {
                    Color32::from_rgb(70, 165, 230)
                }
            }
            TrajectoryKind::Prediction => Color32::from_rgb(245, 188, 80),
            TrajectoryKind::Geometry => Color32::from_rgb(191, 122, 245),
        };
        let width = settings.width_pixels * if selected_body { 1.6 } else { 1.0 };
        let stroke = Stroke::new(
            width,
            color.gamma_multiply(if trajectory.kind == TrajectoryKind::Geometry {
                0.72
            } else {
                1.0
            }),
        );
        if trajectory.kind == TrajectoryKind::Prediction {
            for pair in trajectory.points.windows(2) {
                let Some(a) = pair[0] else {
                    continue;
                };
                let Some(b) = pair[1] else {
                    continue;
                };
                if let (Some(a), Some(b)) =
                    (project_world(a, view, rect), project_world(b, view, rect))
                {
                    draw_dotted_segment(painter, a, b, stroke, 7.0);
                }
            }
        } else {
            let mut polyline = Vec::with_capacity(trajectory.points.len());
            for point in &trajectory.points {
                let projected = (*point).and_then(|point| project_world(point, view, rect));
                if let Some(projected) = projected {
                    polyline.push(projected);
                } else {
                    draw_polyline(painter, std::mem::take(&mut polyline), stroke);
                }
            }
            draw_polyline(painter, polyline, stroke);
        }
    }
}

fn draw_polyline(painter: &egui::Painter, points: Vec<Pos2>, stroke: Stroke) {
    if points.len() >= 2 {
        painter.add(egui::Shape::line(points, stroke));
    }
}

fn draw_dotted_segment(painter: &egui::Painter, from: Pos2, to: Pos2, stroke: Stroke, dash: f32) {
    let delta = to - from;
    let length = delta.length();
    if length <= 0.1 {
        return;
    }
    let direction = delta / length;
    let mut distance = 0.0;
    while distance < length {
        let end = (distance + dash * 0.55).min(length);
        painter.line_segment(
            [from + direction * distance, from + direction * end],
            stroke,
        );
        distance += dash;
    }
}
