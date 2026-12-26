use crate::runtime::InspectableValue;
use eframe::egui;

pub(super) fn draw_read_only(ui: &mut egui::Ui, value: &InspectableValue, precision: usize) {
    match value {
        InspectableValue::None => {
            ui.weak("None");
        }
        InspectableValue::Scalar(value) => {
            ui.monospace(format!("{value:.precision$}"));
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
                    draw_read_only(ui, value, precision);
                });
            }
        }
        InspectableValue::Sequence(values) => {
            for (index, value) in values.iter().enumerate() {
                ui.collapsing(format!("[{index}]"), |ui| {
                    draw_read_only(ui, value, precision)
                });
            }
        }
    }
}
