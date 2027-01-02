//! Shared toolbar for configurable world viewports.
use crate::runtime::{ObservationContext, UniverseSnapshot};
use crate::ui::selection::SelectionState;
use crate::ui::{
    view_controls,
    viewport::ViewState,
    visualization::{providers::ProviderRegistry, representations::controls},
};
use egui;

pub fn draw_controls(
    ui: &mut egui::Ui,
    view: &mut ViewState,
    selection: &mut SelectionState,
    snapshot: &UniverseSnapshot,
    observation: &mut ObservationContext,
    providers: &ProviderRegistry,
) {
    let selected_scale = observation
        .scale
        .specific()
        .or(snapshot.selected_scale.as_deref())
        .and_then(|label| label.parse::<i8>().ok())
        .and_then(usf_core::Scale::new);
    if let Some(scale) = selected_scale.filter(|scale| view.focus_address.scale() != *scale) {
        view.rebase_scale(view.focus_address.scale(), scale);
    }
    let current = observation
        .scale
        .specific()
        .or(snapshot.selected_scale.as_deref())
        .or_else(|| snapshot.scales.first().map(String::as_str))
        .unwrap_or("No scale");
    ui.label(format!("S{current} · scroll to zoom"))
        .on_hover_text("Scroll over the viewport to change scale. The Camera menu controls boom length independently.");
    view_controls::draw_menu(ui, view);
    view_controls::draw_camera_menu(ui, view, selection, snapshot, observation);
    crate::ui::selection::draw_menu(ui, selection, observation, snapshot);
    controls::draw_visualizations_menu(ui, &mut view.composition, snapshot, observation, providers);
}
