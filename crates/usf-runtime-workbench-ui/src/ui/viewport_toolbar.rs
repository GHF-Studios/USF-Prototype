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
    if let ScaleSelection::Specific(scale) = &observation.scale {
        view.composite_scale_floor = Some(scale.clone());
    }
    if view.observed_scale != observation.scale {
        view.composite_scale_scroll = 0.0;
        view.observed_scale.clone_from(&observation.scale);
        if observation.scale.is_all() {
            // Preserve the last selected scale when entering composite mode.
            // If the caller entered All directly, begin at the coarsest chart.
            let remembered_scale_is_available = view
                .composite_scale_floor
                .as_deref()
                .and_then(crate::ui::scale_navigation::parse_scale_label)
                .is_some_and(|remembered| {
                    snapshot.scales.iter().any(|scale| {
                        crate::ui::scale_navigation::parse_scale_label(scale) == Some(remembered)
                    })
                });
            if !remembered_scale_is_available {
                view.composite_scale_floor = snapshot
                    .scales
                    .iter()
                    .filter(|scale| crate::ui::scale_navigation::parse_scale_label(scale).is_some())
                    .max_by_key(|scale| crate::ui::scale_navigation::parse_scale_label(scale))
                    .cloned();
            }
            view.chart_anchor = view.composite_scale_floor.as_deref().and_then(|scale| {
                crate::ui::scale_navigation::anchor_for_scale(view, snapshot, scale).or_else(|| {
                    snapshot
                        .spatial_charts
                        .iter()
                        .filter(|chart| chart.scale == scale)
                        .map(|chart| chart.id)
                        .min()
                })
            });
            let extent = view.chart_anchor.map_or_else(
                || {
                    crate::ui::visualization::providers::scale_composite_extent(
                        snapshot,
                        view.composite_scale_floor.as_deref(),
                    )
                },
                |anchor| {
                    crate::ui::visualization::providers::scale_composite_extent_in_chart(
                        snapshot,
                        anchor,
                        view.composite_scale_floor.as_deref(),
                    )
                },
            );
            if let Some(extent) = extent {
                let rect = ui.ctx().content_rect();
                view.focus_extent(
                    extent.center,
                    extent.radius,
                    rect.width() / rect.height().max(1.0),
                );
            }
        } else if let Some(scale) = observation.scale.specific() {
            if let Some(anchor) =
                crate::ui::scale_navigation::anchor_for_scale(view, snapshot, scale)
            {
                view.chart_anchor = Some(anchor);
                if let Some(extent) = crate::ui::visualization::providers::scale_extent_in_chart(
                    snapshot, scale, anchor,
                ) {
                    let rect = ui.ctx().content_rect();
                    view.focus_extent(
                        extent.center,
                        extent.radius,
                        rect.width() / rect.height().max(1.0),
                    );
                }
            } else if let Some(anchor) = snapshot
                .spatial_charts
                .iter()
                .filter(|chart| chart.scale == scale)
                .map(|chart| chart.id)
                .min()
            {
                // A specific-scale view may switch into a disconnected chart
                // tree. Start in that chart's own frame rather than retaining
                // an unrelated anchor that would hide all of its geometry.
                view.chart_anchor = Some(anchor);
                if let Some(extent) = crate::ui::visualization::providers::scale_extent_in_chart(
                    snapshot, scale, anchor,
                ) {
                    let rect = ui.ctx().content_rect();
                    view.focus_extent(
                        extent.center,
                        extent.radius,
                        rect.width() / rect.height().max(1.0),
                    );
                }
            } else {
                view.chart_anchor = None;
                if let Some(extent) =
                    crate::ui::visualization::providers::scale_extent(snapshot, scale)
                        .or(snapshot.spatial_extent)
                {
                    let rect = ui.ctx().content_rect();
                    view.focus_extent(
                        extent.center,
                        extent.radius,
                        rect.width() / rect.height().max(1.0),
                    );
                }
            }
        } else if let Some(extent) = snapshot.spatial_extent {
            view.chart_anchor = None;
            let rect = ui.ctx().content_rect();
            view.focus_extent(
                extent.center,
                extent.radius,
                rect.width() / rect.height().max(1.0),
            );
        } else {
            // Default scale has no explicit chart contract. Do not retain an
            // anchor from the previous specific or composite view.
            view.chart_anchor = None;
        }
    }
    crate::ui::menu::toolbar(ui, "Scale", crate::ui::menu::ToolbarIcon::Scales, |ui| {
        ui.set_min_width(150.0);
        let current = match &observation.scale {
            ScaleSelection::Default => "default",
            ScaleSelection::All => "all scales",
            ScaleSelection::Specific(scale) => scale,
        };
        ui.label(format!("Viewing: {current}"));
        ui.separator();
        egui::ScrollArea::vertical()
            .id_salt("viewport_scale_choices")
            .max_height((ui.ctx().content_rect().height() - 96.0).clamp(80.0, 620.0))
            .show(ui, |ui| {
                if ui
                    .selectable_label(observation.scale.is_all(), "All scales")
                    .clicked()
                {
                    observation.scale = ScaleSelection::All;
                }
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
