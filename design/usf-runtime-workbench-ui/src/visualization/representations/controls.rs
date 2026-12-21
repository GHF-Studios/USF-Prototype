//! Shared controls for configured world representations, independent of pages.
use super::{compatible_methods, method, ViewInstance};
use crate::visualization::providers::{ProviderId, ProviderRequest, PROVIDERS};
use eframe::egui;
use usf_runtime_api::{ObservationContext, UniverseSnapshot};

pub fn draw(
    ui: &mut egui::Ui,
    instances: &mut Vec<ViewInstance>,
    snapshot: &UniverseSnapshot,
    observation: &ObservationContext,
) {
    draw_controls(ui, instances, snapshot, observation, false);
}

/// Universe keeps layer controls in a menu so they cannot consume its canvas height.
pub fn draw_layers_menu(
    ui: &mut egui::Ui,
    instances: &mut Vec<ViewInstance>,
    snapshot: &UniverseSnapshot,
    observation: &ObservationContext,
) {
    let visible = instances.iter().filter(|instance| instance.visible).count();
    ui.menu_button(
        format!("Layers · {visible}/{} visible", instances.len()),
        |ui| {
            ui.set_min_width(280.0);
            draw_controls(ui, instances, snapshot, observation, true);
        },
    );
}

fn draw_controls(
    ui: &mut egui::Ui,
    instances: &mut Vec<ViewInstance>,
    snapshot: &UniverseSnapshot,
    observation: &ObservationContext,
    vertical: bool,
) {
    let mut remove = None;
    let contents = |ui: &mut egui::Ui| {
        for (index, instance) in instances.iter_mut().enumerate() {
            let mut row = egui::UiBuilder::new().id_salt(index);
            if vertical {
                row = row
                    .max_rect(egui::Rect::from_min_size(
                        ui.next_widget_position(),
                        egui::vec2(ui.available_width(), ui.spacing().interact_size.y),
                    ))
                    .layout(egui::Layout::left_to_right(egui::Align::Center));
            }
            ui.scope_builder(row, |ui| {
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
    };
    if vertical {
        ui.vertical(contents);
    } else {
        ui.horizontal_wrapped(contents);
    }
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
    fn universe_startup_layers_menu_keeps_every_layer_and_options_reachable() {
        let context = egui::Context::default();
        let session = crate::session::WorkbenchSession::new(usf_poc::gravity_poc(), 42);
        let snapshot = session.observe();
        let mut instances = crate::viewport::ViewState::default().instances;
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(400.0, 320.0));
        let pointer = egui::pos2(40.0, 18.0);
        let mut frame = None;
        for events in [
            vec![],
            vec![
                egui::Event::PointerMoved(pointer),
                egui::Event::PointerButton {
                    pos: pointer,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
            vec![egui::Event::PointerButton {
                pos: pointer,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::NONE,
            }],
            vec![],
        ] {
            let mut output = context.run_ui(
                egui::RawInput {
                    screen_rect: Some(screen),
                    events,
                    ..Default::default()
                },
                |ui| {
                    egui::CentralPanel::default().show(ui, |ui| {
                        draw_layers_menu(ui, &mut instances, &snapshot, session.context())
                    });
                },
            );
            output.textures_delta.clear();
            frame = Some(output);
        }
        let frame = frame.unwrap();
        let visible_text: Vec<_> = frame
            .shapes
            .iter()
            .filter_map(|clipped| {
                if let egui::Shape::Text(text) = &clipped.shape {
                    let bounds = egui::Rect::from_min_size(text.pos, text.galley.size());
                    if screen.contains_rect(bounds) && clipped.clip_rect.contains_rect(bounds) {
                        return Some(text.galley.text().to_owned());
                    }
                }
                None
            })
            .collect();
        for instance in &instances {
            assert!(
                visible_text
                    .iter()
                    .any(|text| text == view_label(instance.provider.id)),
                "layer not reachable: {:?}; visible text: {:?}",
                instance.provider.id,
                visible_text
            );
        }
        assert_eq!(
            visible_text
                .iter()
                .filter(|text| text.as_str() == "Options")
                .count(),
            6
        );
        assert!(visible_text.iter().any(|text| text == "Add provider"));

        let vector_label = frame
            .shapes
            .iter()
            .find_map(|clipped| match &clipped.shape {
                egui::Shape::Text(text) if text.galley.text() == "Computed vector samples" => {
                    Some(text.pos + text.galley.size() * 0.5)
                }
                _ => None,
            })
            .expect("vector layer checkbox is visible");
        for pressed in [true, false] {
            let mut output = context.run_ui(
                egui::RawInput {
                    screen_rect: Some(screen),
                    events: vec![
                        egui::Event::PointerMoved(vector_label),
                        egui::Event::PointerButton {
                            pos: vector_label,
                            button: egui::PointerButton::Primary,
                            pressed,
                            modifiers: egui::Modifiers::NONE,
                        },
                    ],
                    ..Default::default()
                },
                |ui| {
                    egui::CentralPanel::default().show(ui, |ui| {
                        draw_layers_menu(ui, &mut instances, &snapshot, session.context())
                    });
                },
            );
            output.textures_delta.clear();
        }
        assert!(
            !instances
                .iter()
                .find(|instance| instance.provider.id == ProviderId::ComputedVectors)
                .unwrap()
                .visible,
            "vector checkbox must change the rendered layer state"
        );
        assert!(
            instances
                .iter()
                .find(|instance| instance.provider.id == ProviderId::CoordinateFrame)
                .unwrap()
                .visible,
            "vector toggle must leave the grid enabled"
        );
    }

    #[test]
    fn coordinate_frame_layer_is_named_grid() {
        assert_eq!(view_label(ProviderId::CoordinateFrame), "Grid");
    }
}
