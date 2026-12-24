//! Shared controls for configured world representations, independent of pages.
use super::{ViewInstance, compatible_methods, method, observed_vector_properties};
use crate::runtime_api::{ObservationContext, UniverseSnapshot};
use crate::ui::visualization::providers::{PROVIDERS, ProviderId, ProviderRequest};
use eframe::egui;

/// Keep layer controls in a menu so they cannot consume canvas space.
pub fn draw_layers_menu(
    ui: &mut egui::Ui,
    instances: &mut Vec<ViewInstance>,
    snapshot: &UniverseSnapshot,
    observation: &ObservationContext,
) {
    let visible = instances.iter().filter(|instance| instance.visible).count();
    crate::ui::menu::toolbar(ui, "Layers", crate::ui::menu::ToolbarIcon::Layers, |ui| {
        ui.set_min_width(280.0);
        ui.weak(format!("{visible}/{} visible", instances.len()));
        egui::ScrollArea::vertical()
            .id_salt("representation_layers")
            .max_height((ui.ctx().content_rect().height() - 48.0).max(120.0))
            .show(ui, |ui| {
                draw_controls(ui, instances, snapshot, observation);
            });
    });
}

fn draw_controls(
    ui: &mut egui::Ui,
    instances: &mut Vec<ViewInstance>,
    snapshot: &UniverseSnapshot,
    observation: &ObservationContext,
) {
    let mut remove = None;
    let contents = |ui: &mut egui::Ui| {
        for (index, instance) in instances.iter_mut().enumerate() {
            let row = egui::UiBuilder::new()
                .id_salt(index)
                .max_rect(egui::Rect::from_min_size(
                    ui.next_widget_position(),
                    egui::vec2(ui.available_width(), ui.spacing().interact_size.y),
                ))
                .layout(egui::Layout::left_to_right(egui::Align::Center));
            ui.scope_builder(row, |ui| {
                let label = format!(
                    "{} · {}",
                    view_label(instance.provider.id),
                    method(instance.settings.method()).label
                );
                ui.checkbox(&mut instance.visible, label);
                crate::ui::menu::persistent(ui, "Options", |ui| {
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
                        ProviderId::ComputedVectors | ProviderId::ComputedScalars
                    ) {
                        let field = instance.provider.field_id.get_or_insert_default();
                        ui.label("Computed field");
                        egui::ComboBox::from_id_salt("field")
                            .selected_text(field.as_str())
                            .show_ui(ui, |ui| {
                                for definition in &snapshot.fields {
                                    let matches_value = match instance.provider.id {
                                        ProviderId::ComputedVectors => {
                                            definition.value_type.ends_with("Vec3")
                                        }
                                        ProviderId::ComputedScalars => {
                                            definition.value_type == std::any::type_name::<f64>()
                                        }
                                        _ => false,
                                    };
                                    if matches_value {
                                        ui.selectable_value(
                                            field,
                                            definition.id.clone(),
                                            &definition.name,
                                        );
                                    }
                                }
                            });
                        ui.text_edit_singleline(field);
                        ui.collapsing("Field sampling", |ui| {
                            draw_sampling_layout(ui, &mut instance.field_sampling);
                        });
                    }
                    let vector_properties = observed_vector_properties(snapshot);
                    if matches!(
                        instance.provider.id,
                        ProviderId::PhenomenonPoints | ProviderId::PhenomenonVectors
                    ) {
                        if instance.provider.id == ProviderId::PhenomenonPoints {
                            choose_property(
                                ui,
                                "Point property",
                                &vector_properties,
                                0,
                                &mut instance.provider.property_id,
                                "point_property",
                            );
                        } else {
                            choose_property(
                                ui,
                                "Vector property",
                                &vector_properties,
                                0,
                                &mut instance.provider.position_property_id,
                                "vector_base_property",
                            );
                            choose_property(
                                ui,
                                "Value property",
                                &vector_properties,
                                1,
                                &mut instance.provider.property_id,
                                "vector_value_property",
                            );
                        }
                    }
                    if !matches!(
                        instance.provider.id,
                        ProviderId::CoordinateFrame
                            | ProviderId::Trajectories
                            | ProviderId::PhenomenonPoints
                            | ProviderId::PhenomenonVectors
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
                    ui.label("Values are unitless unless the source declares units.");
                    if ui.button("Remove view").clicked() {
                        remove = Some(index);
                        ui.close();
                    }
                });
            });
        }
        crate::ui::menu::persistent(ui, "Add layer", |ui| {
            for provider in PROVIDERS {
                let Some(method) = compatible_methods(provider.kind).next() else {
                    continue;
                };
                let is_computed = matches!(
                    provider.id,
                    ProviderId::ComputedVectors | ProviderId::ComputedScalars
                );
                let computed_field_id = snapshot
                    .fields
                    .iter()
                    .find(|field| match provider.id {
                        ProviderId::ComputedVectors => field.value_type.ends_with("Vec3"),
                        ProviderId::ComputedScalars => {
                            field.value_type == std::any::type_name::<f64>()
                        }
                        _ => false,
                    })
                    .map(|field| field.id.clone());
                if ui
                    .add_enabled(
                        !is_computed || computed_field_id.is_some(),
                        egui::Button::new(provider.label),
                    )
                    .clicked()
                {
                    let mut request = ProviderRequest::new(provider.id);
                    let vector_properties = observed_vector_properties(snapshot);
                    if provider.id == ProviderId::PhenomenonPoints {
                        request.property_id = vector_properties.first().cloned();
                    } else if provider.id == ProviderId::PhenomenonVectors {
                        request.property_id = vector_properties.get(1).cloned();
                        request.position_property_id = vector_properties.first().cloned();
                    }
                    if is_computed {
                        request.field_id = computed_field_id;
                    }
                    if let Ok(instance) = ViewInstance::new(request, method.id) {
                        instances.push(instance);
                    }
                    ui.close();
                }
            }
        });
    };
    ui.vertical(contents);
    if let Some(index) = remove {
        instances.remove(index);
    }
}

