//! Interactive field and computed-sample inspection. Providers choose source
//! data; shared representation methods decide how world-valued data is shown.
use super::value_editor;
use crate::runtime_api::{
    DefinitionInventory, InspectableValue, ObservationContext, RuntimeCommand, UniverseSnapshot,
};
use crate::{
    ui::canvas_navigation,
    ui::viewport::{ViewMode, ViewState},
    ui::visualization::{
        Dataset, SourceIdentity,
        providers::{self, ProviderId, ProviderRequest},
        representations::{MethodId, ViewInstance, canvas, controls},
    },
};
use eframe::egui;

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
        probe_id: Option<u64>,
    },
}

impl SourceChoice {
    fn request(&self) -> ProviderRequest {
        match self {
            Self::Stored { field_id, address } => ProviderRequest::stored(field_id, address),
            Self::Computed {
                provider,
                field_id,
                address,
                ..
            } => ProviderRequest::computed(*provider, field_id, address),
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
                probe_id,
            } => {
                let field_name = snapshot
                    .computed_field_samples
                    .iter()
                    .find(|sample| sample.field_id == *field_id)
                    .map(|sample| sample.field_name.as_str())
                    .unwrap_or(field_id);
                let representation = match provider {
                    ProviderId::ComputedVectors => "vector samples",
                    ProviderId::ComputedScalars => "scalar samples",
                    ProviderId::ComputedMagnitude => "vector magnitude",
                    _ => "computed samples",
                };
                format!(
                    "{field_name} · {address} · probe {} · {representation}",
                    probe_id.map_or_else(|| "center".to_owned(), |id| id.to_string())
                )
            }
        }
    }
}

#[derive(Default)]
pub struct FieldsPage {
    selected: Option<SourceChoice>,
    view: Option<ViewState>,
    show_all_probes: bool,
    source_error: Option<String>,
    apply_feedback: Option<(bool, String)>,
}

impl FieldsPage {
    pub fn needs_probe_lattice(&self) -> bool {
        if !self.show_all_probes {
            return false;
        }
        let Some(SourceChoice::Computed {
            provider,
            field_id,
            address,
            ..
        }) = &self.selected
        else {
            return false;
        };
        self.view.as_ref().is_some_and(|view| {
            view.instances.iter().any(|instance| {
                instance.visible
                    && instance.provider.id == *provider
                    && instance.provider.field_id.as_deref() == Some(field_id.as_str())
                    && instance.provider.address.as_deref() == Some(address.as_str())
            })
        })
    }

    pub fn draw(
        &mut self,
        ui: &mut egui::Ui,
        inventory: &DefinitionInventory,
        snapshot: &UniverseSnapshot,
        observation: &ObservationContext,
        layout: &mut crate::ui::workspace_layout::WorkspaceLayoutState,
    ) -> Vec<RuntimeCommand> {
        let mut pending = Vec::new();
        self.ensure_selection(snapshot);
        let panes = layout.allocate(ui.available_rect_before_wrap());
        layout.interact(ui, &panes);
        if let Some(rect) = panes.browse {
            ui.scope_builder(egui::UiBuilder::new().max_rect(rect), |ui| {
                self.draw_navigator(ui, inventory, snapshot, observation, &mut pending);
            });
        }
        ui.scope_builder(egui::UiBuilder::new().max_rect(panes.view), |ui| {
            ui.set_min_size(panes.view.size());
            ui.horizontal(|ui| {
                ui.menu_button("Workspace panes", |ui| {
                    ui.checkbox(&mut layout.browse_visible, "Browse");
                    ui.checkbox(&mut layout.inspect_visible, "Inspect");
                });
                ui.menu_button("Sampling", |ui| {
                    if matches!(self.selected, Some(SourceChoice::Computed { .. })) {
                        ui.checkbox(&mut self.show_all_probes, "Show all probes at this address");
                    } else {
                        ui.weak("Select a computed source to configure probes.");
                    }
                    if let Some(view) = &mut self.view {
                        draw_view_configuration(ui, view);
                    }
                });
            });
            egui::ScrollArea::vertical()
                .id_salt("fields_view_controls")
                .show(ui, |ui| {
                    self.draw_visualization(ui, snapshot, observation);
                });
        });
        if let Some(rect) = panes.inspector {
            ui.scope_builder(egui::UiBuilder::new().max_rect(rect), |ui| {
                ui.heading("Field inspector");
                ui.separator();
                egui::ScrollArea::vertical()
                    .id_salt("fields_inspector")
                    .show(ui, |ui| {
                        pending.extend(self.draw_inspector(ui, inventory, snapshot, observation));
                    });
            });
        }
        pending
    }

