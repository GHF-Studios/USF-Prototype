//! Shared world canvas: resolve typed provider data, validate, then dispatch by method descriptor.
use super::{draw_single, InteractivePoint};
use crate::runtime_api::{ObservationContext, UniverseSnapshot, UniverseState};
use crate::{ui::viewport::ViewState, ui::visualization::providers::provide_for_view};
use eframe::egui::{self, Rect};
use usf_core::phenomenon::PhenomenonId;

#[derive(Default)]
pub struct CanvasOutput {
    pub points: Vec<InteractivePoint>,
    pub errors: Vec<String>,
}

/// Shared by the Universe and inspection pages; each pane supplies its own view.
pub fn draw_instances(
    painter: &egui::Painter,
    rect: Rect,
    view: &ViewState,
    snapshot: &UniverseSnapshot,
    observation: &ObservationContext,
    state: &dyn UniverseState,
) -> CanvasOutput {
    draw_instances_with_selection(
        painter,
        rect,
        view,
        snapshot,
        observation,
        state,
        observation.selected_phenomenon,
    )
}

/// Render provider data from the complete observation context while allowing
/// a page to keep another tab's Phenomenon selection out of its presentation.
pub fn draw_instances_with_selection(
    painter: &egui::Painter,
    rect: Rect,
    view: &ViewState,
    snapshot: &UniverseSnapshot,
    observation: &ObservationContext,
    state: &dyn UniverseState,
    selected_phenomenon: Option<PhenomenonId>,
) -> CanvasOutput {
    let mut output = CanvasOutput::default();
    for instance in &view.instances {
        if !instance.visible {
            continue;
        }
        let result = provide_for_view(
            snapshot,
            observation,
            &instance.provider,
            view.position,
            instance.field_sampling,
            state,
        )
        .and_then(|data| {
            instance.validate(&data)?;
            draw_single(
                painter,
                rect,
                view,
                &data,
                instance.settings,
                selected_phenomenon,
                &mut output.points,
            )
        });
        if let Err(error) = result {
            output.errors.push(error);
        }
    }
    output
}

pub fn value_label(value: f64, declared_unit: Option<&str>) -> String {
    match declared_unit {
        Some(unit) if !unit.is_empty() => format!("{value:.3} {unit}"),
        _ => format!("{value:.3}"),
    }
}
