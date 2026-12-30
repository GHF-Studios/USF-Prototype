//! Interactive Field inspection. Providers choose source
//! data; shared representation methods decide how world-valued data is shown.
use crate::runtime::{
    DefinitionInventory, ObservationContext, RuntimeAccess, RuntimeCommand, UniverseSnapshot,
};
use crate::{
    ui::action_feedback::ActionFeedback,
    ui::canvas_navigation,
    ui::value_view,
    ui::viewport::ViewState,
    ui::visualization::{
        Dataset, SourceIdentity,
        provider_config::ComputedFieldValueKind,
        providers::{ProviderRegistry, ProviderRequest},
        representations::{
            MethodId, VectorLengthMode, VectorSettings, ViewportLayer, ViewportLayerId, canvas,
        },
    },
    ui::workspace_layout,
};
use eframe::egui;

mod browser;
use browser::{FieldBrowser, SourceChoice};

pub struct FieldsPage {
    browser: FieldBrowser,
    view: Option<ViewState>,
    browser_layer: Option<ViewportLayerId>,
    source_error: Option<String>,
    apply_feedback: ActionFeedback,
}

impl Default for FieldsPage {
    fn default() -> Self {
        Self {
            browser: FieldBrowser::default(),
            view: None,
            browser_layer: None,
            source_error: None,
            apply_feedback: ActionFeedback::default(),
        }
    }
}

impl FieldsPage {
    pub(crate) fn view_for_toolbar(
        &mut self,
        inventory: &DefinitionInventory,
        snapshot: &UniverseSnapshot,
    ) -> Option<&mut ViewState> {
        self.ensure_selection(inventory, snapshot);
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
        layout: &mut crate::ui::workspace_layout::WorkspaceLayoutState,
        providers: &ProviderRegistry,
    ) -> Vec<RuntimeCommand> {
        let mut pending = Vec::new();
        self.ensure_selection(inventory, snapshot);
        let panes = layout.begin(ui);
        if let Some(rect) = panes.browse {
            workspace_layout::show_pane(ui, rect, |ui| {
                if self.browser.draw(ui, inventory, snapshot, &mut pending) {
                    self.source_error = None;
                    self.apply_feedback.clear();
                    self.reset_view();
                }
            });
        }
        workspace_layout::show_pane(ui, panes.view, |ui| {
            ui.set_min_size(panes.view.size());
            self.draw_visualization(ui, snapshot, observation, state, providers);
        });
        if let Some(rect) = panes.inspector {
            workspace_layout::show_pane(ui, rect, |ui| {
                crate::ui::inspector::show(ui, "fields_inspector", |ui| {
                    pending.extend(self.draw_inspector(
                        ui,
                        inventory,
                        snapshot,
                        state,
                        observation,
                        providers,
                    ));
                });
            });
        }
        pending
    }

    pub fn record_apply_results(&mut self, results: impl IntoIterator<Item = Result<(), String>>) {
        self.apply_feedback.record(results);
    }

    fn ensure_selection(&mut self, inventory: &DefinitionInventory, snapshot: &UniverseSnapshot) {
        if self.browser.ensure_selection(inventory, snapshot) {
            self.reset_view();
        }
    }

    fn reset_view(&mut self) {
        let selected_source = self.browser.selected().and_then(|choice| match choice {
            SourceChoice::Computed { value_kind, .. } => Some((
                choice.request(),
                match value_kind {
                    ComputedFieldValueKind::Vector3 => MethodId::Vectors,
                    ComputedFieldValueKind::Scalar | ComputedFieldValueKind::BooleanOccupancy => {
                        MethodId::Scalars
                    }
                },
            )),
            SourceChoice::Stored { .. } => None,
        });

        if self.view.is_none() {
            let mut view = ViewState::default();
            if let Ok(grid) = ViewportLayer::new(ProviderRequest::CoordinateFrame, MethodId::Grid) {
                view.composition.layers.push(grid);
            }
            self.view = Some(view);
        }
        let Some(view) = self.view.as_mut() else {
            return;
        };

        if let Some((source, method)) = selected_source {
            let existing = self.browser_layer.and_then(|id| {
                view.composition
                    .layers
                    .iter_mut()
                    .find(|layer| layer.id() == id)
            });
            if let Some(layer) = existing {
                let mut source = source;
                match (&layer.source, &mut source) {
                    (
                        ProviderRequest::ComputedVectors {
                            sampling: current, ..
                        },
                        ProviderRequest::ComputedVectors { sampling, .. },
                    )
                    | (
                        ProviderRequest::ComputedScalars {
                            sampling: current, ..
                        },
                        ProviderRequest::ComputedScalars { sampling, .. },
                    ) => *sampling = *current,
                    _ => {}
                }
                layer.source = source;
                if layer.representation.method() != method {
                    layer.representation = method.default_settings();
                }
            } else if let Ok(mut layer) = ViewportLayer::new(source, method) {
                if method == MethodId::Vectors {
                    layer.representation =
                        crate::ui::visualization::representations::MethodSettings::Vectors(
                            VectorSettings {
                                length_mode: VectorLengthMode::DirectionOnly,
                                scale: 1.0,
                                max_world_length: 1.4,
                                direction_world_length: 1.4,
                            },
                        );
                }
                self.browser_layer = Some(layer.id());
                view.composition.layers.push(layer);
            }
        } else if let Some(id) = self.browser_layer.take() {
            view.composition.remove_layer(id);
        }
    }

