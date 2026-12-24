//! Scalar sample representation and its per-instance settings.
use super::{DrawContext, MethodDescriptor, MethodId, MethodSettings, ScalarSettings};
use crate::{ui::viewport::project_world, ui::visualization::Dataset};
use eframe::egui::{self, Color32, Vec2};

pub const DESCRIPTOR: MethodDescriptor = MethodDescriptor {
    id: MethodId::Scalars,
    label: "World scalars",
    accepts: super::super::DatasetKind::WorldScalars,
    defaults,
    draw,
    show_settings,
};
fn defaults() -> MethodSettings {
    MethodSettings::Scalars(ScalarSettings {
        radius_pixels: 4.0,
        range: [0.0, 1.0],
    })
}
pub(super) fn show_settings(ui: &mut egui::Ui, settings: &mut MethodSettings) {
    let settings = match settings {
        MethodSettings::Scalars(settings) | MethodSettings::Magnitudes(settings) => settings,
        _ => return,
    };
    ui.add(
        crate::ui::slider::ValueSlider::new(&mut settings.radius_pixels, 2.0..=24.0)
            .text("Radius (pixels)"),
    );
    ui.label("Color range (represented values)");
    ui.add(crate::ui::numeric_field::WrappedDragValue::new(&mut settings.range[0]).speed(0.01));
    ui.add(crate::ui::numeric_field::WrappedDragValue::new(&mut settings.range[1]).speed(0.01));
}
fn draw(context: &mut DrawContext<'_>, settings: MethodSettings) -> Result<(), String> {
    let (Dataset::WorldScalars(samples), MethodSettings::Scalars(settings)) =
        (&context.data.data, settings)
    else {
        return Err("Scalars expects world scalar data".into());
    };
    draw_values(
        context,
        settings,
        samples
            .iter()
            .map(|sample| (sample.position, sample.value.clone())),
    )
}

pub(super) fn draw_values(
    context: &mut DrawContext<'_>,
    settings: ScalarSettings,
    samples: impl Iterator<Item = ([f64; 3], Result<f64, String>)>,
) -> Result<(), String> {
    let [minimum, maximum] = settings.range;
    for (world_position, value) in samples {
        let Ok(value) = value else { continue };
        if !value.is_finite() {
            continue;
        }
        let Some(position) = project_world(world_position, context.view, context.rect) else {
            continue;
        };
        let t = if maximum > minimum {
            ((value - minimum) / (maximum - minimum)).clamp(0.0, 1.0) as f32
        } else {
            0.5
        };
        let color = Color32::from_rgb(
            (45.0 + 205.0 * t) as u8,
            (95.0 + 70.0 * (1.0 - t)) as u8,
            (230.0 - 200.0 * t) as u8,
        );
        context
            .painter
            .circle_filled(position, settings.radius_pixels, color.gamma_multiply(0.65));
    }
    context.painter.text(
        context.rect.right_bottom() + Vec2::new(-14.0, -11.0),
        egui::Align2::RIGHT_BOTTOM,
        format!(
            "{} · {} … {} ({})",
            context.data.label,
            super::canvas::value_label(minimum, context.data.declared_unit.as_deref()),
            super::canvas::value_label(maximum, context.data.declared_unit.as_deref()),
            context.data.declared_unit.as_deref().unwrap_or("unitless")
        ),
        egui::FontId::monospace(11.0),
        Color32::WHITE,
    );
    Ok(())
}
