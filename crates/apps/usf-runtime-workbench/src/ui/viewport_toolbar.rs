//! Shared toolbar for configurable world viewports.
use crate::runtime_api::{ObservationContext, UniverseSnapshot};
use crate::ui::selection::SelectionState;
use crate::ui::workspace_layout::WorkspaceLayoutState;
use crate::ui::{view_controls, viewport::ViewState, visualization::representations::controls};
use eframe::egui;

pub fn draw(
    ui: &mut egui::Ui,
    layout: &mut WorkspaceLayoutState,
    view: &mut ViewState,
    selection: &mut SelectionState,
    snapshot: &UniverseSnapshot,
    observation: &mut ObservationContext,
    additional: impl FnOnce(&mut egui::Ui),
) {
    crate::ui::panel_bar::show(ui, |ui| {
        layout.draw_menu(ui);
        view_controls::draw_menu(ui, view);
        view_controls::draw_camera_menu(ui, view, selection, snapshot, observation);
        crate::ui::selection::draw_menu(ui, selection, observation, snapshot);
        controls::draw_visualizations_menu(ui, &mut view.composition, snapshot, observation);
        additional(ui);
    });
}
