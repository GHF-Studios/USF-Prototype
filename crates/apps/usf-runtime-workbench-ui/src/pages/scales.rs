//! Scale browsing and the observation's current scale context.
use crate::workspace_layout::WorkspaceLayoutState;
use eframe::egui;
use usf_runtime_workbench_api::{
    FieldEntrySnapshot, FieldSnapshot, InspectableValue, ObservationContext, UniverseSnapshot,
};

#[derive(Default)]
pub struct ScalesPage;

impl ScalesPage {
    pub fn draw(
        &mut self,
        ui: &mut egui::Ui,
        snapshot: &UniverseSnapshot,
        observation: &mut ObservationContext,
        layout: &mut WorkspaceLayoutState,
    ) {
        let panes = layout.allocate(ui.available_rect_before_wrap());
        layout.interact(ui, &panes);
        if let Some(rect) = panes.browse {
            ui.scope_builder(egui::UiBuilder::new().max_rect(rect), |ui| {
                ui.heading("Scales");
                ui.label("Choose the scale used by the shared observation context.");
                egui::ScrollArea::vertical()
                    .id_salt("scale_list")
                    .show(ui, |ui| {
                        if snapshot.scales.is_empty() {
                            ui.weak("This snapshot exposes no scales.");
                        }
                        for scale in &snapshot.scales {
                            if ui
                                .selectable_label(
                                    observation.scale.as_deref() == Some(scale),
                                    scale,
                                )
                                .clicked()
                            {
                                select_scale(observation, scale, snapshot);
                            }
                        }
                    });
            });
        }
        ui.scope_builder(egui::UiBuilder::new().max_rect(panes.view), |ui| {
            ui.set_min_size(panes.view.size());
            ui.horizontal(|ui| {
                ui.menu_button("Workspace panes", |ui| {
                    ui.checkbox(&mut layout.browse_visible, "Browse");
                    ui.checkbox(&mut layout.inspect_visible, "Inspect");
                });
                ui.heading(format!("Scale {}", selected_scale(snapshot, observation)));
            });
            ui.separator();
            let scale = selected_scale(snapshot, observation);
            ui.label(format!("Field values at Scale {scale}"));
            let fields = snapshot.fields.iter().collect::<Vec<_>>();
            if fields.is_empty() {
                ui.weak("No field values are exposed in this snapshot at the selected scale.");
            } else {
                egui::ScrollArea::vertical()
                    .id_salt("scale_values")
                    .show(ui, |ui| {
                        for field in fields {
                            ui.collapsing(format!("{} · {}", field.name, field.value_type), |ui| {
                                ui.weak(&field.representation);
                                let entries = field_entries_at_scale(field, scale);
                                if entries.is_empty() {
                                    ui.weak(field_value_state(entries.len()));
                                }
                                for entry in entries {
                                    ui.horizontal(|ui| {
                                        ui.monospace(&entry.address);
                                        draw_value(ui, &entry.value);
                                    });
                                }
                            });
                        }
                    });
            }
        });
        if let Some(rect) = panes.inspector {
            ui.scope_builder(egui::UiBuilder::new().max_rect(rect), |ui| {
                ui.heading("Scale context");
                ui.separator();
                ui.strong(format!("Scale {}", selected_scale(snapshot, observation)));
                ui.label("This selection updates the observation context used by runtime views and sampling.");
                ui.separator();
                if snapshot.scales.is_empty() {
                    ui.weak("No scale is available to inspect.");
                } else if observation.scale.as_deref().is_none_or(|scale| !snapshot.scales.contains(&scale.to_owned())) {
                    ui.colored_label(egui::Color32::YELLOW, "The selected scale is not present in the current snapshot.");
                } else {
                    ui.label(format!("{} scales exposed", snapshot.scales.len()));
                    ui.label(format!("{} field collections", snapshot.fields.len()));
                }
            });
        }
    }
}

fn selected_scale<'a>(
    snapshot: &'a UniverseSnapshot,
    observation: &'a ObservationContext,
) -> &'a str {
    observation
        .scale
        .as_deref()
        .or_else(|| snapshot.scales.first().map(String::as_str))
        .unwrap_or("none")
}

fn draw_value(ui: &mut egui::Ui, value: &InspectableValue) {
    match value {
        InspectableValue::Scalar(value) => {
            ui.monospace(format!("{value:.9}"));
        }
        InspectableValue::Vector(values) => {
            ui.monospace(format!("{values:?}"));
        }
        InspectableValue::Text(value) => {
            ui.label(value);
        }
        InspectableValue::PhenomenonRef(id) => {
            ui.label(format!("Phenomenon #{}", id.get()));
        }
        InspectableValue::Opaque { type_name, summary } => {
            ui.label(format!("{type_name}: {summary}"));
        }
        InspectableValue::Record { type_name, fields } => {
            ui.strong(type_name);
            for (name, value) in fields {
                ui.horizontal(|ui| {
                    ui.label(format!("{name}:"));
                    draw_value(ui, value);
                });
            }
        }
        InspectableValue::Sequence(values) => {
            for (index, value) in values.iter().enumerate() {
                ui.collapsing(format!("[{index}]"), |ui| draw_value(ui, value));
            }
        }
    }
}

fn select_scale(observation: &mut ObservationContext, scale: &str, snapshot: &UniverseSnapshot) {
    if snapshot.scales.iter().any(|available| available == scale) {
        observation.scale = Some(scale.to_owned());
    }
}

fn field_value_state(entry_count: usize) -> &'static str {
    if entry_count == 0 {
        "No field value is exposed at this scale."
    } else {
        "Field values are exposed in this snapshot."
    }
}

fn field_entries_at_scale<'a>(
    field: &'a FieldSnapshot,
    scale: &str,
) -> Vec<&'a FieldEntrySnapshot> {
    field
        .entries
        .iter()
        .filter(|entry| entry.address == scale)
        .collect()
}
