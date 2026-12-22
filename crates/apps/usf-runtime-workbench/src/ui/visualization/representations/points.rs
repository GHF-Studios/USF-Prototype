//! World point representation and its per-instance settings.
use super::{DrawContext, MethodDescriptor, MethodId, MethodSettings, PointSettings};
use crate::{ui::viewport::project_world, ui::visualization::Dataset};
use eframe::egui::{self, Color32, Stroke, Vec2};

pub const DESCRIPTOR: MethodDescriptor = MethodDescriptor {
    id: MethodId::Points,
    label: "World points",
    accepts: super::super::DatasetKind::WorldPoints,
    defaults,
    draw,
    show_settings,
};
fn defaults() -> MethodSettings {
    MethodSettings::Points(PointSettings {
        radius_pixels: 8.0,
        labels: true,
    })
}
fn show_settings(ui: &mut egui::Ui, settings: &mut MethodSettings) {
    let MethodSettings::Points(settings) = settings else {
        return;
    };
    ui.checkbox(&mut settings.labels, "Labels");
    ui.add(egui::Slider::new(&mut settings.radius_pixels, 2.0..=24.0).text("Radius (pixels)"));
}
fn draw(context: &mut DrawContext<'_>, settings: MethodSettings) -> Result<(), String> {
    let (Dataset::WorldPoints(values), MethodSettings::Points(settings)) =
        (&context.data.data, settings)
    else {
        return Err("Points expects world point data".into());
    };
    for point in values {
        let Some(position) = project_world(point.position, context.view, context.rect) else {
            continue;
        };
        let selected = context.selected.is_some() && context.selected == point.phenomenon_id;
        let fill = if selected {
            Color32::from_rgb(250, 200, 93)
        } else {
            Color32::from_rgb(92, 178, 246)
        };
        let radius = settings.radius_pixels;
        context
            .painter
            .circle_filled(position, radius + if selected { 2.0 } else { 0.0 }, fill);
        context.painter.circle_stroke(
            position,
            radius + 2.0,
            Stroke::new(1.5, Color32::from_rgb(10, 15, 21)),
        );
        if settings.labels {
            let label = point
                .weight
                .map(|value| {
                    format!(
                        "{} · {}",
                        point.label,
                        super::canvas::value_label(value, context.data.declared_unit.as_deref())
                    )
                })
                .unwrap_or_else(|| point.label.clone());
            context.painter.text(
                position + Vec2::new(radius + 4.0, -8.0),
                egui::Align2::LEFT_CENTER,
                label,
                egui::FontId::proportional(12.0),
                Color32::WHITE,
            );
        }
    }
    context
        .points
        .extend(values.iter().cloned().map(|point| super::InteractivePoint {
            point,
            radius_pixels: settings.radius_pixels,
        }));
    Ok(())
}
