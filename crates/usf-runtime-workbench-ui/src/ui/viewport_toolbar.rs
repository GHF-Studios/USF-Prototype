//! Shared toolbar for configurable world viewports.
use crate::runtime::{ObservationContext, ScaleSelection, UniverseSnapshot};
use crate::ui::selection::SelectionState;
use crate::ui::{
    view_controls,
    viewport::ViewState,
    visualization::{providers::ProviderRegistry, representations::controls},
};
use eframe::egui;

pub fn draw_controls(
    ui: &mut egui::Ui,
    view: &mut ViewState,
    selection: &mut SelectionState,
    snapshot: &UniverseSnapshot,
    observation: &mut ObservationContext,
    providers: &ProviderRegistry,
) {
    if view.observed_scale != observation.scale
        || view.composite_scales != observation.composite_scales
    {
        view.observed_scale.clone_from(&observation.scale);
        view.composite_scales = observation.composite_scales;
        let extent = if observation.is_composite() {
            observation
                .scale
                .specific()
                .and_then(|scale| {
                    crate::ui::visualization::providers::scale_extent(snapshot, scale)
                })
                .or_else(|| crate::ui::visualization::providers::scale_composite_extent(snapshot))
        } else {
            observation
                .scale
                .specific()
                .and_then(|scale| {
                    crate::ui::visualization::providers::scale_extent(snapshot, scale)
                })
                .or(snapshot.spatial_extent)
        };
        if let Some(extent) = extent {
            let address = observation
                .scale
                .specific()
                .or(snapshot.selected_scale.as_deref())
                .and_then(|scale| {
                    snapshot
                        .spatial_geometry
                        .iter()
                        .find(|geometry| geometry.scale == scale)
                })
                .and_then(|geometry| geometry.realization_address.clone());
            let rect = ui.ctx().content_rect();
            view.focus_extent_in_address(
                extent.center,
                extent.radius,
                rect.width() / rect.height().max(1.0),
                address,
            );
        }
    }
    crate::ui::menu::toolbar(ui, "Scale", crate::ui::menu::ToolbarIcon::Scales, |ui| {
        ui.set_min_width(150.0);
        let current = if observation.scale.is_all() {
            "All scales"
        } else {
            observation
                .scale
                .specific()
                .or(snapshot.selected_scale.as_deref())
                .or_else(|| snapshot.scales.first().map(String::as_str))
                .unwrap_or("No scale")
        };
        if observation.composite_scales {
            ui.label(format!("Nested scale grid · S{current}"));
        } else {
            ui.label(format!("Viewing: {current}"));
        }
        ui.separator();
        if ui
            .selectable_label(observation.composite_scales, "Nested scale grid")
            .on_hover_text("Show the declared scale ladder around the active scale-local camera.")
            .clicked()
        {
            observation.composite_scales = !observation.composite_scales;
        }
        egui::ScrollArea::vertical()
            .id_salt("viewport_scale_choices")
            .max_height((ui.ctx().content_rect().height() - 96.0).clamp(80.0, 620.0))
            .show(ui, |ui| {
                for scale in &snapshot.scales {
                    if ui
                        .selectable_label(
                            observation.scale.specific() == Some(scale.as_str()),
                            scale,
                        )
                        .clicked()
                    {
                        select_scale(observation, scale);
                    }
                }
            });
    });
    view_controls::draw_menu(ui, view);
    view_controls::draw_camera_menu(ui, view, selection, snapshot, observation);
    crate::ui::selection::draw_menu(ui, selection, observation, snapshot);
    controls::draw_visualizations_menu(ui, &mut view.composition, snapshot, observation, providers);
}

fn select_scale(observation: &mut ObservationContext, scale: &str) {
    observation.scale = ScaleSelection::Specific(scale.to_owned());
}
