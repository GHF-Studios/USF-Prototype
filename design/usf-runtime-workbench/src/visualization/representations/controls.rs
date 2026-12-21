//! Shared controls for configured world representations, independent of pages.
use super::{compatible_methods, method, ViewInstance};
use crate::visualization::providers::{ProviderId, ProviderRequest, PROVIDERS};
use eframe::egui;
use usf::runtime::{ObservationContext, UniverseSnapshot};

pub fn draw(
    ui: &mut egui::Ui,
    instances: &mut Vec<ViewInstance>,
    snapshot: &UniverseSnapshot,
    observation: &ObservationContext,
) {
    let mut remove = None;
    ui.horizontal_wrapped(|ui| {
        for (index, instance) in instances.iter_mut().enumerate() {
            ui.push_id(index, |ui| {
                let label = view_label(instance.provider.id);
                ui.checkbox(&mut instance.visible, label);
                ui.menu_button("Options", |ui| {
                    let mut selected_method = instance.settings.method();
                    egui::ComboBox::from_id_salt("method")
                        .selected_text(method(selected_method).label)
                        .show_ui(ui, |ui| {
                            for compatible in compatible_methods(instance.provider.id.kind()) {
                                ui.selectable_value(
                                    &mut selected_method,
                                    compatible.id,
                                    compatible.label,
                                );
                            }
                        });
                    if selected_method != instance.settings.method() {
                        instance.settings = selected_method.default_settings();
                    }
                    if matches!(
                        instance.provider.id,
                        ProviderId::ComputedVectors
                            | ProviderId::ComputedScalars
                            | ProviderId::ComputedMagnitude
                    ) {
                        let field = instance.provider.field_id.get_or_insert_default();
                        ui.label("Computed field");
                        egui::ComboBox::from_id_salt("field")
                            .selected_text(field.as_str())
                            .show_ui(ui, |ui| {
                                let mut seen = std::collections::BTreeSet::new();
                                for sample in &snapshot.computed_field_samples {
                                    if seen.insert(&sample.field_id) {
                                        ui.selectable_value(
                                            field,
                                            sample.field_id.clone(),
                                            &sample.field_name,
                                        );
                                    }
                                }
                            });
                        ui.text_edit_singleline(field);
                    }
                    if !matches!(
                        instance.provider.id,
                        ProviderId::CoordinateFrame | ProviderId::Trajectories
                    ) {
                        let mut explicit = instance.provider.address.is_some();
                        if ui.checkbox(&mut explicit, "Explicit address").changed() {
                            instance.provider.address = explicit
                                .then(|| observation.scale.clone().unwrap_or_else(|| "0".into()));
                        }
                        if let Some(address) = &mut instance.provider.address {
                            ui.text_edit_singleline(address);
                        }
                    }
                    ui.separator();
                    let descriptor = method(instance.settings.method());
                    (descriptor.show_settings)(ui, &mut instance.settings);
                    ui.label("POC values are unitless unless the source declares units.");
                    if ui.button("Remove view").clicked() {
                        remove = Some(index);
                        ui.close();
                    }
                });
            });
        }
        ui.menu_button("Add provider", |ui| {
            for provider in PROVIDERS {
                let Some(method) = compatible_methods(provider.kind).next() else {
                    continue;
                };
                if ui.button(provider.label).clicked() {
                    let mut request = ProviderRequest::new(provider.id);
                    if matches!(
                        provider.id,
                        ProviderId::ComputedVectors
                            | ProviderId::ComputedScalars
                            | ProviderId::ComputedMagnitude
                    ) {
                        request.field_id = snapshot
                            .computed_field_samples
                            .first()
                            .map(|sample| sample.field_id.clone());
                    }
                    if let Ok(instance) = ViewInstance::new(request, method.id) {
                        instances.push(instance);
                    }
                    ui.close();
                }
            }
        });
    });
    if let Some(index) = remove {
        instances.remove(index);
    }
}

pub fn view_label(provider: ProviderId) -> &'static str {
    if provider == ProviderId::CoordinateFrame {
        "Grid"
    } else {
        PROVIDERS
            .iter()
            .find(|item| item.id == provider)
            .map_or("View", |item| item.label)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn coordinate_frame_layer_is_named_grid() {
        assert_eq!(view_label(ProviderId::CoordinateFrame), "Grid");
    }
}