fn draw_sampling_layout(ui: &mut egui::Ui, sampling: &mut super::FieldSamplingLayout) {
    use super::SamplingPlane;
    egui::ComboBox::from_id_salt("field_sampling_plane")
        .selected_text(match sampling.plane {
            SamplingPlane::Volume => "3D volume",
            SamplingPlane::Xy => "XY plane",
            SamplingPlane::Xz => "XZ plane",
            SamplingPlane::Yz => "YZ plane",
        })
        .show_ui(ui, |ui| {
            ui.selectable_value(&mut sampling.plane, SamplingPlane::Volume, "3D volume");
            ui.selectable_value(&mut sampling.plane, SamplingPlane::Xy, "XY plane");
            ui.selectable_value(&mut sampling.plane, SamplingPlane::Xz, "XZ plane");
            ui.selectable_value(&mut sampling.plane, SamplingPlane::Yz, "YZ plane");
        });
    for (axis, label) in ["X", "Y", "Z"].into_iter().enumerate() {
        ui.horizontal(|ui| {
            ui.label(label);
            ui.add(
                crate::ui::numeric_field::WrappedDragValue::new(&mut sampling.half_extent[axis])
                    .speed(0.1)
                    .range(0.0..=1.0e6),
            );
            ui.add(
                crate::ui::numeric_field::WrappedDragValue::new(&mut sampling.counts[axis])
                    .range(1..=15),
            );
        });
    }
    let locations = sampling.locations([0.0; 3]).len();
    ui.weak(format!("{locations} addresses per field render"));
}

fn choose_property(
    ui: &mut egui::Ui,
    label: &str,
    properties: &[String],
    default_index: usize,
    selected: &mut Option<String>,
    id: &str,
) {
    if properties.is_empty() {
        ui.weak(format!("No 3D vector properties are observed for {label}."));
        return;
    }
    let Some(fallback) = properties
        .get(default_index)
        .or_else(|| properties.first())
        .cloned()
    else {
        ui.weak(format!(
            "No observed vector property is available for {label}."
        ));
        return;
    };
    let value = selected.get_or_insert(fallback);
    egui::ComboBox::from_id_salt(id)
        .selected_text(value.as_str())
        .show_ui(ui, |ui| {
            for property in properties {
                ui.selectable_value(value, property.clone(), property);
            }
        });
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
