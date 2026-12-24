//! Shared toolbar for configurable world viewports.
use crate::runtime_api::{ObservationContext, UniverseSnapshot};
use crate::ui::workspace_layout::WorkspaceLayoutState;
use crate::ui::{view_controls, viewport::ViewState, visualization::representations::controls};
use eframe::egui;

pub fn draw(
    ui: &mut egui::Ui,
    layout: &mut WorkspaceLayoutState,
    view: &mut ViewState,
    snapshot: &UniverseSnapshot,
    observation: &ObservationContext,
    additional: impl FnOnce(&mut egui::Ui),
) {
    ui.horizontal(|ui| {
        layout.draw_menu(ui);
        view_controls::draw_menu(ui, view);
        controls::draw_layers_menu(ui, &mut view.instances, snapshot, observation);
        additional(ui);
    });
}
