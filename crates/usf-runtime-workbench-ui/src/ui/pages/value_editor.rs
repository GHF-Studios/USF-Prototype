//! Recursive editor for host-inspectable values.
use crate::runtime::{InspectableValue, RuntimeCommand};
use eframe::egui;

#[derive(Default)]
pub struct EditResult {
    pub changed: bool,
    pub commands: Vec<RuntimeCommand>,
}

/// Draw an editable clone of an inspected value. The caller applies the
/// returned host commands; this module never mutates simulation state itself.
pub fn draw(
    ui: &mut egui::Ui,
    value: &mut InspectableValue,
    field_id: &str,
    address: &str,
) -> EditResult {
    let mut result = EditResult::default();
    draw_value(ui, value, field_id, address, &mut Vec::new(), &mut result);
    result
}

fn draw_value(
    ui: &mut egui::Ui,
    value: &mut InspectableValue,
    field_id: &str,
    address: &str,
    path: &mut Vec<usize>,
    result: &mut EditResult,
) {
    match value {
        InspectableValue::None => {
            ui.weak("None");
        }
        InspectableValue::Scalar(number) => {
            result.changed |= ui
                .add(
                    crate::ui::numeric_field::WrappedDragValue::new(number)
                        .speed(0.01)
                        .max_decimals(9),
                )
                .changed();
        }
        InspectableValue::Vector(values) => {
            ui.horizontal_wrapped(|ui| {
                for (index, number) in values.iter_mut().enumerate() {
                    ui.label(format!(
                        "{}",
                        ["X", "Y", "Z"].get(index).copied().unwrap_or("·")
                    ));
                    result.changed |= ui
                        .add(
                            crate::ui::numeric_field::WrappedDragValue::new(number)
                                .speed(0.01)
                                .max_decimals(9),
                        )
                        .changed();
                }
            });
        }
        InspectableValue::Record { type_name, fields } => {
            ui.strong(type_name.as_str());
            for (name, field_value) in fields {
                ui.horizontal(|ui| {
                    ui.label(format!("{name}:"));
                    draw_value(ui, field_value, field_id, address, path, result);
                });
            }
        }
        InspectableValue::Sequence(values) => {
            let mut remove = Vec::new();
            for (index, item) in values.iter_mut().enumerate() {
                ui.push_id(index, |ui| {
                    ui.collapsing(format!("[{index}]"), |ui| {
                        if ui.button("Duplicate item").clicked() {
                            let mut item_path = path.clone();
                            item_path.push(index);
                            result.commands.push(RuntimeCommand::DuplicateSequenceItem {
                                field_id: field_id.to_owned(),
                                address: address.to_owned(),
                                path: item_path,
                            });
                        }
                        if ui.button("Remove item").clicked() {
                            remove.push(index);
                        }
                        path.push(index);
                        draw_value(ui, item, field_id, address, path, result);
                        path.pop();
                    });
                });
            }
            if !remove.is_empty() {
                {
                    let mut index = 0;
                    values.retain(|_| {
                        let keep = !remove.contains(&index);
                        index += 1;
                        keep
                    });
                }
                result.changed = true;
            }
        }
        InspectableValue::Text(text) => {
            ui.label(text.as_str());
        }
        InspectableValue::PhenomenonRef(id) => {
            ui.label(format!("Phenomenon #{}", id.get()));
        }
        InspectableValue::Opaque { type_name, summary } => {
            ui.label(format!("{type_name}: {summary}"));
        }
    }
}
