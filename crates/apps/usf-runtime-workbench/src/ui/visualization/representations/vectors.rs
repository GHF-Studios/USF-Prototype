//! Quantitative vector glyphs: transform values to world endpoints, then project.
use super::{
    DrawContext, MethodDescriptor, MethodId, MethodSettings, VectorLengthMode, VectorSettings,
};
use crate::{
    ui::viewport::{ViewMode, ViewState, project_world},
    ui::visualization::{Dataset, WorldSample},
};
use eframe::egui::{self, Color32, Rect, Stroke};

pub const DESCRIPTOR: MethodDescriptor = MethodDescriptor {
    id: MethodId::Vectors,
    label: "World vectors",
    accepts: super::super::DatasetKind::WorldVectors,
    defaults,
    draw: draw_dataset,
    show_settings,
};
fn defaults() -> MethodSettings {
    MethodSettings::Vectors(VectorSettings::default())
}
fn show_settings(ui: &mut egui::Ui, settings: &mut MethodSettings) {
    let MethodSettings::Vectors(settings) = settings else {
        return;
    };
    ui.selectable_value(
        &mut settings.length_mode,
        VectorLengthMode::Magnitude,
        "Magnitude-scaled length",
    );
    ui.selectable_value(
        &mut settings.length_mode,
        VectorLengthMode::DirectionOnly,
        "Direction only",
    );
    match settings.length_mode {
        VectorLengthMode::Magnitude => number(ui, "World units per data unit", &mut settings.scale),
        VectorLengthMode::DirectionOnly => number(
            ui,
            "Direction world length",
            &mut settings.direction_world_length,
        ),
    }
    number(ui, "Maximum world length", &mut settings.max_world_length);
}
fn number(ui: &mut egui::Ui, label: &str, value: &mut f64) {
    ui.horizontal(|ui| {
        ui.label(label);
        ui.add(
            crate::ui::numeric_field::WrappedDragValue::new(value)
                .speed(0.01)
                .range(0.0..=1.0e12),
        );
    });
}
fn draw_dataset(context: &mut DrawContext<'_>, settings: MethodSettings) -> Result<(), String> {
    let (Dataset::WorldVectors(samples), MethodSettings::Vectors(settings)) =
        (&context.data.data, settings)
    else {
        return Err("Vectors expects world vector data".into());
    };
    draw(
        context.painter,
        context.rect,
        context.view,
        samples,
        settings,
    );
    Ok(())
}

pub fn vector_endpoint(
    origin: [f64; 3],
    vector: [f64; 3],
    settings: VectorSettings,
) -> Option<[f64; 3]> {
    if !origin
        .iter()
        .chain(vector.iter())
        .all(|value| value.is_finite())
    {
        return None;
    }
    let magnitude = vector[0].hypot(vector[1]).hypot(vector[2]);
    if magnitude == 0.0 || !magnitude.is_finite() {
        return None;
    }
    let requested = match settings.length_mode {
        VectorLengthMode::Magnitude => {
            if !settings.scale.is_finite() || settings.scale < 0.0 {
                return None;
            }
            magnitude * settings.scale
        }
        VectorLengthMode::DirectionOnly => settings.direction_world_length,
    };
    if requested.is_nan()
        || requested <= 0.0
        || !settings.max_world_length.is_finite()
        || settings.max_world_length <= 0.0
    {
        return None;
    }
    let length = requested.min(settings.max_world_length);
    let endpoint = std::array::from_fn(|axis| origin[axis] + vector[axis] / magnitude * length);
    endpoint
        .iter()
        .all(|value| value.is_finite())
        .then_some(endpoint)
}

fn draw(
    painter: &egui::Painter,
    rect: Rect,
    view: &ViewState,
    samples: &[WorldSample<[f64; 3]>],
    settings: VectorSettings,
) {
    for sample in samples {
        let Ok(value) = sample.value else { continue };
        let Some(endpoint) = vector_endpoint(sample.position, value, settings) else {
            continue;
        };
        let (Some(start), Some(end)) = (
            project_world(sample.position, view, rect),
            project_world(endpoint, view, rect),
        ) else {
            continue;
        };
        // The center reticle belongs to the viewport, not to whichever field
        // sample happens to project underneath it.
        if view.mode == ViewMode::Perspective && start.distance(rect.center()) < 6.0 {
            continue;
        }
        if start.distance(end) > 0.1 {
            painter.arrow(
                start,
                end - start,
                Stroke::new(1.6, Color32::from_rgb(91, 220, 184)),
            );
        }
    }
}

impl Default for VectorSettings {
    fn default() -> Self {
        Self {
            length_mode: VectorLengthMode::Magnitude,
            scale: 1.0,
            max_world_length: 0.2,
            direction_world_length: 0.2,
        }
    }
}