    pub fn record_apply_results(&mut self, results: impl IntoIterator<Item = Result<(), String>>) {
        let messages: Vec<_> = results
            .into_iter()
            .map(|result| match result {
                Ok(()) => "Edit applied".to_owned(),
                Err(error) => format!("Edit rejected: {error}"),
            })
            .collect();
        if messages.is_empty() {
            return;
        }
        let failed = messages
            .iter()
            .any(|message| message.starts_with("Edit rejected:"));
        self.apply_feedback = Some((!failed, messages.join(" · ")));
    }

    fn observe_source_result(&mut self, error: Option<String>) {
        self.source_error = error;
    }

    fn ensure_selection(&mut self, snapshot: &UniverseSnapshot) {
        if self
            .selected
            .as_ref()
            .is_some_and(|choice| choice_exists(choice, snapshot))
        {
            return;
        }
        self.selected = source_choices(snapshot).into_iter().next();
        self.reset_view();
    }

    fn reset_view(&mut self) {
        let mut view = ViewState::default();
        view.mode = ViewMode::Xy;
        view.instances.clear();
        if let Some(SourceChoice::Computed {
            provider,
            field_id,
            address,
            ..
        }) = &self.selected
        {
            let method = match provider {
                ProviderId::ComputedVectors => MethodId::Vectors,
                ProviderId::ComputedScalars | ProviderId::ComputedMagnitude => MethodId::Scalars,
                _ => return self.assign_empty_view(view),
            };
            if let Ok(instance) = ViewInstance::new(
                ProviderRequest::computed(*provider, field_id, address),
                method,
            ) {
                view.instances.push(instance);
            }
        }
        self.view = Some(view);
    }

    fn assign_empty_view(&mut self, view: ViewState) {
        self.view = Some(view);
    }

