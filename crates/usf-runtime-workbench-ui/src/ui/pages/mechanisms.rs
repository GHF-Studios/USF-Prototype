use crate::runtime::{DefinitionInventory, MechanismStateSnapshot, UniverseSnapshot};
use crate::ui::{
    inspector,
    workspace_layout::{self, WorkspaceLayoutState},
};
use eframe::egui;

#[derive(Clone, Copy, PartialEq, Eq)]
enum MechanismKind {
    Kernel,
    Classifier,
}

#[derive(Default)]
pub struct MechanismsPage {
    selected: Option<(MechanismKind, String)>,
}

impl MechanismsPage {
    pub fn draw(
        &mut self,
        ui: &mut egui::Ui,
        inventory: &DefinitionInventory,
        snapshot: &UniverseSnapshot,
        layout: &mut WorkspaceLayoutState,
    ) {
        let panes = layout.begin(ui);
        if self.selected.is_none() {
            self.selected = inventory
                .kernels
                .first()
                .map(|definition| (MechanismKind::Kernel, definition.id.clone()))
                .or_else(|| {
                    inventory
                        .classifiers
                        .first()
                        .map(|definition| (MechanismKind::Classifier, definition.id.clone()))
                });
        }

        if let Some(rect) = panes.browse {
            workspace_layout::show_pane(ui, rect, |ui| {
                ui.strong("Mechanisms");
                let browser = crate::ui::browser::Browser::new("mechanism_definitions");
                browser.scroll(ui, |ui| {
                    ui.weak("Kernels");
                    for definition in &inventory.kernels {
                        if ui
                            .selectable_label(
                                self.is_selected(MechanismKind::Kernel, &definition.id),
                                &definition.name,
                            )
                            .clicked()
                        {
                            self.selected = Some((MechanismKind::Kernel, definition.id.clone()));
                        }
                    }
                    ui.add_space(6.0);
                    ui.weak("Classifiers");
                    for definition in &inventory.classifiers {
                        if ui
                            .selectable_label(
                                self.is_selected(MechanismKind::Classifier, &definition.id),
                                &definition.name,
                            )
                            .clicked()
                        {
                            self.selected =
                                Some((MechanismKind::Classifier, definition.id.clone()));
                        }
                    }
                });
            });
        }

        workspace_layout::show_pane(ui, panes.view, |ui| {
            ui.set_min_size(panes.view.size());
            if let Some((kind, id)) = &self.selected {
                match kind {
                    MechanismKind::Kernel => {
                        if let Some(definition) =
                            inventory.kernels.iter().find(|item| item.id == *id)
                        {
                            ui.heading(&definition.name);
                            ui.label(&definition.description);
                            ui.add_space(12.0);
                            ui.strong("Inputs");
                            draw_ids(
                                ui,
                                &definition.input_field_ids,
                                &definition.input_phenomenon_type_ids,
                            );
                            ui.strong("Outputs");
                            draw_ids(ui, &definition.output_field_ids, &[]);
                            ui.add_space(12.0);
                            ui.weak("Kernel is authored as Rust behavior. Its current computed Field is observed in Fields.");
                            if retained_state(snapshot, id).is_none() {
                                ui.weak("No retained Kernel state is exposed.");
                            }
                        }
                    }
                    MechanismKind::Classifier => {
                        if let Some(definition) =
                            inventory.classifiers.iter().find(|item| item.id == *id)
                        {
                            ui.heading(&definition.name);
                            ui.label(&definition.description);
                            ui.add_space(12.0);
                            ui.strong("Inputs");
                            draw_ids(
                                ui,
                                &definition.input_field_ids,
                                &definition.input_phenomenon_type_ids,
                            );
                            ui.strong("Result type");
                            ui.monospace(&definition.result_rust_type);
                            ui.add_space(12.0);
                            match retained_state(snapshot, id) {
                                Some(state) => {
                                    ui.strong("Retained classifier state");
                                    crate::ui::value_view::draw_read_only(ui, &state.value, 8);
                                }
                                None => {
                                    ui.weak("This classifier exposes no retained runtime state.");
                                }
                            }
                        }
                    }
                }
            } else {
                ui.weak("No Kernel or Classifier definitions are composed into this Universe.");
            }
        });

        if let Some(rect) = panes.inspector {
            workspace_layout::show_pane(ui, rect, |ui| {
                inspector::show(ui, "mechanism_inspector", |ui| {
                    inspector::section(ui, "Authored Rust unit", true, |ui| match &self.selected {
                        Some((MechanismKind::Kernel, id)) => {
                            if let Some(definition) =
                                inventory.kernels.iter().find(|item| item.id == *id)
                            {
                                ui.monospace(&definition.rust_type);
                            }
                        }
                        Some((MechanismKind::Classifier, id)) => {
                            if let Some(definition) =
                                inventory.classifiers.iter().find(|item| item.id == *id)
                            {
                                ui.monospace(&definition.rust_type);
                            }
                        }
                        None => {
                            ui.weak("Select a mechanism.");
                        }
                    });
                });
            });
        }
    }

    fn is_selected(&self, kind: MechanismKind, id: &str) -> bool {
        self.selected
            .as_ref()
            .is_some_and(|(selected_kind, selected_id)| *selected_kind == kind && selected_id == id)
    }
}

fn draw_ids(ui: &mut egui::Ui, fields: &[String], phenomena: &[String]) {
    if fields.is_empty() && phenomena.is_empty() {
        ui.weak("None");
    }
    for id in fields {
        ui.label(format!("Field · {id}"));
    }
    for id in phenomena {
        ui.label(format!("Phenomenon type · {id}"));
    }
}

fn retained_state<'a>(
    snapshot: &'a UniverseSnapshot,
    definition_id: &str,
) -> Option<&'a MechanismStateSnapshot> {
    snapshot
        .mechanism_states
        .iter()
        .find(|state| state.definition_id == definition_id)
}
