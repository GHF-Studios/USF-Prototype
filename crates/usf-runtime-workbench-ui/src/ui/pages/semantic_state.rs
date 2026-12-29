//! Semantic values are inspected as authored records; this page assigns no
//! orbital meaning to their fields. Content validates submitted edits.
use crate::runtime::{
    DefinitionInventory, InspectableValue, ObservationContext, RuntimeAccess, RuntimeCommand,
    SemanticStateSnapshot, SemanticSubjectParticipant, SemanticSubjectSnapshot, UniverseSnapshot,
};
use crate::{
    ui::canvas_navigation,
    ui::selection::SelectionState,
    ui::viewport::ViewState,
    ui::visualization::{
        providers::ProviderRegistry,
        representations::{canvas, default_world_composition},
    },
    ui::workspace_layout::{self, WorkspaceLayoutState},
};
use eframe::egui::{self, Pos2};
use usf_core::SemanticStateId;

#[derive(Default)]
pub struct SemanticStatePage {
    view: Option<ViewState>,
    selection_initialized: bool,
    pending_choices: Vec<SemanticStateId>,
    choice_position: Option<Pos2>,
    feedback: Option<(bool, String)>,
}

impl SemanticStatePage {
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
    ) -> Option<RuntimeCommand> {
        self.ensure_view(snapshot, providers);
        if !self.selection_initialized {
            if selection.semantic_state().is_none() {
                selection.select_semantic_state(
                    snapshot
                        .semantic_states
                        .first()
                        .map(|state| state.id.clone()),
                );
            }
            self.selection_initialized = true;
        }
        if selection
            .semantic_state()
            .is_some_and(|id| !snapshot.semantic_states.iter().any(|state| &state.id == id))
        {
            selection.select_semantic_state(None);
        }
        let panes = layout.begin(ui);
        if let Some(rect) = panes.browse {
            workspace_layout::show_pane(ui, rect, |ui| {
                draw_state_list(ui, inventory, snapshot, selection);
            });
        }
        workspace_layout::show_pane(ui, panes.view, |ui| {
            ui.set_min_size(panes.view.size());
            let mut view_observation = observation.clone();
            view_observation.selected_phenomenon = None;
            if let Some(view) = &mut self.view {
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
                view_observation.location = observation.location.clone();
                let output = canvas::draw_composition_with_selection(
                    &frame.painter,
                    rect,
                    view,
                    snapshot,
                    observation,
                    state,
                    None,
                    None,
                    providers,
                );
                for error in output.errors {
                    ui.colored_label(egui::Color32::LIGHT_RED, error);
                }
                if response.clicked() {
                    if let Some(pointer) = response.interact_pointer_pos() {
                        if let Some(hit) = output.points.iter().rev().find(|item| {
                            crate::ui::viewport::project_world(item.point.position, view, rect)
                                .is_some_and(|position| {
                                    position.distance(pointer) <= item.radius_pixels + 4.0
                                })
                        }) {
                            self.pending_choices.clear();
                            if let Some(phenomenon_id) = hit.point.phenomenon_id {
                                let matches = snapshot
                                    .semantic_states
                                    .iter()
                                    .filter(|state| {
                                        subject_contains(snapshot, state, phenomenon_id)
                                    })
                                    .map(|state| state.id.clone())
                                    .collect::<Vec<_>>();
                                match matches.as_slice() {
                                    [] => selection.select_semantic_state(None),
                                    [only] => selection.select_semantic_state(Some(only.clone())),
                                    _ => {
                                        selection.select_semantic_state(None);
                                        self.pending_choices = matches;
                                        self.choice_position =
                                            Some(pointer + egui::vec2(12.0, 12.0));
                                    }
                                }
                            } else {
                                selection.select_semantic_state(None);
                            }
                            let selected_target = selection
                                .semantic_state()
                                .cloned()
                                .map(crate::ui::viewport::CameraTarget::SemanticState);
                            view.set_tracking_target(selected_target);
                            view.update_tracking(snapshot, rect.width() / rect.height().max(1.0));
                            observation.location = view.observation_origin().to_vec();
                        }
                    }
                }
                crate::ui::viewport_canvas::finish(&frame, view);
                if !self.pending_choices.is_empty() {
                    draw_semantic_choice_popup(
                        ui,
                        inventory,
                        snapshot,
                        &mut self.pending_choices,
                        &mut self.choice_position,
                        selection,
                    );
                }
            }
        });

        let state = selection.semantic_state().and_then(|id| {
            snapshot
                .semantic_states
                .iter()
                .find(|state| &state.id == id)
        });
        if let Some(rect) = panes.inspector {
            workspace_layout::show_pane(ui, rect, |ui| {
                crate::ui::inspector::show(ui, "semantic_state_inspector", |ui| {
                    if let Some(state) = state {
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
            })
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

    fn ensure_view(&mut self, snapshot: &UniverseSnapshot, providers: &ProviderRegistry) {
        if self.view.is_some() {
            return;
        }
        let mut view = ViewState::default();
        view.composition = default_world_composition(snapshot, providers);
        self.view = Some(view);
    }
}

fn draw_state_list(
    ui: &mut egui::Ui,
    inventory: &DefinitionInventory,
    snapshot: &UniverseSnapshot,
    selected: &mut SelectionState,
) {
    let browser = crate::ui::browser::Browser::new("semantic_state_list");
    ui.label(format!("{} declarations", inventory.semantic_states.len()));
    browser.scroll(ui, |ui| {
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
                    selected.semantic_state() == Some(&state.id),
                    format!("{name} · {}", subject_label(&state.subject)),
                )
                .clicked()
            {
                selected.select_semantic_state(Some(state.id.clone()));
            }
        }
    });
}

fn subject_contains(
    snapshot: &UniverseSnapshot,
    state: &SemanticStateSnapshot,
    id: usf_core::PhenomenonId,
) -> bool {
    match &state.subject {
        SemanticSubjectSnapshot::Phenomenon(subject) => *subject == id,
        SemanticSubjectSnapshot::FieldProcedure { .. } => state
            .realization_id
            .is_some_and(|realization_id| {
                snapshot.phenomena.iter().any(|phenomenon| {
                    phenomenon.id == id && phenomenon.realization_id == Some(realization_id)
                })
            }),
        SemanticSubjectSnapshot::Relationship { participants, .. } => participants
            .iter()
            .any(|participant| matches!(participant, SemanticSubjectParticipant::Phenomenon(found) if *found == id)),
        SemanticSubjectSnapshot::Universe => false,
    }
}

fn subject_label(subject: &SemanticSubjectSnapshot) -> String {
    match subject {
        SemanticSubjectSnapshot::Universe => "Universe".into(),
        SemanticSubjectSnapshot::Phenomenon(id) => format!("Phenomenon #{}", id.get()),
        SemanticSubjectSnapshot::FieldProcedure {
            field_id,
            procedure_id,
        } => format!("Field procedure · {field_id} / {procedure_id}"),
        SemanticSubjectSnapshot::Relationship { kind, participants } => {
            format!("{kind} · {} participants", participants.len())
        }
    }
}

fn phenomenon_subject_label(snapshot: &UniverseSnapshot, id: usf_core::PhenomenonId) -> String {
    snapshot
        .phenomena
        .iter()
        .find(|phenomenon| phenomenon.id == id)
        .map_or_else(
            || format!("Missing Phenomenon #{}", id.get()),
            |phenomenon| format!("{} · #{}", phenomenon.name, id.get()),
        )
}

fn draw_semantic_choice_popup(
    ui: &mut egui::Ui,
    inventory: &DefinitionInventory,
    snapshot: &UniverseSnapshot,
    candidates: &mut Vec<SemanticStateId>,
    position: &mut Option<Pos2>,
    selected: &mut SelectionState,
) {
    let screen = ui.ctx().content_rect();
    let popup_position = position.unwrap_or(screen.center());
    let popup_position = Pos2::new(
        popup_position
            .x
            .min((screen.right() - 280.0).max(screen.left())),
        popup_position
            .y
            .min((screen.bottom() - 220.0).max(screen.top())),
    );
    let mut chosen = None;
    egui::Area::new(ui.make_persistent_id("semantic_subject_picker"))
        .order(egui::Order::Foreground)
        .fixed_pos(popup_position)
        .show(ui.ctx(), |ui| {
            egui::Frame::popup(ui.style()).show(ui, |ui| {
                ui.set_min_width(240.0);
                ui.strong("Choose Semantic State");
                for id in candidates.iter() {
                    if let Some(state) = snapshot
                        .semantic_states
                        .iter()
                        .find(|state| &state.id == id)
                    {
                        let name = inventory
                            .semantic_states
                            .iter()
                            .find(|definition| definition.id == state.definition_id)
                            .map_or(state.definition_id.as_str(), |definition| {
                                definition.name.as_str()
                            });
                        if ui
                            .selectable_label(
                                false,
                                format!("{name} · {}", subject_label(&state.subject)),
                            )
                            .clicked()
                        {
                            chosen = Some(id.clone());
                        }
                    }
                }
                if ui.small_button("Cancel").clicked() {
                    candidates.clear();
                    *position = None;
                }
            });
        });
    if let Some(id) = chosen {
        selected.select_semantic_state(Some(id));
        candidates.clear();
        *position = None;
    }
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
    ui.strong(definition.map_or(state.definition_id.as_str(), |item| item.name.as_str()));
    ui.monospace(format!("Instance · {:?}", state.id));

    if let Some(extent) = state.spatial_extent {
        crate::ui::inspector::section(ui, "Spatial extent", false, |ui| {
            ui.label(format!(
                "Center [{:.3}, {:.3}, {:.3}]",
                extent.center[0], extent.center[1], extent.center[2]
            ));
            ui.label(format!("Radius {:.3}", extent.radius));
        });
    }
    crate::ui::inspector::section(ui, "Subject", true, |ui| match &state.subject {
        SemanticSubjectSnapshot::Universe => {
            ui.label("Universe");
        }
        SemanticSubjectSnapshot::Phenomenon(id) => {
            ui.label(phenomenon_subject_label(snapshot, *id));
        }
        SemanticSubjectSnapshot::FieldProcedure {
            field_id,
            procedure_id,
        } => {
            ui.label(format!("Field · {field_id}"));
            ui.label(format!("Procedure · {procedure_id}"));
        }
        SemanticSubjectSnapshot::Relationship { kind, participants } => {
            ui.weak(kind);
            for participant in participants {
                match participant {
                    SemanticSubjectParticipant::Phenomenon(id) => {
                        ui.label(phenomenon_subject_label(snapshot, *id));
                    }
                    SemanticSubjectParticipant::Field(id) => {
                        let name = snapshot
                            .fields
                            .iter()
                            .find(|field| field.id == *id)
                            .map_or(id.as_str(), |field| field.name.as_str());
                        ui.label(format!("Field · {name}"));
                    }
                }
            }
        }
    });
    if let Some(definition) = definition {
        crate::ui::inspector::section(ui, "Definition", false, |ui| {
            ui.monospace(&definition.rust_type);
            if !definition.description.is_empty() {
                ui.label(&definition.description);
            }
        });
    }
    let declared_properties = definition.map_or(&[][..], |item| item.properties.as_slice());
    let mut value = state.value.clone();
    let mut changed = false;
    crate::ui::inspector::section(ui, "State", true, |ui| {
        changed = draw_root_value(
            ui,
            &mut value,
            &state.editable_property_ids,
            declared_properties,
        );
    });
    if changed {
        Some(RuntimeCommand::SetSemanticStateValue {
            semantic_state_id: state.id.clone(),
            subject: state.subject.clone(),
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
    declared_properties: &[usf_core::definition::DefinitionProperty],
) -> bool {
    let InspectableValue::Record { type_name, fields } = value else {
        return draw_value(ui, value, false);
    };
    ui.weak(type_name.as_str());
    let mut changed = false;
    crate::ui::inspector::properties(ui, "semantic_state_properties", |ui| {
        for (name, field) in fields {
            let editable = editable_property_ids.contains(name);
            let descriptor = declared_properties
                .iter()
                .find(|property| property.name == *name);
            crate::ui::inspector::property(
                ui,
                name.as_str(),
                descriptor.map(|property| property.rust_type.as_str()),
                descriptor.map(|property| property.description.as_str()),
                |ui| {
                    ui.push_id(name.as_str(), |ui| match field {
                        InspectableValue::Record { .. } => {
                            crate::ui::inspector::section(ui, "Details", false, |ui| {
                                changed |= draw_value(ui, field, editable);
                            });
                        }
                        InspectableValue::Sequence(_) => {
                            crate::ui::inspector::section(ui, "List", false, |ui| {
                                changed |= draw_value(ui, field, editable);
                            });
                        }
                        _ => changed |= draw_value(ui, field, editable),
                    });
                },
            );
        }
    });
    changed
}

fn draw_value(ui: &mut egui::Ui, value: &mut InspectableValue, editable: bool) -> bool {
    match value {
        InspectableValue::None => {
            ui.weak("None");
            false
        }
        InspectableValue::Scalar(number) if editable => ui
            .add(
                crate::ui::numeric_field::WrappedDragValue::new(number)
                    .speed(0.01)
                    .max_decimals(8),
            )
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
                            .add(
                                crate::ui::numeric_field::WrappedDragValue::new(number)
                                    .speed(0.01)
                                    .max_decimals(8),
                            )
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
                ui.push_id(name.as_str(), |ui| {
                    crate::ui::inspector::section(ui, name.as_str(), false, |ui| {
                        changed |= draw_value(ui, field, editable);
                    });
                });
            }
            changed
        }
        InspectableValue::Sequence(values) => {
            let mut changed = false;
            for (index, item) in values.iter_mut().enumerate() {
                ui.push_id(index, |ui| {
                    crate::ui::inspector::section(ui, format!("[{index}]"), false, |ui| {
                        changed |= draw_value(ui, item, editable);
                    });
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
