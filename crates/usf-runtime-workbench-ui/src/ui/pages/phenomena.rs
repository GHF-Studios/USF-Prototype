//! Workbench display for Phenomenon associations and observed properties.
//! Association labels are never interpreted as ontology.
use crate::runtime::{
    DefinitionInventory, ObservationContext, RuntimeAccess, RuntimeCommand, UniverseSnapshot,
};
use crate::{
    ui::canvas_navigation,
    ui::selection::SelectionState,
    ui::viewport::ViewState,
    ui::visualization::{
        providers::{ProviderId, ProviderRegistry},
        representations::{ViewportLayer, canvas, default_world_composition},
    },
    ui::workspace_layout::{self, WorkspaceLayoutState},
};
use eframe::egui;
use usf_core::phenomenon::PhenomenonId;

#[path = "phenomena/hierarchy.rs"]
mod hierarchy;
#[path = "phenomena/inspector.rs"]
mod inspector;
pub(crate) use inspector::draw_property_controls;

#[derive(Default)]
pub struct PhenomenaPage {
    view: Option<ViewState>,
    hierarchy: hierarchy::State,
}

impl PhenomenaPage {
    pub(crate) fn view_for_toolbar(
        &mut self,
        snapshot: &UniverseSnapshot,
        providers: &ProviderRegistry,
    ) -> Option<&mut ViewState> {
        self.ensure_view(snapshot, providers);
        self.view.as_mut()
    }

    pub fn release_cursor(&mut self, context: &egui::Context) {
        if let Some(view) = &mut self.view {
            canvas_navigation::release_cursor(context, view);
        }
    }

    pub fn draw(
        &mut self,
        ui: &mut egui::Ui,
        inventory: &DefinitionInventory,
        snapshot: &UniverseSnapshot,
        state: &dyn RuntimeAccess,
        observation: &mut ObservationContext,
        selection: &mut SelectionState,
        layout: &mut WorkspaceLayoutState,
        providers: &ProviderRegistry,
    ) -> Vec<RuntimeCommand> {
        let mut pending = Vec::new();
        self.ensure_view(snapshot, providers);
        let panes = layout.begin(ui);
        if let Some(rect) = panes.browse {
            workspace_layout::show_pane(ui, rect, |ui| {
                hierarchy::draw(
                    ui,
                    inventory,
                    snapshot,
                    observation,
                    selection,
                    &mut pending,
                    &mut self.hierarchy,
                );
            });
        }
        workspace_layout::show_pane(ui, panes.view, |ui| {
            ui.set_min_size(panes.view.size());
            self.draw_spatial(ui, snapshot, state, observation, selection, providers);
        });
        if let Some(rect) = panes.inspector {
            workspace_layout::show_pane(ui, rect, |ui| {
                if let Some(view) = &mut self.view {
                    inspector::draw(
                        ui,
                        inventory,
                        snapshot,
                        observation,
                        selection,
                        view,
                        panes.view.width() / panes.view.height().max(1.0),
                        state,
                        providers,
                        &mut pending,
                    );
                }
            });
        }
        if !pending.is_empty() {
            self.hierarchy.clear_feedback();
        }
        pending
    }

    pub fn record_apply_results(&mut self, results: impl IntoIterator<Item = Result<(), String>>) {
        self.hierarchy.record_apply_results(results);
    }

    fn draw_spatial(
        &mut self,
        ui: &mut egui::Ui,
        snapshot: &UniverseSnapshot,
        state: &dyn RuntimeAccess,
        observation: &mut ObservationContext,
        selection: &SelectionState,
        providers: &ProviderRegistry,
    ) {
        if let Some(view) = &mut self.view {
            view.composition
                .layers
                .iter_mut()
                .filter(|layer| {
                    matches!(
                        layer.source.id(),
                        ProviderId::PhenomenonPoints | ProviderId::Trajectories
                    )
                })
                .for_each(|layer| {
                    layer
                        .source
                        .set_phenomenon_filter(observation.selected_phenomenon)
                });
            let selected_ids = selection.summary().selected;
            let frame = crate::ui::viewport_canvas::begin(
                ui,
                view,
                crate::ui::viewport_canvas::Interaction::Camera,
                snapshot,
                observation,
                providers,
            );
            let rect = frame.rect;
            let response = &frame.response;
            let render_layers = layers_with_selected_phenomena(
                &view.composition.layers,
                &selected_ids,
                observation.selected_phenomenon,
            );
            let output = canvas::draw_layers_with_selection(
                &frame.painter,
                rect,
                view,
                &render_layers,
                snapshot,
                observation,
                state,
                observation.selected_phenomenon,
                observation.selected_realization,
                providers,
            );
            for error in output.errors {
                ui.colored_label(egui::Color32::LIGHT_RED, error);
            }
            if response.clicked() {
                if let Some(pointer) = response.interact_pointer_pos() {
                    if let Some(point) = crate::ui::viewport_canvas::hit_test_last_drawn_point(
                        &output.points,
                        pointer,
                        view,
                        rect,
                    ) {
                        observation.selected_phenomenon = point.point.phenomenon_id;
                    }
                }
            }
            let point_property = view
                .composition
                .layers
                .iter()
                .find(|layer| layer.source.id() == ProviderId::PhenomenonPoints)
                .and_then(|layer| layer.source.point_property());
            let has_point = inspector::snapshot_has_spatial_point(
                snapshot,
                observation,
                None,
                point_property,
                state,
                providers,
            );
            let selected_present = snapshot
                .phenomena
                .iter()
                .any(|item| Some(item.id) == observation.selected_phenomenon);
            if !has_point
                || (observation.selected_phenomenon.is_some()
                    && selected_present
                    && !inspector::snapshot_has_spatial_point(
                        snapshot,
                        observation,
                        observation.selected_phenomenon,
                        point_property,
                        state,
                        providers,
                    ))
            {
                ui.weak("No point at this scale.");
            }
            crate::ui::viewport_canvas::finish(&frame, view);
        }
    }

    fn ensure_view(&mut self, snapshot: &UniverseSnapshot, providers: &ProviderRegistry) {
        if self.view.is_some() {
            return;
        }
        let mut view = ViewState::default();
        view.composition = default_world_composition(snapshot, providers);
        self.view = Some(view);
    }
}

/// Clone the persisted page view and expand only per-Phenomenon representations for
/// a multi-selection. Core observations remain focused on one Phenomenon, while this
/// local preview can show the full selected set without persisting generated layers.
fn layers_with_selected_phenomena(
    layers: &[ViewportLayer],
    selected: &[PhenomenonId],
    focused: Option<PhenomenonId>,
) -> Vec<ViewportLayer> {
    layers
        .iter()
        .flat_map(|layer| {
            let is_per_phenomenon = matches!(
                layer.source.id(),
                ProviderId::PhenomenonPoints | ProviderId::Trajectories
            );
            if is_per_phenomenon && selected.len() > 1 {
                selected
                    .iter()
                    .map(|id| {
                        let mut selected_layer = layer.clone();
                        selected_layer.source.set_phenomenon_filter(Some(*id));
                        selected_layer
                    })
                    .collect::<Vec<_>>()
            } else {
                let mut focused_layer = layer.clone();
                if is_per_phenomenon {
                    focused_layer.source.set_phenomenon_filter(focused);
                }
                vec![focused_layer]
            }
        })
        .collect()
}
