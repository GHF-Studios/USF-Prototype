//! Interactive Field inspection. Providers choose source
//! data; shared representation methods decide how world-valued data is shown.
use super::value_editor;
use crate::runtime::{
    DefinitionInventory, InspectableValue, ObservationContext, RuntimeAccess, RuntimeCommand,
    UniverseSnapshot,
};
use crate::{
    ui::action_feedback::ActionFeedback,
    ui::canvas_navigation,
    ui::value_view,
    ui::viewport::ViewState,
    ui::visualization::{
        Dataset, FieldSamplingLayout, SourceIdentity,
        providers::{self, ProviderId, ProviderRequest},
        representations::{
            MethodId, VectorLengthMode, VectorSettings, ViewportLayer, ViewportLayerId, canvas,
        },
    },
    ui::{browser, workspace_layout},
};
use eframe::egui;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum FieldBrowserSection {
    #[default]
    Fields,
    Contributions,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum SourceChoice {
    Stored {
        field_id: String,
        address: String,
    },
    Computed {
        provider: ProviderId,
        field_id: String,
        address: String,
    },
}

impl SourceChoice {
    fn request(&self) -> ProviderRequest {
        match self {
            Self::Stored { field_id, address } => ProviderRequest::StoredField {
                field_id: field_id.clone(),
                address: address.clone(),
            },
            Self::Computed {
                provider,
                field_id,
                address,
            } => match provider {
                ProviderId::ComputedVectors => ProviderRequest::ComputedVectors {
                    field_id: field_id.clone(),
                    address: Some(address.clone()),
                    sampling: FieldSamplingLayout::default(),
                },
                ProviderId::ComputedScalars => ProviderRequest::ComputedScalars {
                    field_id: field_id.clone(),
                    address: Some(address.clone()),
                    sampling: FieldSamplingLayout::default(),
                },
                _ => unreachable!("Field source choices only contain computed providers"),
            },
        }
    }

    fn label(&self, snapshot: &UniverseSnapshot) -> String {
        match self {
            Self::Stored { field_id, address } => snapshot
                .fields
                .iter()
                .find(|field| field.id == *field_id)
                .map(|field| format!("{} · {address}", field.name))
                .unwrap_or_else(|| format!("{field_id} · {address}")),
            Self::Computed {
                provider,
                field_id,
                address,
            } => {
                let field_name = snapshot
                    .fields
                    .iter()
                    .find(|field| field.id == *field_id)
                    .map(|field| field.name.as_str())
                    .unwrap_or(field_id);
                let representation = match provider {
                    ProviderId::ComputedVectors => "vector Field",
                    ProviderId::ComputedScalars => "scalar Field",
                    _ => "computed Field",
                };
                format!("{field_name} · scale {address} · {representation}")
            }
        }
    }
}

pub struct FieldsPage {
    selected: Option<SourceChoice>,
    browser_section: FieldBrowserSection,
    view: Option<ViewState>,
    browser_layer: Option<ViewportLayerId>,
    source_error: Option<String>,
    apply_feedback: ActionFeedback,
}

impl Default for FieldsPage {
    fn default() -> Self {
        Self {
            selected: None,
            browser_section: FieldBrowserSection::Fields,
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
    ) -> Vec<RuntimeCommand> {
        let mut pending = Vec::new();
        self.ensure_selection(inventory, snapshot);
        let panes = layout.begin(ui);
        if let Some(rect) = panes.browse {
            workspace_layout::show_pane(ui, rect, |ui| {
                self.draw_navigator(ui, inventory, snapshot, observation, &mut pending);
            });
        }
        workspace_layout::show_pane(ui, panes.view, |ui| {
            ui.set_min_size(panes.view.size());
            self.draw_visualization(ui, snapshot, observation, state);
        });
        if let Some(rect) = panes.inspector {
            workspace_layout::show_pane(ui, rect, |ui| {
                crate::ui::inspector::show(ui, "fields_inspector", |ui| {
                    pending.extend(self.draw_inspector(ui, inventory, snapshot, observation));
                });
            });
        }
        pending
    }

    pub fn record_apply_results(&mut self, results: impl IntoIterator<Item = Result<(), String>>) {
        self.apply_feedback.record(results);
    }

    fn ensure_selection(&mut self, inventory: &DefinitionInventory, snapshot: &UniverseSnapshot) {
        if self
            .selected
            .as_ref()
            .is_some_and(|choice| choice_exists(choice, snapshot))
        {
            return;
        }
        self.selected = source_choices(inventory, snapshot).into_iter().next();
        self.reset_view();
    }

    fn reset_view(&mut self) {
        let selected_source = self.selected.as_ref().and_then(|choice| match choice {
            SourceChoice::Computed { provider, .. } => Some((
                choice.request(),
                match provider {
                    ProviderId::ComputedVectors => MethodId::Vectors,
                    ProviderId::ComputedScalars => MethodId::Scalars,
                    _ => unreachable!("Field source choices only contain computed providers"),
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

    fn draw_field_details(
        &mut self,
        ui: &mut egui::Ui,
        inventory: &DefinitionInventory,
        field: &crate::runtime::FieldSnapshot,
    ) {
        ui.label(format!("Scale {} · {}", field.scale, field.representation));
        let definition = inventory.fields.iter().find(|item| item.id == field.id);
        if let Some(definition) = definition.filter(|item| !item.description.is_empty()) {
            ui.add(egui::Label::new(&definition.description).truncate())
                .on_hover_text(&definition.description);
        }
        let computed = definition
            .is_some_and(|item| item.kind == usf_core::definition::FieldDefinitionKind::Computed);
        if field.entries.is_empty() {
            ui.weak(if computed {
                "No sample addresses are included in this observation."
            } else {
                "No stored addresses are available."
            });
        } else if computed {
            ui.weak("Sample addresses");
            for entry in &field.entries {
                ui.horizontal(|ui| {
                    ui.monospace(&entry.address);
                    ui.label(short_value(&entry.value));
                });
            }
        } else {
            for entry in &field.entries {
                let choice = SourceChoice::Stored {
                    field_id: field.id.clone(),
                    address: entry.address.clone(),
                };
                if ui
                    .selectable_label(
                        self.selected.as_ref() == Some(&choice),
                        format!("{} · {}", entry.address, short_value(&entry.value)),
                    )
                    .clicked()
                {
                    self.select(choice);
                }
            }
        }
    }

    fn draw_navigator(
        &mut self,
        ui: &mut egui::Ui,
        inventory: &DefinitionInventory,
        snapshot: &UniverseSnapshot,
        observation: &ObservationContext,
        pending: &mut Vec<RuntimeCommand>,
    ) {
        let browser = browser::Browser::new("fields_browser");
        ui.horizontal(|ui| {
            ui.selectable_value(
                &mut self.browser_section,
                FieldBrowserSection::Fields,
                "Fields",
            );
            ui.selectable_value(
                &mut self.browser_section,
                FieldBrowserSection::Contributions,
                "Contributions",
            );
        });
        ui.separator();
        let section = self.browser_section;
        browser.scroll(ui, |ui| match section {
            FieldBrowserSection::Fields => {
                ui.weak(format!("{} definitions", inventory.fields.len()));
                let choices = computed_choices(inventory, snapshot);
                if snapshot.fields.is_empty() {
                    ui.label("No Fields are installed at this scale.");
                }
                for field in &snapshot.fields {
                    ui.push_id(("field", field.id.as_str()), |ui| {
                        let computed = choices.iter().find(|choice| {
                            matches!(choice, SourceChoice::Computed { field_id, .. } if field_id == &field.id)
                        });
                        if let Some(choice) = computed {
                            let label = format!("{} · {}", field.name, field.value_type);
                            let response = ui.selectable_label(self.selected.as_ref() == Some(choice), label);
                            if response.clicked() {
                                self.select(choice.clone());
                            }
                            response.on_hover_text(format!("Scale {} · {}", field.scale, field.representation));
                        }
                        let details_label = if computed.is_some() {
                            "Field details".to_owned()
                        } else {
                            format!("{} · {}", field.name, field.value_type)
                        };
                        ui.collapsing(details_label, |ui| {
                            self.draw_field_details(ui, inventory, field);
                        });
                    });
                }
            }
            FieldBrowserSection::Contributions => {
                ui.strong("Field contributions");
                if snapshot.field_contributions.is_empty() {
                    ui.weak("This runtime has not exposed Field–Phenomenon contribution.");
                }
                for contribution in &snapshot.field_contributions {
                    let field_name = snapshot
                        .fields
                        .iter()
                        .find(|field| field.id == contribution.field_id)
                        .map_or_else(|| contribution.field_id.clone(), |field| field.name.clone());
                    ui.collapsing(field_name, |ui| {
                        if contribution.source_phenomenon_ids.is_empty() {
                            ui.weak("No Phenomena currently contribute.");
                        }
                        for id in &contribution.source_phenomenon_ids {
                            let name = snapshot
                                .phenomena
                                .iter()
                                .find(|phenomenon| phenomenon.id == *id)
                                .map_or_else(
                                    || format!("Phenomenon #{}", id.get()),
                                    |item| format!("{} · #{}", item.name, id.get()),
                                );
                            ui.horizontal(|ui| {
                                ui.label(name);
                                if contribution.editable_source_phenomenon_type_ids.is_empty() {
                                    ui.weak("Fixed");
                                } else if ui.small_button("Remove contribution").clicked() {
                                    pending.push(RuntimeCommand::SetFieldContribution {
                                        field_id: contribution.field_id.clone(),
                                        source_phenomenon_id: *id,
                                        included: false,
                                    });
                                }
                            });
                        }
                        ui.collapsing("Current procedure data", |ui| {
                            if contribution.procedures.is_empty() {
                                ui.weak("This Field representation exposes no procedures.");
                            }
                            for (index, procedure) in contribution.procedures.iter().enumerate() {
                                ui.collapsing(format!("Procedure {}", index + 1), |ui| {
                                    value_view::draw_read_only(ui, procedure, 4);
                                });
                            }
                        });
                        if contribution.editable_source_phenomenon_type_ids.is_empty() {
                            return;
                        }
                        if let Some(id) = observation.selected_phenomenon {
                            let selected = snapshot
                                .phenomena
                                .iter()
                                .find(|phenomenon| phenomenon.id == id);
                            let compatible = selected
                                .and_then(|phenomenon| phenomenon.type_id.as_ref())
                                .is_some_and(|type_id| {
                                    contribution
                                        .editable_source_phenomenon_type_ids
                                        .contains(type_id)
                                });
                            if compatible && !contribution.source_phenomenon_ids.contains(&id) {
                                if ui
                                    .button("Add contribution from selected Phenomenon")
                                    .clicked()
                                {
                                    pending.push(RuntimeCommand::SetFieldContribution {
                                        field_id: contribution.field_id.clone(),
                                        source_phenomenon_id: id,
                                        included: true,
                                    });
                                }
                            } else if compatible {
                                ui.weak("Selected Phenomenon is already a member.");
                            } else {
                                ui.weak("Select a compatible Phenomenon to edit contribution.");
                            }
                        } else {
                            ui.weak("Select a Phenomenon to change contributions.");
                        }
                    });
                }
            }
        });
    }

    fn select(&mut self, choice: SourceChoice) {
        if self.selected.as_ref() != Some(&choice) {
            self.selected = Some(choice);
            self.source_error = None;
            self.apply_feedback.clear();
            self.reset_view();
        }
    }

    fn draw_inspector(
        &mut self,
        ui: &mut egui::Ui,
        inventory: &DefinitionInventory,
        snapshot: &UniverseSnapshot,
        observation: &ObservationContext,
    ) -> Vec<RuntimeCommand> {
        let mut pending = Vec::new();
        let Some(choice) = self.selected.clone() else {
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
            ui.label(
                "This procedural Field is sampled directly by its active viewport representation.",
            );
            return pending;
        }
        let provided = providers::provide(snapshot, observation, &request);
        self.source_error = provided.as_ref().err().cloned();
        match provided {
            Err(_) => {}
            Ok(data) => match data.data {
                Dataset::StoredValues(values) => {
                    if let Some(value) = values.first() {
                        crate::ui::inspector::section(ui, "Stored value", true, |ui| {
                            draw_source_identity(ui, &value.source);
                            let mut edited = value.value.clone();
                            let SourceIdentity::StoredField { field_id, address } = &value.source
                            else {
                                return;
                            };
                            let result = value_editor::draw(ui, &mut edited, field_id, address);
                            if let Some(command) = result.commands.into_iter().next() {
                                pending.push(command);
                            } else if result.changed {
                                pending.push(RuntimeCommand::SetFieldValue {
                                    field_id: field_id.clone(),
                                    address: address.clone(),
                                    value: edited,
                                });
                            }
                        });
                    }
                }
                Dataset::CoordinateFrame(_)
                | Dataset::Trajectories(_)
                | Dataset::WorldPoints(_)
                | Dataset::WorldVectors(_)
                | Dataset::WorldScalars(_) => {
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
    ) {
        let Some(view) = &mut self.view else {
            ui.label("No view configured.");
            return;
        };
        let frame = crate::ui::viewport_canvas::begin(
            ui,
            view,
            crate::ui::viewport_canvas::Interaction::Camera,
        );
        view.update_tracking(snapshot, frame.rect.width() / frame.rect.height().max(1.0));
        let response = &frame.response;
        let painter = &frame.painter;
        observation.location = view.observation_origin().to_vec();
        let errors =
            draw_field_composition(painter, response.rect, view, snapshot, observation, state);
        for error in errors {
            ui.colored_label(egui::Color32::LIGHT_RED, error);
        }
        if matches!(self.selected, Some(SourceChoice::Stored { .. })) {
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

fn short_value(value: &InspectableValue) -> String {
    match value {
        InspectableValue::None => "None".into(),
        InspectableValue::Scalar(value) => format!("{value:.3}"),
        InspectableValue::Vector(values) => format!("Vector{}", values.len()),
        InspectableValue::Text(value) => value.clone(),
        InspectableValue::Sequence(values) => format!("{} items", values.len()),
        InspectableValue::Record { type_name, .. } => type_name.clone(),
        InspectableValue::PhenomenonRef(id) => format!("Phenomenon #{}", id.get()),
        InspectableValue::Opaque { type_name, .. } => type_name.clone(),
    }
}

fn source_choices(
    inventory: &DefinitionInventory,
    snapshot: &UniverseSnapshot,
) -> Vec<SourceChoice> {
    computed_choices(inventory, snapshot)
        .into_iter()
        .chain(snapshot.fields.iter().flat_map(|field| {
            field.entries.iter().map(move |entry| SourceChoice::Stored {
                field_id: field.id.clone(),
                address: entry.address.clone(),
            })
        }))
        .collect()
}

fn computed_choices(
    inventory: &DefinitionInventory,
    snapshot: &UniverseSnapshot,
) -> Vec<SourceChoice> {
    inventory
        .fields
        .iter()
        .filter_map(|definition| {
            if definition.kind != usf_core::definition::FieldDefinitionKind::Computed {
                return None;
            }
            let provider = if definition.value_type == std::any::type_name::<f64>() {
                ProviderId::ComputedScalars
            } else if definition.value_type.ends_with("Vec3") {
                ProviderId::ComputedVectors
            } else {
                return None;
            };
            snapshot
                .fields
                .iter()
                .find(|field| field.id == definition.id)
                .map(|field| SourceChoice::Computed {
                    provider,
                    field_id: definition.id.clone(),
                    address: field.scale.clone(),
                })
        })
        .collect()
}

fn draw_field_composition(
    painter: &egui::Painter,
    rect: egui::Rect,
    view: &ViewState,
    snapshot: &UniverseSnapshot,
    observation: &ObservationContext,
    state: &dyn RuntimeAccess,
) -> Vec<String> {
    canvas::draw_composition(painter, rect, view, snapshot, observation, state).errors
}

fn choice_exists(choice: &SourceChoice, snapshot: &UniverseSnapshot) -> bool {
    match choice {
        SourceChoice::Stored { field_id, address } => snapshot.fields.iter().any(|field| {
            field.id == *field_id && field.entries.iter().any(|entry| entry.address == *address)
        }),
        SourceChoice::Computed {
            field_id, address, ..
        } => snapshot
            .fields
            .iter()
            .any(|field| field.id == *field_id && field.scale == *address),
    }
}