    fn draw_navigator(
        &mut self,
        ui: &mut egui::Ui,
        inventory: &DefinitionInventory,
        snapshot: &UniverseSnapshot,
        observation: &ObservationContext,
        pending: &mut Vec<RuntimeCommand>,
    ) {
        ui.heading("Sources");
        ui.weak(format!("{} Field definitions", inventory.fields.len()));
        egui::ScrollArea::vertical()
            .id_salt("fields_source_list")
            .show(ui, |ui| {
                ui.strong("Field representations");
                let physical_fields = snapshot.fields.iter();
                if !physical_fields.clone().next().is_some() {
                    ui.label("No Field representations exposed at this scale.");
                }
                for field in physical_fields {
                    ui.collapsing(format!("{} · {}", field.name, field.value_type), |ui| {
                        ui.label(format!("Scale {} · {}", field.scale, field.representation));
                        ui.monospace(field.id.as_str());
                        if let Some(definition) =
                            inventory.fields.iter().find(|item| item.id == field.id)
                        {
                            if !definition.description.is_empty() {
                                ui.weak(&definition.description);
                            }
                        }
                        if field.entries.is_empty() {
                            ui.weak("This representation has no enumerable address/value entries; sample it through the computed field view.");
                        }
                        for entry in &field.entries {
                            let choice = SourceChoice::Stored {
                                field_id: field.id.clone(),
                                address: entry.address.clone(),
                            };
                            if ui
                                .selectable_label(
                                    self.selected.as_ref() == Some(&choice),
                                    format!("{}  ·  {}", entry.address, short_value(&entry.value)),
                                )
                                .clicked()
                            {
                                self.select(choice);
                            }
                        }
                    });
                }
                ui.separator();
                ui.strong("Logical Field membership");
                if snapshot.field_phenomenon_memberships.is_empty() {
                    ui.weak("This runtime has not exposed a Field–Phenomenon membership relation.");
                }
                for membership in &snapshot.field_phenomenon_memberships {
                    let field_name = snapshot
                        .fields
                        .iter()
                        .find(|field| field.id == membership.field_id)
                        .map_or_else(|| membership.field_id.clone(), |field| field.name.clone());
                    ui.collapsing(format!("{field_name} · {}", membership.field_id), |ui| {
                        if membership.phenomenon_ids.is_empty() {
                            ui.weak("No Phenomena currently contribute.");
                        }
                        for id in &membership.phenomenon_ids {
                            let name = snapshot
                                .phenomena
                                .iter()
                                .find(|phenomenon| phenomenon.id == *id)
                                .map_or_else(|| format!("Phenomenon #{}", id.get()), |item| {
                                    format!("{} · #{}", item.name, id.get())
                                });
                            ui.horizontal(|ui| {
                                ui.label(name);
                                if membership.editable_phenomenon_type_ids.is_empty() {
                                    ui.weak("Fixed");
                                } else if ui.small_button("Remove").clicked() {
                                    pending.push(RuntimeCommand::SetFieldContributor {
                                        field_id: membership.field_id.clone(),
                                        phenomenon_id: *id,
                                        contributes: false,
                                    });
                                }
                            });
                        }
                        if membership.editable_phenomenon_type_ids.is_empty() {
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
                                    membership.editable_phenomenon_type_ids.contains(type_id)
                                });
                            if compatible {
                                let contributes = membership.phenomenon_ids.contains(&id);
                                if contributes {
                                    ui.weak("The selected Phenomenon is already a member.");
                                } else if ui.button("Add selected Phenomenon").clicked() {
                                    pending.push(RuntimeCommand::SetFieldContributor {
                                        field_id: membership.field_id.clone(),
                                        phenomenon_id: id,
                                        contributes: true,
                                    });
                                }
                            } else {
                                ui.weak("Select a compatible Phenomenon to edit membership.");
                            }
                        } else {
                            ui.weak("Select a Phenomenon to add or remove it as a contributor.");
                        }
                    });
                }
                ui.separator();
                ui.strong("Computed fields");
                if snapshot.computed_field_samples.is_empty() {
                    ui.weak("No computed samples in this observation.");
                }
                for choice in computed_choices(snapshot) {
                    let label = choice.label(snapshot);
                    if ui
                        .selectable_label(self.selected.as_ref() == Some(&choice), label)
                        .clicked()
                    {
                        self.select(choice);
                    }
                }
            });
        ui.separator();
        ui.weak("Orbital semantics are inspected in Semantic State; they are not physical fields.");
    }

    fn select(&mut self, choice: SourceChoice) {
        if self.selected.as_ref() != Some(&choice) {
            self.selected = Some(choice);
            self.source_error = None;
            self.apply_feedback = None;
            self.show_all_probes = false;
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
            ui.label("Choose a field or computed sample from the navigator.");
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
        let source_snapshot = snapshot_for_choice(snapshot, &choice, false);
        let provided = providers::provide(&source_snapshot, observation, &request);
        self.observe_source_result(provided.as_ref().err().cloned());
        match provided {
            Err(_) => {}
            Ok(data) => {
                ui.monospace(format!("Provider: {:?}", request.id));
                match data.data {
                    Dataset::StoredValues(values) => {
                        if let Some(value) = values.first() {
                            draw_source_identity(ui, &value.source);
                            ui.horizontal(|ui| {
                                ui.label("Address");
                                ui.monospace(match &value.source {
                                    SourceIdentity::StoredField { address, .. } => address,
                                    _ => "—",
                                });
                            });
                            ui.separator();
                            ui.horizontal(|ui| {
                                ui.strong("Value");
                                ui.weak("live state · editable");
                            });
                            let mut edited = value.value.clone();
                            let SourceIdentity::StoredField { field_id, address } = &value.source
                            else {
                                return pending;
                            };
                            let result = value_editor::draw(ui, &mut edited, field_id, address);
                            if let Some(command) = result.commands.into_iter().next() {
                                // A Core sequence mutation is the only command sent
                                // this frame; it cannot be overwritten by this clone.
                                pending.push(command);
                            } else if result.changed {
                                pending.push(RuntimeCommand::SetFieldValue {
                                    field_id: field_id.clone(),
                                    address: address.clone(),
                                    value: edited,
                                });
                            }
                        }
                    }
                    Dataset::WorldVectors(samples) => {
                        ui.label("Computed vector samples · read-only");
                        draw_computed_samples(
                            ui,
                            samples.iter().map(|sample| {
                                (
                                    sample.source.clone(),
                                    sample.position,
                                    sample
                                        .value
                                        .as_ref()
                                        .map(|value| format!("{value:?}"))
                                        .map_err(|error| error.clone()),
                                )
                            }),
                        );
                    }
                    Dataset::WorldScalars(samples) => {
                        ui.label("Computed scalar samples · read-only");
                        draw_computed_samples(
                            ui,
                            samples.iter().map(|sample| {
                                (
                                    sample.source.clone(),
                                    sample.position,
                                    sample
                                        .value
                                        .as_ref()
                                        .map(|value| format!("{value:.9}"))
                                        .map_err(|error| error.clone()),
                                )
                            }),
                        );
                    }
                    Dataset::CoordinateFrame(_)
                    | Dataset::Trajectories(_)
                    | Dataset::OrbitalSemantics(_)
                    | Dataset::WorldPoints(_) => {
                        ui.label("This provider does not expose a stored or computed field value.");
                    }
                }
            }
        }
        if let Some(error) = &self.source_error {
            ui.colored_label(
                egui::Color32::LIGHT_RED,
                format!("Source unavailable: {error}"),
            );
        }
        if let Some((success, message)) = &self.apply_feedback {
            let color = if *success {
                egui::Color32::LIGHT_GREEN
            } else {
                egui::Color32::LIGHT_RED
            };
            ui.colored_label(color, message);
        }
        pending
    }

    fn draw_visualization(
        &mut self,
        ui: &mut egui::Ui,
        snapshot: &UniverseSnapshot,
        observation: &ObservationContext,
    ) {
        let Some(view) = &mut self.view else {
            ui.label("No view configured.");
            return;
        };
        ui.label("Spatial methods use source coordinates and the shared world canvas.");
        controls::draw(ui, &mut view.instances, snapshot, observation);
        let (response, painter) = ui.allocate_painter(
            egui::vec2(
                ui.available_width().max(280.0),
                ui.available_height().max(250.0),
            ),
            egui::Sense::click_and_drag(),
        );
        canvas_navigation::handle_canvas(ui, &response, response.rect, view);
        painter.rect_filled(response.rect, 5.0, egui::Color32::from_rgb(18, 24, 33));
        let errors = draw_field_instances(
            &painter,
            response.rect,
            view,
            snapshot,
            observation,
            self.selected.as_ref(),
            self.show_all_probes,
        );
        for error in errors {
            ui.colored_label(egui::Color32::LIGHT_RED, error);
        }
        if view.instances.is_empty() {
            ui.centered_and_justified(|ui| {
                ui.label("This stored field has no spatial representation method.")
            });
        }
    }
}

