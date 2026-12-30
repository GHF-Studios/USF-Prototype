//! Semantic State detail projection and recursive value editing.

use crate::runtime::{
    DefinitionInventory, InspectableValue, RuntimeCommand, SemanticStateSnapshot,
    SemanticSubjectParticipant, SemanticSubjectSnapshot, UniverseSnapshot,
};
use eframe::egui;

pub(super) fn subject_label(subject: &SemanticSubjectSnapshot) -> String {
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

pub(super) fn phenomenon_subject_label(
    snapshot: &UniverseSnapshot,
    id: usf_core::PhenomenonId,
) -> String {
    snapshot
        .phenomena
        .iter()
        .find(|phenomenon| phenomenon.id == id)
        .map_or_else(
            || format!("Missing Phenomenon #{}", id.get()),
            |phenomenon| format!("{} · #{}", phenomenon.name, id.get()),
        )
}

pub(super) fn draw_state_details(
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
