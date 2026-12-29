//! The Display menu edits viewport composition; providers and methods own
//! their respective source and rendering controls.
use super::{
    compatible_methods, method, MethodId, ViewportComposition, ViewportLayer, ViewportLayerId,
};
use crate::runtime::{ObservationContext, UniverseSnapshot};
use crate::ui::visualization::{
    provider_config,
    providers::{ProviderId, ProviderRequest},
    DatasetKind,
};
use eframe::egui;

pub fn draw_visualizations_menu(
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
    crate::ui::menu::toolbar(
        ui,
        "Display",
        crate::ui::menu::ToolbarIcon::Visualizations,
        |ui| {
            ui.set_min_width(360.0);
            ui.horizontal(|ui| {
                ui.weak(format!("{visible}/{} shown", composition.layers.len()));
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
            egui::ScrollArea::vertical()
                .id_salt("viewport_visualizations")
                .max_height((ui.ctx().content_rect().height() - 88.0).max(120.0))
                .show(ui, |ui| {
                    draw_visualizations(ui, composition, snapshot, observation);
                });
        },
    );
}

fn draw_visualizations(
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
                let label = view_label(layer, snapshot);
                ui.checkbox(&mut layer.visible, label);
                crate::ui::menu::persistent(ui, "Configure", |ui| {
                    egui::ScrollArea::vertical()
                        .max_height((ui.ctx().content_rect().height() - 64.0).max(120.0))
                        .show(ui, |ui| {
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
    ui.horizontal(|ui| {
        ui.label("Show as");
        crate::ui::menu::selection(
            ui,
            method(selected_method).label,
            &mut selected_method,
            compatible_methods(layer.source.kind()).map(|option| (option.id, option.label)),
        );
    });
    if selected_method != layer.representation.method() {
        layer.representation = selected_method.default_settings();
    }

    ui.separator();
    ui.label("Data");
    provider_config::draw_source_controls(ui, &mut layer.source, snapshot, observation);
    ui.separator();
    ui.label("Appearance");
    let descriptor = method(layer.representation.method());
    (descriptor.show_settings)(ui, &mut layer.representation);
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
    crate::ui::menu::persistent(ui, "Add visualization", |ui| {
        egui::ScrollArea::vertical()
            .id_salt("add_visualization_choices")
            .max_height((ui.ctx().content_rect().height() - 64.0).max(120.0))
            .show(ui, |ui| {
                ui.collapsing("World", |ui| {
                    draw_provider_choices(ui, ProviderId::CoordinateFrame, composition, snapshot);
                });
                ui.collapsing("Fields", |ui| {
                    draw_field_choices(ui, composition, snapshot);
                });
                ui.collapsing("Phenomena", |ui| {
                    let points =
                        provider_config::default_request(ProviderId::PhenomenonPoints, snapshot);
                    let vectors =
                        provider_config::default_request(ProviderId::PhenomenonVectors, snapshot);
                    if points.is_none() && vectors.is_none() {
                        ui.weak("No 3D vector properties are available.");
                    } else {
                        if let Some(source) = points {
                            draw_source_choice(
                                ui,
                                provider_config::source_label(&source, snapshot),
                                source,
                                composition,
                            );
                        }
                        if let Some(source) = vectors {
                            draw_source_choice(
                                ui,
                                provider_config::source_label(&source, snapshot),
                                source,
                                composition,
                            );
                        }
                    }
                });
                ui.collapsing("Paths", |ui| {
                    draw_provider_choices(ui, ProviderId::Trajectories, composition, snapshot);
                });
                ui.collapsing("Geometry", |ui| {
                    draw_provider_choices(ui, ProviderId::SpatialGeometry, composition, snapshot);
                });
            });
    });
}

fn draw_provider_choices(
    ui: &mut egui::Ui,
    provider: ProviderId,
    composition: &mut ViewportComposition,
    snapshot: &UniverseSnapshot,
) {
    let Some(source) = provider_config::default_request(provider, snapshot) else {
        return;
    };
    draw_source_choice(
        ui,
        provider_config::source_label(&source, snapshot),
        source,
        composition,
    );
}

fn draw_field_choices(
    ui: &mut egui::Ui,
    composition: &mut ViewportComposition,
    snapshot: &UniverseSnapshot,
) {
    let mut found = false;
    for field in &snapshot.fields {
        if let Some(source) = provider_config::field_request(field) {
            found = true;
            draw_source_choice(ui, field.name.clone(), source, composition);
        }
    }
    if !found {
        ui.weak("No renderable Fields are available.");
    }
}

fn draw_source_choice(
    ui: &mut egui::Ui,
    source_label: String,
    source: ProviderRequest,
    composition: &mut ViewportComposition,
) {
    let Some(default) = default_method(source.kind()) else {
        return;
    };
    draw_source_choice_with_method(ui, source_label, source, default.id, composition);
}

fn default_method(kind: DatasetKind) -> Option<&'static super::MethodDescriptor> {
    let id = match kind {
        DatasetKind::CoordinateFrame => MethodId::Grid,
        DatasetKind::WorldPoints => MethodId::Points,
        DatasetKind::WorldVectors => MethodId::Vectors,
        DatasetKind::WorldScalars => MethodId::Scalars,
        DatasetKind::Trajectories => MethodId::Paths,
        DatasetKind::SpatialGeometry => MethodId::Surfaces,
        DatasetKind::StoredValues => return None,
    };
    (method(id).accepts == kind).then(|| method(id))
}

fn draw_source_choice_with_method(
    ui: &mut egui::Ui,
    source_label: String,
    source: ProviderRequest,
    method_id: MethodId,
    composition: &mut ViewportComposition,
) {
    let display = match source.id() {
        ProviderId::CoordinateFrame => "World grid".to_owned(),
        ProviderId::Trajectories => source_label,
        ProviderId::SpatialGeometry => source_label,
        _ => format!("{source_label} · {}", method(method_id).label),
    };
    ui.horizontal(|ui| {
        if ui.button(display).clicked() {
            if let Ok(layer) = ViewportLayer::new(source, method_id) {
                composition.layers.push(layer);
            }
            ui.close();
        }
    });
}

fn view_label(layer: &ViewportLayer, snapshot: &UniverseSnapshot) -> String {
    let source = provider_config::source_label(&layer.source, snapshot);
    match layer.source.id() {
        ProviderId::CoordinateFrame => "World grid".into(),
        ProviderId::Trajectories => source,
        ProviderId::SpatialGeometry => source,
        _ => format!("{source} · {}", method(layer.representation.method()).label),
    }
}