fn draw_source_identity(ui: &mut egui::Ui, source: &SourceIdentity) {
    match source {
        SourceIdentity::StoredField { field_id, address } => {
            ui.monospace(format!("{field_id} / {address}"));
        }
        SourceIdentity::ComputedSample {
            field_id,
            source_field_id,
            address,
            probe_id,
        } => {
            ui.monospace(format!(
                "{field_id} ← {} / {address} / probe {probe_id:?}",
                source_field_id.as_deref().unwrap_or("Phenomena")
            ));
        }
        other => {
            ui.monospace(format!("{other:?}"));
        }
    }
}

fn draw_computed_samples<'a>(
    ui: &mut egui::Ui,
    samples: impl Iterator<Item = (SourceIdentity, [f64; 3], Result<String, String>)> + 'a,
) {
    // The inspector owns scrolling; rows preserve provider/probe order.
    for (source, position, value) in samples {
        ui.group(|ui| {
            draw_source_identity(ui, &source);
            ui.label(format!(
                "World position: [{:.3}, {:.3}, {:.3}]",
                position[0], position[1], position[2]
            ));
            match value {
                Ok(value) => {
                    ui.monospace(value);
                }
                Err(error) => {
                    ui.colored_label(egui::Color32::LIGHT_RED, format!("Sample failed: {error}"));
                }
            }
        });
    }
}

