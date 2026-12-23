//! Semantic values are inspected as authored records; this page assigns no
//! orbital meaning to their fields. Content validates submitted edits.
use crate::runtime_api::{
    DefinitionInventory, InspectableValue, ObservationContext, RuntimeCommand,
    SemanticStateSnapshot, UniverseSnapshot,
};
use crate::{
    ui::canvas_navigation,
    ui::viewport::ViewState,
    ui::visualization::representations::{canvas, controls, default_world_instances},
    ui::workspace_layout::WorkspaceLayoutState,
};
use eframe::egui;
use usf_core::SemanticStateId;

#[derive(Default)]
pub struct SemanticStatePage {
    view: Option<ViewState>,
    selected: Option<SemanticStateId>,
    feedback: Option<(bool, String)>,
}

impl SemanticStatePage {
    pub fn draw(
        &mut self,
        ui: &mut egui::Ui,
        inventory: &DefinitionInventory,
        snapshot: &UniverseSnapshot,
        observation: &mut ObservationContext,
        layout: &mut WorkspaceLayoutState,
    ) -> Option<RuntimeCommand> {
        self.ensure_view(snapshot);
        let panes = layout.allocate(ui.available_rect_before_wrap());
        layout.interact(ui, &panes);
        if let Some(rect) = panes.browse {
            ui.scope_builder(egui::UiBuilder::new().max_rect(rect), |ui| {
                draw_state_list(ui, inventory, snapshot, &mut self.selected);
            });
        }
        ui.scope_builder(egui::UiBuilder::new().max_rect(panes.view), |ui| {
            ui.set_min_size(panes.view.size());
            ui.horizontal(|ui| {
                ui.menu_button("Workspace panes", |ui| {
                    ui.checkbox(&mut layout.browse_visible, "Browse");
                    ui.checkbox(&mut layout.inspect_visible, "Inspect");
                });
                if let Some(view) = &mut self.view {
                    crate::ui::view_controls::draw_menu(ui, view);
                }
                ui.heading("Universe view");
            });
            egui::ScrollArea::vertical()
                .id_salt("semantic_state_universe_view")
                .show(ui, |ui| {
                    ui.label("Content-provided trajectories and spatial representations.");
                    if let Some(view) = &mut self.view {
                        controls::draw(ui, &mut view.instances, snapshot, observation);
                        let (rect, response) = ui.allocate_exact_size(
                            egui::vec2(
                                ui.available_width().max(250.0),
                                ui.available_height().max(300.0),
                            ),
                            egui::Sense::click_and_drag(),
                        );
                        canvas_navigation::handle_canvas(ui, &response, rect, view);
                        let output = canvas::draw_instances(
                            &ui.painter_at(rect),
                            rect,
                            view,
                            snapshot,
                            observation,
                        );
                        for error in output.errors {
                            ui.colored_label(egui::Color32::LIGHT_RED, error);
                        }
                        if response.clicked() {
                            if let Some(pointer) = response.interact_pointer_pos() {
                                if let Some(hit) = output.points.iter().rev().find(|item| {
                                    crate::ui::viewport::project_world(
                                        item.point.position,
                                        view,
                                        rect,
                                    )
                                    .is_some_and(|position| {
                                        position.distance(pointer) <= item.radius_pixels + 4.0
                                    })
                                }) {
                                    observation.selected_phenomenon = hit.point.phenomenon_id;
                                }
                            }
                        }
                    }
                });
        });

        let state = self
            .selected
            .as_ref()
            .and_then(|id| {
                snapshot
                    .semantic_states
                    .iter()
                    .find(|state| &state.id == id)
            })
            .or_else(|| snapshot.semantic_states.first());
        if let Some(rect) = panes.inspector {
            ui.scope_builder(egui::UiBuilder::new().max_rect(rect), |ui| {
                ui.heading("Semantic value");
                ui.separator();
                if let Some(state) = state {
                    self.selected = Some(state.id.clone());
                    let command = draw_state_details(ui, inventory, snapshot, state);
                    if let Some((success, message)) = &self.feedback {
                        ui.colored_label(
                            if *success {
                                egui::Color32::LIGHT_GREEN
                            } else {
                                egui::Color32::LIGHT_RED
                            },
                            message,
                        );
                    }
                    command
                } else {
                    ui.weak("The current observation contains no Semantic State values.");
                    None
                }
            })
            .inner
        } else {
            None
        }
    }

    pub fn record_apply_result(&mut self, result: Result<(), String>) {
        self.feedback = Some(match result {
            Ok(()) => (true, "Semantic state updated by content.".into()),
            Err(error) => (false, format!("Edit rejected: {error}")),
        });
    }

    fn ensure_view(&mut self, snapshot: &UniverseSnapshot) {
        if self.view.is_some() {
            return;
        }
        let mut view = ViewState::default();
        view.instances = default_world_instances(snapshot);
        self.view = Some(view);
    }
}