    fn draw_inspector(
        &mut self,
        ui: &mut egui::Ui,
        inventory: &DefinitionInventory,
        snapshot: &UniverseSnapshot,
        state: &dyn RuntimeAccess,
        observation: &ObservationContext,
        providers: &ProviderRegistry,
    ) -> Vec<RuntimeCommand> {
        let pending = Vec::new();
        let Some(choice) = self.browser.selected().cloned() else {
            ui.label("Choose a Field from the navigator.");
            return pending;
        };
        let request = choice.request();
        let label = choice.label(snapshot);
        ui.strong(label);
        if let Some(field_id) = match &choice {
            SourceChoice::Stored { field_id, .. } | SourceChoice::Computed { field_id, .. } => {
                Some(field_id)
            }
        } {
            if let Some(definition) = inventory.fields.iter().find(|item| &item.id == field_id) {
                if !definition.description.is_empty() {
                    ui.weak(&definition.description);
                }
            }
        }
        if matches!(choice, SourceChoice::Computed { .. }) {
            return pending;
        }
        let provided =
            providers.provide_with_camera(snapshot, observation, &request, None, Some(state));
        self.source_error = provided.as_ref().err().cloned();
        match provided {
            Err(_) => {}
            Ok(data) => match data.data {
                Dataset::StoredValues(values) => {
                    for value in &values {
                        crate::ui::inspector::section(ui, "Field sample", true, |ui| {
                            draw_source_identity(ui, &value.source);
                            value_view::draw_read_only(ui, &value.value, 8);
                        });
                    }
                }
                Dataset::CoordinateFrame(_)
                | Dataset::Trajectories(_)
                | Dataset::WorldPoints(_)
                | Dataset::WorldVectors(_)
                | Dataset::WorldScalars(_)
                | Dataset::SpatialGeometry(_) => {
                    ui.weak("This source has no field value to inspect.");
                }
            },
        }
        if let Some(error) = &self.source_error {
            ui.colored_label(
                egui::Color32::LIGHT_RED,
                format!("Source unavailable: {error}"),
            );
        }
        self.apply_feedback.draw(ui, "edit");
        pending
    }

    fn draw_visualization(
        &mut self,
        ui: &mut egui::Ui,
        snapshot: &UniverseSnapshot,
        observation: &mut ObservationContext,
        state: &dyn RuntimeAccess,
        providers: &ProviderRegistry,
    ) {
        let Some(view) = &mut self.view else {
            ui.label("No view configured.");
            return;
        };
        let frame = crate::ui::viewport_canvas::begin(
            ui,
            view,
            crate::ui::viewport_canvas::Interaction::Camera,
            snapshot,
            observation,
            providers,
        );
        let response = &frame.response;
        let painter = &frame.painter;
        let all_scale_layers = if observation.scale.is_all() {
            let mut layers = view.composition.layers.clone();
            if let Some(layer_id) = self.browser_layer {
                if let Some(layer) = layers.iter_mut().find(|layer| layer.id() == layer_id) {
                    match &mut layer.source {
                        ProviderRequest::ComputedVectors { address, .. }
                        | ProviderRequest::ComputedScalars { address, .. } => *address = None,
                        _ => {}
                    }
                }
            }
            Some(layers)
        } else {
            None
        };
        let render_layers = all_scale_layers
            .as_deref()
            .unwrap_or(&view.composition.layers);
        let errors = canvas::draw_layers_with_selection(
            painter,
            response.rect,
            view,
            render_layers,
            snapshot,
            observation,
            state,
            observation.selected_phenomenon,
            observation.selected_realization,
            providers,
        )
        .errors;
        for error in errors {
            ui.colored_label(egui::Color32::LIGHT_RED, error);
        }
        if matches!(self.browser.selected(), Some(SourceChoice::Stored { .. })) {
            painter.text(
                response.rect.center(),
                egui::Align2::CENTER_CENTER,
                "Stored Field value · no spatial representation method",
                egui::FontId::proportional(14.0),
                egui::Color32::LIGHT_GRAY,
            );
        }
        if view.cursor_locked {
            painter.text(
                response.rect.left_bottom() + egui::vec2(12.0, -12.0),
                egui::Align2::LEFT_BOTTOM,
                "FLY · Z or Esc to release · WASD · Space up · Ctrl down · mouse to look",
                egui::FontId::proportional(12.0),
                egui::Color32::WHITE,
            );
        }
        crate::ui::viewport_canvas::finish(&frame, view);
    }
}

fn draw_source_identity(ui: &mut egui::Ui, source: &SourceIdentity) {
    match source {
        SourceIdentity::StoredField { field_id, address } => {
            ui.monospace(format!("{field_id} / {address}"));
        }
        SourceIdentity::ComputedField { field_id, address } => {
            ui.monospace(format!("{field_id} / {address}"));
        }
        other => {
            ui.monospace(format!("{other:?}"));
        }
    }
}
