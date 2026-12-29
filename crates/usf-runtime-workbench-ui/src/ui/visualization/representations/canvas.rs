//! Shared world canvas: resolve typed provider data, validate, then dispatch by method descriptor.
use super::{depth_surface, draw_single, InteractivePoint};
use crate::runtime::{ObservationContext, RuntimeAccess, UniverseSnapshot};
use crate::{
    ui::viewport::ViewState,
    ui::visualization::{
        providers::{provide_for_view, ProviderRegistry},
        Dataset,
    },
};
use eframe::egui::{self, Rect};
use usf_core::phenomenon::PhenomenonId;

#[derive(Default)]
pub struct CanvasOutput {
    pub points: Vec<InteractivePoint>,
    pub errors: Vec<String>,
}

/// Shared by the Universe and inspection pages; each pane supplies its own view.
pub fn draw_composition(
    painter: &egui::Painter,
    rect: Rect,
    view: &ViewState,
    snapshot: &UniverseSnapshot,
    observation: &ObservationContext,
    state: &dyn RuntimeAccess,
    providers: &ProviderRegistry,
) -> CanvasOutput {
    draw_composition_with_selection(
        painter,
        rect,
        view,
        snapshot,
        observation,
        state,
        observation.selected_phenomenon,
        observation.selected_realization,
        providers,
    )
}

/// Render provider data from the complete observation context while allowing
/// a page to keep another tab's Phenomenon selection out of its presentation.
pub fn draw_composition_with_selection(
    painter: &egui::Painter,
    rect: Rect,
    view: &ViewState,
    snapshot: &UniverseSnapshot,
    observation: &ObservationContext,
    state: &dyn RuntimeAccess,
    selected_phenomenon: Option<PhenomenonId>,
    selected_realization: Option<usf_core::phenomenon::RealizationId>,
    providers: &ProviderRegistry,
) -> CanvasOutput {
    let mut output = CanvasOutput::default();
    let mut surfaces = depth_surface::SurfaceBatch::default();
    for layer in &view.composition.layers {
        if !layer.visible {
            continue;
        }
        let result = provide_for_view(
            providers,
            snapshot,
            observation,
            &layer.source,
            view.position,
            state,
        )
        .and_then(|mut data| {
            if observation.scale.is_all() {
                let active_scale = view.composite_scale_floor.as_deref();
                if let Some(active_value) = active_scale.and_then(scale_number) {
                    if let Dataset::SpatialGeometry(geometry) = &mut data.data {
                        geometry.retain(|item| {
                            scale_number(&item.snapshot.scale)
                                .is_none_or(|value| value >= active_value)
                        });
                    }
                }
            }
            layer.validate(&data)?;
            draw_single(
                painter,
                rect,
                view,
                &data,
                layer.representation,
                selected_phenomenon,
                selected_realization,
                &mut output.points,
                &mut surfaces,
            )
        });
        if let Err(error) = result {
            output.errors.push(error);
        }
    }
    depth_surface::paint(painter, rect, view, surfaces);
    output
}

fn scale_number(label: &str) -> Option<i32> {
    label.strip_prefix('S').unwrap_or(label).parse().ok()
}

pub fn value_label(value: f64, declared_unit: Option<&str>) -> String {
    match declared_unit {
        Some(unit) if !unit.is_empty() => format!("{value:.3} {unit}"),
        _ => format!("{value:.3}"),
    }
}
