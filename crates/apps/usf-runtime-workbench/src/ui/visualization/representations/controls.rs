//! The Layers menu edits viewport composition; providers and methods own
//! their respective source and rendering controls.
use super::{compatible_methods, method, ViewportComposition, ViewportLayer, ViewportLayerId};
use crate::runtime_api::{ObservationContext, UniverseSnapshot};
use crate::ui::visualization::{
    provider_config,
    providers::{ProviderId, PROVIDERS},
};
use eframe::egui;

pub fn draw_layers_menu(
    ui: &mut egui::Ui,
    composition: &mut ViewportComposition,
    snapshot: &UniverseSnapshot,
    observation: &ObservationContext,
) {
    let visible = composition
        .layers
        .iter()
        .filter(|layer| layer.visible)
        .count();
    crate::ui::menu::toolbar(ui, "Layers", crate::ui::menu::ToolbarIcon::Layers, |ui| {
        ui.set_min_width(300.0);
        ui.horizontal(|ui| {
            ui.weak(format!("{visible}/{} visible", composition.layers.len()));
            if ui.button("Show all").clicked() {
                composition
                    .layers
                    .iter_mut()
                    .for_each(|layer| layer.visible = true);
            }
            if ui.button("Hide all").clicked() {
                composition
                    .layers
                    .iter_mut()
                    .for_each(|layer| layer.visible = false);
            }
        });
        ui.weak("Later layers draw over earlier layers.");
        egui::ScrollArea::vertical()
            .id_salt("viewport_composition")
            .max_height((ui.ctx().content_rect().height() - 88.0).max(120.0))
            .show(ui, |ui| {
                draw_layers(ui, composition, snapshot, observation);
            });
    });
}

fn draw_layers(
    ui: &mut egui::Ui,
    composition: &mut ViewportComposition,
    snapshot: &UniverseSnapshot,
    observation: &ObservationContext,
) {
    let mut remove = None;
    let mut move_item = None;
    let count = composition.layers.len();
    for (index, layer) in composition.layers.iter_mut().enumerate() {
        ui.push_id(layer.id(), |ui| {
            ui.horizontal(|ui| {
                let label = format!(
                    "{} · {}",
                    view_label(layer),
                    method(layer.representation.method()).label
                );
                ui.checkbox(&mut layer.visible, label);
                crate::ui::menu::persistent(ui, "Options", |ui| {
                    draw_layer_options(
                        ui,
                        layer,
                        index,
                        count,
                        snapshot,
                        observation,
                        &mut remove,
                        &mut move_item,
                    );
                });
            });
        });
    }
    if let Some(id) = remove {
        composition.remove_layer(id);
    } else if let Some((id, offset)) = move_item {
        composition.move_layer(id, offset);
    }
    draw_add_menu(ui, composition, snapshot);
}

fn draw_layer_options(
    ui: &mut egui::Ui,
    layer: &mut ViewportLayer,
    index: usize,
    count: usize,
    snapshot: &UniverseSnapshot,
    observation: &ObservationContext,
    remove: &mut Option<ViewportLayerId>,
    move_item: &mut Option<(ViewportLayerId, isize)>,
) {
    let mut selected_method = layer.representation.method();
    egui::ComboBox::from_id_salt("representation")
        .selected_text(method(selected_method).label)
        .show_ui(ui, |ui| {
            for compatible in compatible_methods(layer.source.kind()) {
                ui.selectable_value(&mut selected_method, compatible.id, compatible.label);
            }
        });
    if selected_method != layer.representation.method() {
        layer.representation = selected_method.default_settings();
    }

    ui.separator();
    ui.label("Source");
    provider_config::draw_source_controls(ui, &mut layer.source, snapshot, observation);
    ui.separator();
    let descriptor = method(layer.representation.method());
    (descriptor.show_settings)(ui, &mut layer.representation);
    ui.label("Values are unitless unless the source declares units.");
    ui.separator();
    ui.horizontal(|ui| {
        if ui
            .add_enabled(index > 0, egui::Button::new("Move up"))
            .clicked()
        {
            *move_item = Some((layer.id(), -1));
            ui.close();
        }
        if ui
            .add_enabled(index + 1 < count, egui::Button::new("Move down"))
            .clicked()
        {
            *move_item = Some((layer.id(), 1));
            ui.close();
        }
        if ui.button("Remove").clicked() {
            *remove = Some(layer.id());
            ui.close();
        }
    });
}

fn draw_add_menu(
    ui: &mut egui::Ui,
    composition: &mut ViewportComposition,
    snapshot: &UniverseSnapshot,
) {
    crate::ui::menu::persistent(ui, "Add view", |ui| {
        for provider in PROVIDERS {
            let methods: Vec<_> = compatible_methods(provider.kind).collect();
            if methods.is_empty() {
                continue;
            }
            let source = provider_config::default_request(provider.id, snapshot);
            ui.horizontal(|ui| {
                ui.label(provider.label);
                for descriptor in methods {
                    let button =
                        ui.add_enabled(source.is_some(), egui::Button::new(descriptor.label));
                    if button.clicked() {
                        if let Some(source) = source.clone() {
                            if let Ok(layer) = ViewportLayer::new(source, descriptor.id) {
                                composition.layers.push(layer);
                            }
                        }
                        ui.close();
                    }
                    if source.is_none() {
                        button.on_hover_text("No compatible source data is available.");
                    }
                }
            });
        }
    });
}

fn view_label(layer: &ViewportLayer) -> &'static str {
    match layer.source.id() {
        ProviderId::CoordinateFrame => "Grid",
        id => provider_config::label(id),
    }
}