fn short_value(value: &InspectableValue) -> String {
    match value {
        InspectableValue::Scalar(value) => format!("{value:.3}"),
        InspectableValue::Vector(values) => format!("Vector{}", values.len()),
        InspectableValue::Text(value) => value.clone(),
        InspectableValue::Sequence(values) => format!("{} items", values.len()),
        InspectableValue::Record { type_name, .. } => type_name.clone(),
        InspectableValue::PhenomenonRef(id) => format!("Phenomenon #{}", id.get()),
        InspectableValue::Opaque { type_name, .. } => type_name.clone(),
    }
}

fn source_choices(snapshot: &UniverseSnapshot) -> Vec<SourceChoice> {
    snapshot
        .fields
        .iter()
        .flat_map(|field| {
            field.entries.iter().map(move |entry| SourceChoice::Stored {
                field_id: field.id.clone(),
                address: entry.address.clone(),
            })
        })
        .chain(computed_choices(snapshot))
        .collect()
}

fn computed_choices(snapshot: &UniverseSnapshot) -> Vec<SourceChoice> {
    let mut choices = Vec::new();
    for sample in &snapshot.computed_field_samples {
        let provider = match sample.result.as_ref().ok() {
            Some(InspectableValue::Vector(values)) if values.len() == 3 => {
                ProviderId::ComputedVectors
            }
            Some(InspectableValue::Scalar(_)) => ProviderId::ComputedScalars,
            // Errors remain inspectable even when the sample no longer carries
            // enough type information to select a more precise method.
            None => ProviderId::ComputedScalars,
            _ => continue,
        };
        let choice = SourceChoice::Computed {
            provider,
            field_id: sample.field_id.clone(),
            address: sample.address.clone(),
            probe_id: sample.probe_id,
        };
        if !choices.contains(&choice) {
            choices.push(choice);
        }
        if provider == ProviderId::ComputedVectors {
            let magnitude = SourceChoice::Computed {
                provider: ProviderId::ComputedMagnitude,
                field_id: sample.field_id.clone(),
                address: sample.address.clone(),
                probe_id: sample.probe_id,
            };
            if !choices.contains(&magnitude) {
                choices.push(magnitude);
            }
        }
    }
    choices
}

fn snapshot_for_choice(
    snapshot: &UniverseSnapshot,
    choice: &SourceChoice,
    show_all_probes: bool,
) -> UniverseSnapshot {
    let mut scoped = snapshot.clone();
    if let SourceChoice::Computed {
        field_id,
        address,
        probe_id,
        ..
    } = choice
    {
        scoped.computed_field_samples.retain(|sample| {
            sample.field_id == *field_id
                && sample.address == *address
                && (show_all_probes || sample.probe_id == *probe_id)
        });
    }
    scoped
}

