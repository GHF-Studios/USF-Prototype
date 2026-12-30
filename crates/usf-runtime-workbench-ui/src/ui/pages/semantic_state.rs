//! Semantic values are inspected as authored records; this page assigns no
//! orbital meaning to their fields. Content validates submitted edits.
use crate::runtime::{
    DefinitionInventory, ObservationContext, RuntimeAccess, RuntimeCommand, SemanticStateSnapshot,
    SemanticSubjectParticipant, SemanticSubjectSnapshot, UniverseSnapshot,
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

mod inspector;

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
                        if let Some(hit) = crate::ui::viewport_canvas::hit_test_last_drawn_point(
                            &output.points,
                            pointer,
                            view,
                            rect,
                        ) {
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
                        let command = inspector::draw_state_details(ui, inventory, snapshot, state);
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
                    format!("{name} · {}", inspector::subject_label(&state.subject)),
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
                                format!("{name} · {}", inspector::subject_label(&state.subject)),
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
