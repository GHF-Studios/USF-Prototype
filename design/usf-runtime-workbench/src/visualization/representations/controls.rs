//! Shared controls for configured world representations, independent of pages.
use super::{
    canvas::is_canvas_method, compatible_methods, MethodSettings, VectorLengthMode, ViewInstance,
};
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
                let label = PROVIDERS
                    .iter()
                    .find(|provider| provider.id == instance.provider.id)
                    .map_or("View", |provider| provider.label);
                ui.checkbox(&mut instance.visible, label);
                ui.menu_button("Options", |ui| {
                    let mut method = instance.settings.method();
                    egui::ComboBox::from_id_salt("method")
                        .selected_text(format!("{method:?}"))
                        .show_ui(ui, |ui| {
                            for compatible in compatible_methods(instance.provider.id.kind())
                                .filter(|method| is_canvas_method(method.id))
                            {
                                ui.selectable_value(&mut method, compatible.id, compatible.label);
                            }
                        });
                    if method != instance.settings.method() {
                        instance.settings = method.default_settings();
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
                    match &mut instance.settings {
                        MethodSettings::Grid(settings) => {
                            ui.checkbox(&mut settings.axes, "Axes and labels");
                            ui.add(
                                egui::Slider::new(&mut settings.opacity, 0.0..=1.0).text("Opacity"),
                            );
                        }
                        MethodSettings::Points(settings) => {
                            ui.checkbox(&mut settings.labels, "Labels");
                            ui.add(
                                egui::Slider::new(&mut settings.radius_pixels, 2.0..=24.0)
                                    .text("Radius (pixels)"),
                            );
                        }
                        MethodSettings::Vectors(settings) => {
                            ui.selectable_value(
                                &mut settings.length_mode,
                                VectorLengthMode::Magnitude,
                                "Magnitude-scaled length",
                            );
                            ui.selectable_value(
                                &mut settings.length_mode,
                                VectorLengthMode::DirectionOnly,
                                "Direction only",
                            );
                            match settings.length_mode {
                                VectorLengthMode::Magnitude => {
                                    number(ui, "World units per data unit", &mut settings.scale);
                                }
                                VectorLengthMode::DirectionOnly => {
                                    number(
                                        ui,
                                        "Direction world length",
                                        &mut settings.direction_world_length,
                                    );
                                }
                            }
                            number(ui, "Maximum world length", &mut settings.max_world_length);
                        }
                        MethodSettings::Scalars(settings) => {
                            ui.add(
                                egui::Slider::new(&mut settings.radius_pixels, 2.0..=24.0)
                                    .text("Radius (pixels)"),
                            );
                            ui.label("Color range (source values)");
                            ui.add(egui::DragValue::new(&mut settings.range[0]).speed(0.01));
                            ui.add(egui::DragValue::new(&mut settings.range[1]).speed(0.01));
                        }
                        MethodSettings::Paths(settings) => {
                            ui.checkbox(&mut settings.history, "History");
                            ui.checkbox(&mut settings.prediction, "Prediction");
                            ui.checkbox(&mut settings.geometry, "Orbit geometry");
                            ui.add(
                                egui::Slider::new(&mut settings.width_pixels, 0.5..=6.0)
                                    .text("Width (pixels)"),
                            );
                        }
                        _ => {
                            ui.label("Choose a spatial method for this canvas.");
                        }
                    }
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
                let Some(method) =
                    compatible_methods(provider.kind).find(|method| is_canvas_method(method.id))
                else {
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

fn number(ui: &mut egui::Ui, label: &str, value: &mut f64) {
    ui.horizontal(|ui| {
        ui.label(label);
        ui.add(egui::DragValue::new(value).speed(0.01).range(0.0..=1.0e12));
    });
}