fn snapshot_for_instance(
    snapshot: &UniverseSnapshot,
    request: &ProviderRequest,
    observation: &ObservationContext,
    selected: Option<&SourceChoice>,
    show_all_probes: bool,
) -> UniverseSnapshot {
    let Some(SourceChoice::Computed {
        field_id, address, ..
    }) = selected
    else {
        return snapshot.clone();
    };
    let is_computed_provider = matches!(
        request.id,
        ProviderId::ComputedVectors | ProviderId::ComputedScalars | ProviderId::ComputedMagnitude
    );
    let request_address = request
        .address
        .as_deref()
        .or(observation.scale.as_deref())
        .unwrap_or("0");
    if is_computed_provider
        && request.field_id.as_deref() == Some(field_id.as_str())
        && request_address == address
    {
        snapshot_for_choice(
            snapshot,
            selected.expect("matched selected source"),
            show_all_probes,
        )
    } else {
        snapshot.clone()
    }
}

fn draw_field_instances(
    painter: &egui::Painter,
    rect: egui::Rect,
    view: &ViewState,
    snapshot: &UniverseSnapshot,
    observation: &ObservationContext,
    selected: Option<&SourceChoice>,
    show_all_probes: bool,
) -> Vec<String> {
    let mut errors = Vec::new();
    for instance in &view.instances {
        let scoped = snapshot_for_instance(
            snapshot,
            &instance.provider,
            observation,
            selected,
            show_all_probes,
        );
        let mut single_instance = view.clone();
        single_instance.instances = vec![instance.clone()];
        let output = canvas::draw_instances(painter, rect, &single_instance, &scoped, observation);
        errors.extend(output.errors);
    }
    errors
}

fn draw_view_configuration(ui: &mut egui::Ui, view: &mut ViewState) {
    ui.horizontal_wrapped(|ui| {
        ui.label("Plane");
        egui::ComboBox::from_id_salt("fields_view_mode")
            .selected_text(match view.mode {
                ViewMode::Xy => "X / Y",
                ViewMode::Xz => "X / Z",
                ViewMode::Yz => "Y / Z",
                ViewMode::Perspective => "3D perspective",
            })
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut view.mode, ViewMode::Xy, "X / Y");
                ui.selectable_value(&mut view.mode, ViewMode::Xz, "X / Z");
                ui.selectable_value(&mut view.mode, ViewMode::Yz, "Y / Z");
                ui.selectable_value(&mut view.mode, ViewMode::Perspective, "3D perspective");
            });
        if view.mode == ViewMode::Perspective {
            ui.add(
                egui::DragValue::new(&mut view.yaw)
                    .speed(0.02)
                    .prefix("Yaw "),
            );
            ui.add(
                egui::DragValue::new(&mut view.pitch)
                    .speed(0.02)
                    .prefix("Pitch "),
            );
            ui.add(
                egui::DragValue::new(&mut view.distance)
                    .speed(0.1)
                    .range(0.1..=1.0e6)
                    .prefix("Distance "),
            );
        } else {
            ui.add(
                egui::DragValue::new(&mut view.range)
                    .speed(0.1)
                    .range(0.01..=1.0e6)
                    .prefix("Range "),
            );
        }
    });
}

fn choice_exists(choice: &SourceChoice, snapshot: &UniverseSnapshot) -> bool {
    match choice {
        SourceChoice::Stored { field_id, address } => snapshot.fields.iter().any(|field| {
            field.id == *field_id && field.entries.iter().any(|entry| entry.address == *address)
        }),
        SourceChoice::Computed {
            field_id,
            address,
            probe_id,
            ..
        } => snapshot.computed_field_samples.iter().any(|sample| {
            sample.field_id == *field_id
                && sample.address == *address
                && sample.probe_id == *probe_id
        }),
    }
}