fn draw_state_list(
    ui: &mut egui::Ui,
    inventory: &DefinitionInventory,
    snapshot: &UniverseSnapshot,
    selected: &mut Option<SemanticStateId>,
) {
    ui.heading("Semantic State");
    ui.label(format!("{} declarations", inventory.semantic_states.len()));
    ui.separator();
    egui::ScrollArea::vertical()
        .id_salt("semantic_state_list")
        .show(ui, |ui| {
            for state in &snapshot.semantic_states {
                let name = inventory
                    .semantic_states
                    .iter()
                    .find(|definition| definition.id == state.definition_id)
                    .map_or(state.definition_id.as_str(), |definition| {
                        definition.name.as_str()
                    });
                if ui
                    .selectable_label(
                        selected.as_ref() == Some(&state.id),
                        format!("{name} · {} subject(s)", state.subject_ids.len()),
                    )
                    .clicked()
                {
                    *selected = Some(state.id.clone());
                }
            }
        });
}

fn draw_state_details(
    ui: &mut egui::Ui,
    inventory: &DefinitionInventory,
    snapshot: &UniverseSnapshot,
    state: &SemanticStateSnapshot,
) -> Option<RuntimeCommand> {
    let definition = inventory
        .semantic_states
        .iter()
        .find(|definition| definition.id == state.definition_id);
    ui.label(definition.map_or(state.definition_id.as_str(), |item| item.name.as_str()));
    if let Some(definition) = definition {
        if !definition.description.is_empty() {
            ui.weak(&definition.description);
        }
        ui.collapsing("Declared properties", |ui| {
            for property in &definition.properties {
                ui.horizontal(|ui| {
                    ui.strong(&property.name);
                    ui.label(&property.rust_type);
                });
                if !property.description.is_empty() {
                    ui.weak(&property.description);
                }
            }
        });
    }
    ui.label(format!("Instance: {:?}", state.id));
    ui.label(format!(
        "Subjects: {}",
        state
            .subject_ids
            .iter()
            .map(|id| snapshot
                .phenomena
                .iter()
                .find(|phenomenon| phenomenon.id == *id)
                .map_or_else(
                    || format!("#{}", id.get()),
                    |phenomenon| phenomenon.name.clone()
                ))
            .collect::<Vec<_>>()
            .join(", ")
    ));
    ui.separator();
    let mut value = state.value.clone();
    let changed = draw_root_value(ui, &mut value, &state.editable_property_ids);
    if changed {
        Some(RuntimeCommand::SetSemanticStateValue {
            semantic_state_id: state.id.clone(),
            subject_ids: state.subject_ids.clone(),
            value,
        })
    } else {
        None
    }
}

fn draw_root_value(
    ui: &mut egui::Ui,
    value: &mut InspectableValue,
    editable_property_ids: &[String],
) -> bool {
    let InspectableValue::Record { type_name, fields } = value else {
        return draw_value(ui, value, false);
    };
    ui.strong(type_name.as_str());
    let mut changed = false;
    for (name, field) in fields {
        ui.horizontal(|ui| {
            ui.label(format!("{name}:"));
            changed |= draw_value(ui, field, editable_property_ids.contains(name));
        });
    }
    changed
}

fn draw_value(ui: &mut egui::Ui, value: &mut InspectableValue, editable: bool) -> bool {
    match value {
        InspectableValue::Scalar(number) if editable => ui
            .add(egui::DragValue::new(number).speed(0.01).max_decimals(8))
            .changed(),
        InspectableValue::Scalar(number) => {
            ui.label(format!("{number:.8}"));
            false
        }
        InspectableValue::Vector(values) => {
            let mut changed = false;
            ui.horizontal_wrapped(|ui| {
                for (index, number) in values.iter_mut().enumerate() {
                    ui.label(["X", "Y", "Z"].get(index).copied().unwrap_or("·"));
                    if editable {
                        changed |= ui
                            .add(egui::DragValue::new(number).speed(0.01).max_decimals(8))
                            .changed();
                    } else {
                        ui.label(format!("{number:.8}"));
                    }
                }
            });
            changed
        }
        InspectableValue::Record { type_name, fields } => {
            ui.strong(type_name.as_str());
            let mut changed = false;
            for (name, field) in fields {
                ui.horizontal(|ui| {
                    ui.label(format!("{name}:"));
                    changed |= draw_value(ui, field, editable);
                });
            }
            changed
        }
        InspectableValue::Sequence(values) => {
            let mut changed = false;
            for (index, item) in values.iter_mut().enumerate() {
                ui.horizontal(|ui| {
                    ui.label(format!("[{index}]"));
                    changed |= draw_value(ui, item, editable);
                });
            }
            changed
        }
        InspectableValue::Text(text) => {
            ui.label(text.as_str());
            false
        }
        InspectableValue::PhenomenonRef(id) => {
            ui.label(format!("Phenomenon #{}", id.get()));
            false
        }
        InspectableValue::Opaque { type_name, summary } => {
            ui.label(format!("{type_name}: {summary}"));
            false
        }
    }
}
