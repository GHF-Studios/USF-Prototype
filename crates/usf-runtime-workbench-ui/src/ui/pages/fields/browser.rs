//! Field browser selection, stored-value navigation, and contribution commands.

use crate::runtime::{DefinitionInventory, InspectableValue, RuntimeCommand, UniverseSnapshot};
use crate::ui::{
    browser, value_view,
    visualization::{
        FieldSamplingLayout,
        provider_config::{self, ComputedFieldValueKind},
        providers::ProviderRequest,
    },
};
use eframe::egui;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum FieldBrowserSection {
    #[default]
    Fields,
    Contributions,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum SourceChoice {
    Stored {
        field_id: String,
        address: String,
    },
    Computed {
        value_kind: ComputedFieldValueKind,
        field_id: String,
        address: String,
    },
}

impl SourceChoice {
    pub(super) fn request(&self) -> ProviderRequest {
        match self {
            Self::Stored { field_id, address } => ProviderRequest::StoredField {
                field_id: field_id.clone(),
                address: address.clone(),
            },
            Self::Computed {
                value_kind,
                field_id,
                address,
            } => match value_kind {
                ComputedFieldValueKind::Vector3 => ProviderRequest::ComputedVectors {
                    field_id: field_id.clone(),
                    address: Some(address.clone()),
                    sampling: FieldSamplingLayout::default(),
                },
                ComputedFieldValueKind::Scalar | ComputedFieldValueKind::BooleanOccupancy => {
                    ProviderRequest::ComputedScalars {
                        field_id: field_id.clone(),
                        address: Some(address.clone()),
                        sampling: FieldSamplingLayout::default(),
                    }
                }
            },
        }
    }

    pub(super) fn label(&self, snapshot: &UniverseSnapshot) -> String {
        match self {
            Self::Stored { field_id, address } => snapshot
                .fields
                .iter()
                .find(|field| field.id == *field_id)
                .map(|field| format!("{} · {address}", field.name))
                .unwrap_or_else(|| format!("{field_id} · {address}")),
            Self::Computed {
                value_kind,
                field_id,
                address,
            } => {
                let field_name = snapshot
                    .fields
                    .iter()
                    .find(|field| field.id == *field_id)
                    .map(|field| field.name.as_str())
                    .unwrap_or(field_id);
                let representation = match value_kind {
                    ComputedFieldValueKind::Vector3 => "vector Field",
                    ComputedFieldValueKind::Scalar => "scalar Field",
                    ComputedFieldValueKind::BooleanOccupancy => "sampled occupancy",
                };
                format!("{field_name} · scale {address} · {representation}")
            }
        }
    }
}

#[derive(Default)]
pub(super) struct FieldBrowser {
    selected: Option<SourceChoice>,
    browser_section: FieldBrowserSection,
    selection_changed: bool,
}

impl FieldBrowser {
    pub(super) fn selected(&self) -> Option<&SourceChoice> {
        self.selected.as_ref()
    }

    pub(super) fn ensure_selection(
        &mut self,
        inventory: &DefinitionInventory,
        snapshot: &UniverseSnapshot,
    ) -> bool {
        if self
            .selected
            .as_ref()
            .is_some_and(|choice| choice_exists(choice, snapshot))
        {
            return false;
        }
        self.selected = source_choices(inventory, snapshot).into_iter().next();
        true
    }

    fn draw_field_details(
        &mut self,
        ui: &mut egui::Ui,
        inventory: &DefinitionInventory,
        field: &crate::runtime::FieldSnapshot,
    ) {
        ui.label(format!("Scale {} · {}", field.scale, field.representation));
        let definition = inventory.fields.iter().find(|item| item.id == field.id);
        if let Some(definition) = definition.filter(|item| !item.description.is_empty()) {
            ui.add(egui::Label::new(&definition.description).truncate())
                .on_hover_text(&definition.description);
        }
        let computed = definition
            .is_some_and(|item| item.kind == usf_core::definition::FieldDefinitionKind::Computed);
        if field.entries.is_empty() {
            ui.weak(if computed {
                "No sample addresses are included in this observation."
            } else {
                "No stored addresses are available."
            });
        } else if computed {
            ui.weak("Sample addresses");
            for entry in &field.entries {
                ui.horizontal(|ui| {
                    ui.monospace(&entry.address);
                    ui.label(short_value(&entry.value));
                });
            }
        } else {
            for entry in &field.entries {
                let choice = SourceChoice::Stored {
                    field_id: field.id.clone(),
                    address: entry.address.clone(),
                };
                if ui
                    .selectable_label(
                        self.selected.as_ref() == Some(&choice),
                        format!("{} · {}", entry.address, short_value(&entry.value)),
                    )
                    .clicked()
                {
                    self.select(choice);
                }
            }
        }
    }

    pub(super) fn draw(
        &mut self,
        ui: &mut egui::Ui,
        inventory: &DefinitionInventory,
        snapshot: &UniverseSnapshot,
        pending: &mut Vec<RuntimeCommand>,
    ) -> bool {
        self.selection_changed = false;
        let browser = browser::Browser::new("fields_browser");
        ui.horizontal(|ui| {
            ui.selectable_value(
                &mut self.browser_section,
                FieldBrowserSection::Fields,
                "Fields",
            );
            ui.selectable_value(
                &mut self.browser_section,
                FieldBrowserSection::Contributions,
                "Contributions",
            );
        });
        ui.separator();
        let section = self.browser_section;
        browser.scroll(ui, |ui| match section {
            FieldBrowserSection::Fields => {
                ui.weak(format!("{} definitions", inventory.fields.len()));
                let choices = computed_choices(inventory, snapshot);
                if snapshot.fields.is_empty() {
                    ui.label("No Fields are installed at this scale.");
                }
                for field in &snapshot.fields {
                    ui.push_id(("field", field.scale.as_str(), field.id.as_str()), |ui| {
                        let computed = choices.iter().find(|choice| {
                            matches!(
                                choice,
                                SourceChoice::Computed {
                                    field_id,
                                    address,
                                    ..
                                } if field_id == &field.id && address == &field.scale
                            )
                        });
                        if let Some(choice) = computed {
                            let label = format!("{} · {}", field.name, field.value_type);
                            let response =
                                ui.selectable_label(self.selected.as_ref() == Some(choice), label);
                            if response.clicked() {
                                self.select(choice.clone());
                            }
                            response.on_hover_text(format!(
                                "Scale {} · {}",
                                field.scale, field.representation
                            ));
                        }
                        let details_label = if computed.is_some() {
                            "Field details".to_owned()
                        } else {
                            format!("{} · {}", field.name, field.value_type)
                        };
                        ui.collapsing(details_label, |ui| {
                            self.draw_field_details(ui, inventory, field);
                        });
                    });
                }
            }
            FieldBrowserSection::Contributions => {
                ui.strong("Field contributions");
                if snapshot.field_contributions.is_empty() {
                    ui.weak("This runtime exposes no Field procedures.");
                }
                for contribution in &snapshot.field_contributions {
                    let field_name = snapshot
                        .fields
                        .iter()
                        .find(|field| field.id == contribution.field_id)
                        .map_or_else(|| contribution.field_id.clone(), |field| field.name.clone());
                    ui.push_id(
                        (contribution.field_id.as_str(), contribution.scale.as_str()),
                        |ui| {
                            ui.collapsing(field_name, |ui| {
                                if contribution.procedures.is_empty() {
                                    ui.weak("This Field exposes no procedures.");
                                }
                                for procedure in &contribution.procedures {
                                    ui.collapsing(format!("Procedure {}", procedure.id), |ui| {
                                        value_view::draw_read_only(ui, &procedure.value, 4);
                                        if procedure.id != "root-baseline"
                                            && ui.small_button("Remove contribution").clicked()
                                        {
                                            pending.push(RuntimeCommand::RemoveFieldContribution {
                                                field_id: contribution.field_id.clone(),
                                                scale: contribution.scale.clone(),
                                                procedure_id: procedure.id.clone(),
                                            });
                                        }
                                    });
                                }
                            })
                        },
                    );
                }
            }
        });
        std::mem::take(&mut self.selection_changed)
    }

    fn select(&mut self, choice: SourceChoice) {
        if self.selected.as_ref() != Some(&choice) {
            self.selected = Some(choice);
            self.selection_changed = true;
        }
    }
}

fn short_value(value: &InspectableValue) -> String {
    match value {
        InspectableValue::None => "None".into(),
        InspectableValue::Scalar(value) => format!("{value:.3}"),
        InspectableValue::Vector(values) => format!("Vector{}", values.len()),
        InspectableValue::Text(value) => value.clone(),
        InspectableValue::Sequence(values) => format!("{} items", values.len()),
        InspectableValue::Record { type_name, .. } => type_name.clone(),
        InspectableValue::PhenomenonRef(id) => format!("Phenomenon #{}", id.get()),
        InspectableValue::Opaque { type_name, .. } => type_name.clone(),
    }
}

fn source_choices(
    inventory: &DefinitionInventory,
    snapshot: &UniverseSnapshot,
) -> Vec<SourceChoice> {
    computed_choices(inventory, snapshot)
        .into_iter()
        .chain(snapshot.fields.iter().flat_map(|field| {
            field.entries.iter().map(move |entry| SourceChoice::Stored {
                field_id: field.id.clone(),
                address: entry.address.clone(),
            })
        }))
        .collect()
}

fn computed_choices(
    inventory: &DefinitionInventory,
    snapshot: &UniverseSnapshot,
) -> Vec<SourceChoice> {
    inventory
        .fields
        .iter()
        .filter_map(|definition| {
            if definition.kind != usf_core::definition::FieldDefinitionKind::Computed {
                return None;
            }
            let value_kind = provider_config::computed_field_value_kind(&definition.value_type)?;
            Some((definition.id.as_str(), value_kind))
        })
        .flat_map(|(field_id, value_kind)| {
            snapshot
                .fields
                .iter()
                .filter(move |field| field.id == field_id)
                .map(move |field| SourceChoice::Computed {
                    value_kind,
                    field_id: field_id.to_owned(),
                    address: field.scale.clone(),
                })
        })
        .collect()
}

fn choice_exists(choice: &SourceChoice, snapshot: &UniverseSnapshot) -> bool {
    match choice {
        SourceChoice::Stored { field_id, address } => snapshot.fields.iter().any(|field| {
            field.id == *field_id && field.entries.iter().any(|entry| entry.address == *address)
        }),
        SourceChoice::Computed {
            value_kind,
            field_id,
            address,
        } => snapshot.fields.iter().any(|field| {
            field.id == *field_id
                && field.scale == *address
                && provider_config::computed_field_value_kind(&field.value_type)
                    == Some(*value_kind)
        }),
    }
}
