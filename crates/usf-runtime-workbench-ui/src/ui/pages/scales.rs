//! Scale browsing and the observation's current scale context.
use crate::runtime::{FieldEntrySnapshot, FieldSnapshot, ObservationContext, UniverseSnapshot};
use crate::ui::workspace_layout::{self, WorkspaceLayoutState};
use eframe::egui;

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
        let panes = layout.begin(ui);
        if let Some(rect) = panes.browse {
            workspace_layout::show_pane(ui, rect, |ui| {
                let browser = crate::ui::browser::Browser::new("scale_list");
                browser.scroll(ui, |ui| {
                    if ui
                        .selectable_label(observation.scale.as_deref() == Some("all"), "All scales")
                        .clicked()
                    {
                        observation.scale = Some("all".to_owned());
                    }
                    if snapshot.scales.is_empty() {
                        ui.weak("This snapshot exposes no scales.");
                    }
                    for scale in &snapshot.scales {
                        if ui
                            .selectable_label(observation.scale.as_deref() == Some(scale), scale)
                            .clicked()
                        {
                            select_scale(observation, scale, snapshot);
                        }
                    }
                });
            });
        }
        workspace_layout::show_pane(ui, panes.view, |ui| {
            ui.set_min_size(panes.view.size());
            egui::CollapsingHeader::new("Scale domains")
                .default_open(true)
                .show(ui, |ui| {
                    egui::Grid::new("scale_domain_overview")
                        .striped(true)
                        .num_columns(5)
                        .show(ui, |ui| {
                            ui.strong("Scale");
                            ui.strong("Parent");
                            ui.strong("Space");
                            ui.strong("Local time");
                            ui.strong("Rate now");
                            ui.end_row();
                            for context in &snapshot.scale_contexts {
                                let selected =
                                    context.scale == selected_scale(snapshot, observation);
                                if ui.selectable_label(selected, &context.scale).clicked() {
                                    select_scale(observation, &context.scale, snapshot);
                                }
                                ui.label(context.parent_scale.as_deref().unwrap_or("root"));
                                ui.label(&context.spatial_unit);
                                ui.label(format!("{:.6}", context.local_epoch));
                                ui.label(format!(
                                    "{:.4}× · {} / {}",
                                    context.local_time_rate / context.clock_unit_scale,
                                    context.time_unit,
                                    context.canonical_time_unit,
                                ));
                                ui.end_row();
                            }
                        });
                });
            let scale = selected_scale(snapshot, observation);
            ui.separator();
            ui.heading(if scale == "all" {
                "All scales".to_owned()
            } else {
                format!("Scale {scale}")
            });
            if scale != "all" {
                if let Some(context) = scale_context(snapshot, scale) {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(format!("Frame: {}", context.coordinate_frame));
                        ui.separator();
                        ui.label(format!(
                            "1 {} = {:.6e} {}",
                            context.spatial_unit,
                            context.canonical_length_per_local_unit,
                            context.canonical_spatial_unit,
                        ));
                        ui.separator();
                        ui.label(format!(
                            "Base clock rate: {:.4}×",
                            context.semantic_time_rate
                        ));
                    });
                }
            }
            let fields = snapshot
                .fields
                .iter()
                .filter(|field| scale == "all" || field.scale == scale)
                .collect::<Vec<_>>();
            if fields.is_empty() {
                ui.weak("No field values are exposed in this snapshot at the selected scale.");
            } else {
                egui::ScrollArea::vertical()
                    .id_salt("scale_values")
                    .max_height(ui.available_height())
                    .show(ui, |ui| {
                        for field in fields {
                            let title = if scale == "all" {
                                format!("S{} · {} · {}", field.scale, field.name, field.value_type)
                            } else {
                                format!("{} · {}", field.name, field.value_type)
                            };
                            ui.collapsing(title, |ui| {
                                ui.weak(&field.representation);
                                let entries = field_entries_at_scale(field, scale);
                                if entries.is_empty() {
                                    ui.weak(field_value_state(entries.len()));
                                }
                                for entry in entries {
                                    ui.horizontal(|ui| {
                                        ui.monospace(&entry.address);
                                        crate::ui::value_view::draw_read_only(ui, &entry.value, 9);
                                    });
                                }
                            });
                        }
                    });
            }
        });
        if let Some(rect) = panes.inspector {
            workspace_layout::show_pane(ui, rect, |ui| {
                crate::ui::inspector::show(ui, "scale_inspector", |ui| {
                    ui.strong(format!("Scale {}", selected_scale(snapshot, observation)));
                    if snapshot.scales.is_empty() {
                        ui.weak("No scale is available.");
                    } else if observation
                        .scale
                        .as_deref()
                        .is_none_or(|scale| !snapshot.scales.contains(&scale.to_owned()))
                    {
                        ui.colored_label(
                            egui::Color32::YELLOW,
                            "The selected scale is not present in the current snapshot.",
                        );
                    } else {
                        crate::ui::inspector::section(
                            ui,
                            format!("Universe · {} scales", snapshot.scales.len()),
                            false,
                            |ui| {
                                ui.label(format!("{} Field collections", snapshot.fields.len()));
                            },
                        );
                    }
                });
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

fn select_scale(observation: &mut ObservationContext, scale: &str, snapshot: &UniverseSnapshot) {
    if snapshot.scales.iter().any(|available| available == scale) {
        observation.scale = Some(scale.to_owned());
    }
}

fn scale_context<'a>(
    snapshot: &'a UniverseSnapshot,
    scale: &str,
) -> Option<&'a crate::runtime::ScaleObservationContext> {
    snapshot
        .scale_contexts
        .iter()
        .find(|context| context.scale == scale)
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
    if scale == "all" || field.scale == scale {
        field.entries.iter().collect()
    } else {
        Vec::new()
    }
}
