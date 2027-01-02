//! Shared world canvas: resolve typed provider data, validate, then dispatch by method descriptor.
use super::{depth_surface, draw_single, InteractivePoint};
use crate::runtime::{ObservationContext, RuntimeAccess, UniverseSnapshot};
use crate::{
    ui::viewport::ViewState,
    ui::visualization::providers::{provide_for_view, ProviderRegistry},
};
use egui::{self, Rect};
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
    #[cfg(feature = "profiling-tracy")]
    let _span = bevy::log::info_span!(
        "usf.presentation.provider_composition",
        scale = ?observation.scale,
        layers = view.composition.layers.len(),
    )
    .entered();
    let mut output = CanvasOutput::default();
    let mut surfaces = depth_surface::SurfaceBatch::default();
    for layer in &view.composition.layers {
        if !layer.visible {
            continue;
        }
        // Composite mode composes the nested world grid and authored surfaces.
        // Field overlays still use one scale-local sampling contract and are
        // held back until their own cross-scale mapping is authored.
        if observation.is_composite()
            && !matches!(
                layer.source,
                super::super::providers::ProviderRequest::CoordinateFrame
                    | super::super::providers::ProviderRequest::SpatialGeometry
            )
        {
            continue;
        }
        let result = provide_for_view(
            providers,
            snapshot,
            observation,
            &layer.source,
            view.position,
            state,
            &view.focus_address,
        )
        .and_then(|data| {
            layer.validate(&data)?;
            draw_single(
                painter,
                rect,
                view,
                observation,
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

pub fn value_label(value: f64, declared_unit: Option<&str>) -> String {
    match declared_unit {
        Some(unit) if !unit.is_empty() => format!("{value:.3} {unit}"),
        _ => format!("{value:.3}"),
    }
}
