//! Workbench display for Phenomenon associations and observed properties.
//! Association labels are never interpreted as ontology.
use crate::runtime::{
    DefinitionInventory, InspectableValue, ObservationContext, PhenomenonModelSnapshot,
    PhenomenonPropertyValue, PhenomenonSnapshot, RuntimeAccess, RuntimeCommand, ScaleSelection,
    UniverseSnapshot,
};
use crate::{
    ui::action_feedback::ActionFeedback,
    ui::canvas_navigation,
    ui::selection::SelectionState,
    ui::viewport::ViewState,
    ui::visualization::{
        providers::{self, ProviderId, ProviderRegistry, ProviderRequest},
        representations::{canvas, default_world_composition},
        Dataset,
    },
    ui::workspace_layout::{self, WorkspaceLayoutState},
};
use egui;
use std::collections::BTreeSet;
use usf_core::phenomenon::PhenomenonId;

#[derive(Clone, Debug, PartialEq, Eq)]
struct DisplayRow {
    index: usize,
    depth: usize,
    diagnostic: Option<String>,
}

#[derive(Default)]
pub struct PhenomenaPage {
    view: Option<ViewState>,
    filter: String,
    apply_feedback: ActionFeedback,
}

impl PhenomenaPage {
    pub(crate) fn view_for_toolbar(
        &mut self,
        snapshot: &UniverseSnapshot,
        providers: &ProviderRegistry,
    ) -> Option<&mut ViewState> {
        self.ensure_view(snapshot, providers);
        self.view.as_mut()
    }

    pub fn release_cursor(&mut self, context: &egui::Context) {
        if let Some(view) = &mut self.view {
            canvas_navigation::release_cursor(context, view);
        }
    }

    pub fn draw(
        &mut self,
        ui: &mut egui::Ui,
        inventory: &DefinitionInventory,
        snapshot: &UniverseSnapshot,
        state: &mut dyn RuntimeAccess,
        observation: &mut ObservationContext,
        selection: &mut SelectionState,
        layout: &mut WorkspaceLayoutState,
        providers: &ProviderRegistry,
    ) -> Vec<RuntimeCommand> {
        let mut pending = Vec::new();
        self.ensure_view(snapshot, providers);
        let panes = layout.begin(ui);
        if let Some(rect) = panes.browse {
            workspace_layout::show_pane(ui, rect, |ui| {
                self.draw_hierarchy(
                    ui,
                    inventory,
                    snapshot,
                    observation,
                    selection,
                    &mut pending,
                );
            });
        }
        workspace_layout::show_pane(ui, panes.view, |ui| {
            ui.set_min_size(panes.view.size());
            self.draw_spatial(ui, snapshot, state, observation, selection, providers);
        });
        if let Some(rect) = panes.inspector {
            workspace_layout::show_pane(ui, rect, |ui| {
                if let Some(view) = &mut self.view {
                    draw_details(
                        ui,
                        inventory,
                        snapshot,
                        observation,
                        selection,
                        view,
                        panes.view.width() / panes.view.height().max(1.0),
                        &mut pending,
                    );
                }
            });
        }
        if !pending.is_empty() {
            self.apply_feedback.clear();
        }
        pending
    }

    pub fn record_apply_results(&mut self, results: impl IntoIterator<Item = Result<(), String>>) {
        self.apply_feedback.record(results);
    }

    fn draw_hierarchy(
        &mut self,
        ui: &mut egui::Ui,
        inventory: &DefinitionInventory,
        snapshot: &UniverseSnapshot,
        observation: &mut ObservationContext,
        selection: &mut SelectionState,
        pending: &mut Vec<RuntimeCommand>,
    ) {
        let rows = hierarchy_rows(&snapshot.phenomena);
        ui.vertical(|ui| {
            ui.vertical(|ui| {
                ui.set_min_width(ui.available_width().min(270.0));
                let browser = crate::ui::browser::Browser::new("phenomena_hierarchy");
                draw_selection_toolbar(ui, snapshot, selection, pending);
                self.apply_feedback.draw(ui, "change");
                ui.label(
                    "Display associations supplied by this POC. They do not assert generative parentage.",
                );
                ui.horizontal(|ui| {
                    ui.label("Filter");
                    ui.text_edit_singleline(&mut self.filter);
                });
                browser.scroll(ui, |ui| {
            let mut showed_unattached_group = false;
            let mut displayed = Vec::new();
            for row in &rows {
                let item = &snapshot.phenomena[row.index];
                if matches_filter(item, &self.filter) && !displayed.contains(&item.id) {
                    displayed.push(item.id);
                }
            }
            for row in &rows {
                let item = &snapshot.phenomena[row.index];
                if !matches_filter(item, &self.filter) {
                    continue;
                }
                if row.diagnostic.as_deref() == Some("unattached / cyclic associations")
                    && !showed_unattached_group
                {
                    showed_unattached_group = true;
                    ui.strong("Unattached / cyclic associations");
                }
                let kind = item
                    .type_id
                    .as_deref()
                    .and_then(|id| inventory.phenomenon_types.iter().find(|ty| ty.id == id))
                    .map_or(item.kind.as_str(), |ty| ty.name.as_str());
                let label = format!(
                    "{} · {} · #{}{}",
                    item.name,
                    kind,
                    item.id.get(),
                    row.diagnostic
                        .as_deref()
                        .map_or_else(String::new, |reason| format!(" · {reason}"))
                );
                ui.horizontal(|ui| {
                    ui.add_space(row.depth as f32 * 12.0);
                    let response = ui.selectable_label(selection.contains(item.id), label);
                    if response.clicked() {
                        let modifiers = ui.input(|input| input.modifiers);
                        if modifiers.shift {
                            selection.extend_range(item.id, &displayed);
                        } else if modifiers.command || modifiers.ctrl {
                            selection.toggle(item.id);
                        } else {
                            selection.select_only(item.id);
                        }
                        observation.selected_phenomenon = selection.focused();
                        observation.selected_realization = snapshot
                            .phenomenon_models
                            .iter()
                            .find(|model| {
                                model.phenomenon_id == item.id
                                    && snapshot.selected_scale.as_deref()
                                        == Some(model.scale.as_str())
                            })
                            .map(|model| model.realization_id);
                    }
                });
                for model in snapshot
                    .phenomenon_models
                    .iter()
                    .filter(|model| model.phenomenon_id == item.id)
                {
                    ui.horizontal(|ui| {
                        ui.add_space((row.depth + 1) as f32 * 12.0);
                        let label = format!("Model · S{} · realization #{}", model.scale, model.realization_id.get());
                        if ui
                            .selectable_label(
                                selection.contains(item.id)
                                    && observation.selected_realization == Some(model.realization_id),
                                label,
                            )
                            .clicked()
                        {
                            selection.select_only(item.id);
                            observation.selected_phenomenon = Some(item.id);
                            observation.selected_realization = Some(model.realization_id);
                            observation.scale = ScaleSelection::Specific(model.scale.clone());
                        }
                    });
                }
            }
            if snapshot.phenomena.is_empty() {
                ui.weak("No Phenomena are exposed by this snapshot.");
            }
            if rows.iter().any(|row| row.diagnostic.is_some()) {
                ui.separator();
                ui.colored_label(
                    egui::Color32::YELLOW,
                    "Association diagnostics are display-only; records are shown once without rewriting IDs or parents.",
                );
            }
                });
            });
        });
    }

    fn draw_spatial(
        &mut self,
        ui: &mut egui::Ui,
        snapshot: &UniverseSnapshot,
        state: &mut dyn RuntimeAccess,
        observation: &mut ObservationContext,
        selection: &SelectionState,
        providers: &ProviderRegistry,
    ) {
        if let Some(view) = &mut self.view {
            view.composition
                .layers
                .iter_mut()
                .filter(|layer| {
                    matches!(
                        layer.source.id(),
                        ProviderId::PhenomenonPoints | ProviderId::Trajectories
                    )
                })
                .for_each(|layer| {
                    layer
                        .source
                        .set_phenomenon_filter(observation.selected_phenomenon)
                });
            let selected_ids = selection.summary().selected;
            let frame = crate::ui::viewport_canvas::begin(
                ui,
                view,
                crate::ui::viewport_canvas::Interaction::Camera,
                observation,
                snapshot,
                state,
            );
            let snapshot = frame.refreshed_snapshot.as_ref().unwrap_or(snapshot);
            let rect = frame.rect;
            view.update_tracking(snapshot, rect.width() / rect.height().max(1.0));
            let response = &frame.response;
            observation.location = view.observation_origin().to_vec();
            let render_view =
                view_with_selected_phenomena(view, &selected_ids, observation.selected_phenomenon);
            let output = canvas::draw_composition(
                &frame.painter,
                rect,
                &render_view,
                snapshot,
                observation,
                state,
                providers,
            );
            for error in output.errors {
                ui.colored_label(egui::Color32::LIGHT_RED, error);
            }
            if response.clicked() {
                if let Some(pointer) = response.interact_pointer_pos() {
                    if let Some(point) = output.points.iter().rev().find(|item| {
                        crate::ui::viewport::project_world(item.point.position, view, rect)
                            .is_some_and(|position| {
                                position.distance(pointer) <= item.radius_pixels + 4.0
                            })
                    }) {
                        observation.selected_phenomenon = point.point.phenomenon_id;
                    }
                }
            }
            let point_property = view
                .composition
                .layers
                .iter()
                .find(|layer| layer.source.id() == ProviderId::PhenomenonPoints)
                .and_then(|layer| layer.source.point_property());
            let has_point = snapshot_has_spatial_point(snapshot, None, point_property);
            let selected_present = snapshot
                .phenomena
                .iter()
                .any(|item| Some(item.id) == observation.selected_phenomenon);
            if !has_point
                || (observation.selected_phenomenon.is_some()
                    && selected_present
                    && !snapshot_has_spatial_point(
                        snapshot,
                        observation.selected_phenomenon,
                        point_property,
                    ))
            {
                ui.weak("No point at this scale.");
            }
            crate::ui::viewport_canvas::finish(&frame, view);
        }
    }

    fn ensure_view(&mut self, snapshot: &UniverseSnapshot, providers: &ProviderRegistry) {
        if self.view.is_some() {
            return;
        }
        let mut view = ViewState::default();
        view.composition = default_world_composition(snapshot, providers);
        self.view = Some(view);
    }
}

/// Clone the persisted page view and expand only per-Phenomenon representations for
/// a multi-selection. Core observations remain focused on one Phenomenon, while this
/// local preview can show the full selected set without persisting generated layers.
fn view_with_selected_phenomena(
    view: &ViewState,
    selected: &[PhenomenonId],
    focused: Option<PhenomenonId>,
) -> ViewState {
    let mut render_view = view.clone();
    render_view.composition.layers = view
        .composition
        .layers
        .iter()
        .flat_map(|layer| {
            let is_per_phenomenon = matches!(
                layer.source.id(),
                ProviderId::PhenomenonPoints | ProviderId::Trajectories
            );
            if is_per_phenomenon && selected.len() > 1 {
                selected
                    .iter()
                    .map(|id| {
                        let mut selected_layer = layer.clone();
                        selected_layer.source.set_phenomenon_filter(Some(*id));
                        selected_layer
                    })
                    .collect::<Vec<_>>()
            } else {
                let mut focused_layer = layer.clone();
                if is_per_phenomenon {
                    focused_layer.source.set_phenomenon_filter(focused);
                }
                vec![focused_layer]
            }
        })
        .collect();
    render_view
}

fn draw_selection_toolbar(
    ui: &mut egui::Ui,
    snapshot: &UniverseSnapshot,
    selection: &mut SelectionState,
    pending: &mut Vec<RuntimeCommand>,
) {
    let summary = selection.summary();
    let removable = summary
        .selected
        .iter()
        .filter(|id| {
            snapshot
                .phenomena
                .iter()
                .any(|item| item.id == **id && item.type_id.is_some())
        })
        .copied()
        .collect::<Vec<_>>();
    ui.horizontal(|ui| {
        ui.label(format!("{} selected", summary.count));
        if !removable.is_empty()
            && ui
                .button(format!("Remove {} selected", removable.len()))
                .clicked()
        {
            pending.extend(
                removable
                    .into_iter()
                    .map(|phenomenon_id| RuntimeCommand::RemovePhenomenon { phenomenon_id }),
            );
        }
        if summary.count > 1 {
            ui.weak("Ctrl/Cmd-click toggles · Shift-click extends the visible range");
        }
    });
}

fn selected_positions(
    snapshot: &UniverseSnapshot,
    observation: &ObservationContext,
    selected: &[PhenomenonId],
    property_id: Option<&str>,
) -> Result<Vec<[f64; 3]>, String> {
    if selected.is_empty() {
        return Err("Select at least one Phenomenon to frame.".into());
    }
    let property_id = property_id.ok_or_else(|| {
        "Choose a 3D vector property for the Phenomenon location layer.".to_owned()
    })?;
    selected
        .iter()
        .map(|id| {
            let item = snapshot
                .phenomena
                .iter()
                .find(|item| item.id == *id)
                .ok_or_else(|| format!("Phenomenon #{} is no longer in the snapshot.", id.get()))?;
            let context = ObservationContext {
                selected_phenomenon: Some(*id),
                ..observation.clone()
            };
            providers::provide(
                snapshot,
                &context,
                &ProviderRequest::PhenomenonPoints {
                    property_id: property_id.into(),
                    phenomenon_id: Some(*id),
                },
            )
            .map_err(|error| {
                format!(
                    "Cannot frame {}: point manifestation unavailable ({error}).",
                    item.name
                )
            })
            .and_then(|data| match data.data {
                Dataset::WorldPoints(points) => {
                    points.first().map(|point| point.position).ok_or_else(|| {
                        format!(
                            "Cannot frame {}: no spatial point is exposed at the selected scale.",
                            item.name
                        )
                    })
                }
                _ => Err(format!(
                    "Cannot frame {}: no spatial point is exposed at the selected scale.",
                    item.name
                )),
            })
        })
        .collect()
}

fn frame_world_points(
    view: &mut ViewState,
    positions: &[[f64; 3]],
    aspect: f32,
    address: Option<usf_core::ScalePathAddress>,
) {
    if positions.is_empty() {
        return;
    }
    let mut minimum = [f64::INFINITY; 3];
    let mut maximum = [f64::NEG_INFINITY; 3];
    for position in positions {
        for axis in 0..3 {
            minimum[axis] = minimum[axis].min(position[axis]);
            maximum[axis] = maximum[axis].max(position[axis]);
        }
    }
    let target = std::array::from_fn(|axis| (minimum[axis] + maximum[axis]) * 0.5);
    let extent = std::array::from_fn::<_, 3, _>(|axis| maximum[axis] - minimum[axis]);
    let radius =
        (extent[0] * extent[0] + extent[1] * extent[1] + extent[2] * extent[2]).sqrt() * 0.5;
    view.focus_extent_in_address(target, radius, aspect, address);
}

fn draw_details(
    ui: &mut egui::Ui,
    inventory: &DefinitionInventory,
    snapshot: &UniverseSnapshot,
    observation: &ObservationContext,
    selection: &SelectionState,
    view: &mut ViewState,
    view_aspect: f32,
    pending: &mut Vec<RuntimeCommand>,
) {
    crate::ui::inspector::show(ui, "phenomena_details", |ui| {
        let selected_ids = selection.summary().selected;
        let point_property = view
            .composition
            .layers
            .iter()
            .find(|layer| layer.source.id() == ProviderId::PhenomenonPoints)
            .and_then(|layer| layer.source.point_property());
        let frame_positions =
            selected_positions(snapshot, observation, &selected_ids, point_property);
        let mut frame_requested = false;
        ui.add_enabled_ui(frame_positions.is_ok(), |ui| {
            let button = ui.button("Frame selection");
            frame_requested = button.clicked();
            if let Err(reason) = &frame_positions {
                button.on_hover_text(reason);
            }
        });
        if frame_requested {
            if let Ok(positions) = &frame_positions {
                let address = if selected_ids.len() == 1 {
                    snapshot
                        .spatial_geometry
                        .iter()
                        .find(|geometry| {
                            Some(geometry.phenomenon_id) == selected_ids.first().copied()
                                && observation
                                    .scale
                                    .specific()
                                    .is_none_or(|scale| geometry.scale == scale)
                        })
                        .and_then(|geometry| geometry.realization_address.clone())
                } else {
                    None
                };
                frame_world_points(view, positions, view_aspect.max(0.1), address);
            }
        }
        let selected = observation.selected_phenomenon;
        let Some(id) = selected else {
            ui.weak("Choose a row or a point in the map.");
            return;
        };
        let Some(item) = snapshot.phenomena.iter().find(|item| item.id == id) else {
            ui.colored_label(
                egui::Color32::LIGHT_RED,
                format!(
                    "Phenomenon #{} is not in this snapshot; selection is retained.",
                    id.get()
                ),
            );
            return;
        };
        let definition = item
            .type_id
            .as_deref()
            .and_then(|id| inventory.phenomenon_types.iter().find(|ty| ty.id == id));
        ui.strong(&item.name);
        ui.weak(definition.map_or(item.kind.as_str(), |ty| ty.name.as_str()));
        ui.monospace(format!("#{}", item.id.get()));
        let model = snapshot
            .phenomenon_models
            .iter()
            .find(|model| {
                model.phenomenon_id == id
                    && observation.selected_realization == Some(model.realization_id)
            })
            .or_else(|| {
                snapshot.phenomenon_models.iter().find(|model| {
                    model.phenomenon_id == id
                        && observation.scale.specific() == Some(model.scale.as_str())
                })
            })
            .or_else(|| {
                snapshot
                    .phenomenon_models
                    .iter()
                    .find(|model| model.phenomenon_id == id)
            });
        if let Some(model) = model {
            if let Some(context) = snapshot
                .scale_contexts
                .iter()
                .find(|context| context.scale == model.scale)
            {
                ui.weak(format!(
                    "Scale {} · frame {} · position in {} · time in {}",
                    model.scale, context.coordinate_frame, context.spatial_unit, context.time_unit
                ));
            }
        }
        if let Some(definition) = definition {
            if !definition.description.is_empty() {
                ui.label(&definition.description);
            }
        }
        crate::ui::inspector::section(ui, "Relationships", false, |ui| {
            let relations = snapshot
                .phenomenon_relations
                .iter()
                .filter(|relation| {
                    (relation.source == id
                        && model.is_some_and(|model| relation.source_scale == model.scale))
                        || (relation.target == id
                            && model.is_some_and(|model| relation.target_scale == model.scale))
                })
                .collect::<Vec<_>>();
            if relations.is_empty() {
                ui.weak("No authored relationships at this scale.");
            }
            for relation in relations {
                let source = snapshot
                    .phenomena
                    .iter()
                    .find(|candidate| candidate.id == relation.source);
                let target = snapshot
                    .phenomena
                    .iter()
                    .find(|candidate| candidate.id == relation.target);
                ui.horizontal_wrapped(|ui| {
                    ui.strong(&relation.kind);
                    ui.label(format!(
                        "{}@S{} → {}@S{}",
                        source.map_or_else(
                            || format!("#{}", relation.source.get()),
                            |item| item.name.clone()
                        ),
                        relation.source_scale,
                        target.map_or_else(
                            || format!("#{}", relation.target.get()),
                            |item| item.name.clone()
                        ),
                        relation.target_scale,
                    ));
                });
                if let Some(region) = relation.source_region_half_extent {
                    let center = relation.source_region_center.unwrap_or([0.0; 3]);
                    ui.weak(format!(
                        "Mapped region in target chart: center [{:.3e}, {:.3e}, {:.3e}], half-size [{:.3e}, {:.3e}, {:.3e}]",
                        center[0], center[1], center[2], region[0], region[1], region[2]
                    ));
                }
            }
        });
        if let Some(mesh) = model.and_then(|model| {
            snapshot.spatial_geometry.iter().find(|mesh| {
                mesh.phenomenon_id == id
                    && mesh.scale == model.scale
                    && mesh.realization_id == Some(model.realization_id)
            })
        }) {
            crate::ui::inspector::section(ui, "Geometry", false, |ui| {
                ui.label(format!(
                    "{} vertices · {} triangles · scale-local chart S{}",
                    mesh.vertices.len(),
                    mesh.triangles.len(),
                    mesh.scale
                ));
                if let Some(address) = &mesh.realization_address {
                    ui.collapsing("Scale path", |ui| {
                        ui.monospace(address.to_string());
                    });
                }
            });
        }
        if let Some(extent) = model.and_then(|model| model.spatial_extent) {
            crate::ui::inspector::section(ui, "Spatial extent", false, |ui| {
                ui.label(format!(
                    "Center [{:.3}, {:.3}, {:.3}]",
                    extent.center[0], extent.center[1], extent.center[2]
                ));
                ui.label(format!("Radius {:.3}", extent.radius));
            });
        }
        crate::ui::inspector::section(ui, "Properties", true, |ui| {
            let fallback_scale = observation
                .scale
                .specific()
                .or(snapshot.selected_scale.as_deref())
                .or_else(|| snapshot.scales.first().map(String::as_str))
                .unwrap_or_default();
            pending.extend(draw_property_controls(
                ui,
                item,
                model,
                fallback_scale,
                definition,
            ));
        });
        if !item.representation_targets.is_empty() {
            crate::ui::inspector::section(ui, "Representation", false, |ui| {
                for target in &item.representation_targets {
                    if ui.button(format!("Use {}", target.name)).clicked() {
                        pending.push(RuntimeCommand::ReplacePhenomenonRepresentation {
                            phenomenon_id: item.id,
                            type_id: target.type_id.clone(),
                        });
                    }
                }
            });
        }
        let references = snapshot
            .fields
            .iter()
            .flat_map(|field| {
                field
                    .entries
                    .iter()
                    .filter(move |entry| contains_ref(&entry.value, id))
                    .map(move |entry| (field, entry))
            })
            .collect::<Vec<_>>();
        if !references.is_empty() {
            crate::ui::inspector::section(
                ui,
                format!("Stored references · {}", references.len()),
                false,
                |ui| {
                    for (field, entry) in references {
                        ui.collapsing(format!("{} · {}", field.name, entry.address), |ui| {
                            crate::ui::value_view::draw_read_only(ui, &entry.value, 8)
                        });
                    }
                },
            );
        }
        let paths = snapshot
            .trajectories
            .iter()
            .filter(|path| path.phenomenon_id == id)
            .count();
        let point_property = view
            .composition
            .layers
            .iter()
            .find(|layer| layer.source.id() == ProviderId::PhenomenonPoints)
            .and_then(|layer| layer.source.point_property());
        let has_point = snapshot_has_spatial_point(snapshot, Some(id), point_property);
        if paths > 0 || !has_point {
            crate::ui::inspector::section(
                ui,
                format!("Spatial data · {paths} paths"),
                false,
                |ui| {
                    if !has_point {
                        ui.weak("No world-space point is available at the selected scale.");
                    }
                },
            );
        }
    });
}

/// Properties belong to this identity. Commands cross Core; content validates
/// edits and allocates identities for copies. No actor is rewritten as a Field.
pub(crate) fn draw_property_controls(
    ui: &mut egui::Ui,
    item: &PhenomenonSnapshot,
    model: Option<&PhenomenonModelSnapshot>,
    fallback_scale: &str,
    definition: Option<&usf_core::definition::PhenomenonTypeDefinition>,
) -> Vec<RuntimeCommand> {
    let mut pending = Vec::new();
    ui.push_id(item.id.get(), |ui| {
        crate::ui::inspector::properties(ui, "phenomenon_properties", |ui| {
            for property in &item.properties {
                let descriptor = definition.and_then(|definition| {
                    definition
                        .properties
                        .iter()
                        .find(|candidate| candidate.name == property.id)
                });
                let display_name = humanize_property_name(
                    descriptor.map_or(property.id.as_str(), |item| item.name.as_str()),
                );
                let mut value = property.value.clone();
                let mut changed = false;
                crate::ui::inspector::property(
                    ui,
                    &display_name,
                    descriptor.map(|item| item.rust_type.as_str()),
                    descriptor.map(|item| item.description.as_str()),
                    |ui| match &mut value {
                        InspectableValue::Scalar(number) => {
                            changed = ui
                                .add(
                                    crate::ui::numeric_field::WrappedDragValue::new(number)
                                        .speed(0.01)
                                        .max_decimals(9),
                                )
                                .changed();
                        }
                        InspectableValue::Vector(values) => {
                            ui.horizontal_wrapped(|ui| {
                                for (axis, number) in values.iter_mut().enumerate() {
                                    ui.label(["X", "Y", "Z"].get(axis).copied().unwrap_or("·"));
                                    changed |= ui
                                        .add(
                                            crate::ui::numeric_field::WrappedDragValue::new(number)
                                                .speed(0.01)
                                                .max_decimals(9),
                                        )
                                        .changed();
                                }
                            });
                        }
                        _ => crate::ui::value_view::draw_read_only(ui, &value, 8),
                    },
                );
                if changed {
                    pending.push(RuntimeCommand::SetPhenomenonProperty {
                        phenomenon_id: item.id,
                        realization_id: model.map(|model| model.realization_id),
                        scale: model
                            .map_or_else(|| fallback_scale.to_owned(), |model| model.scale.clone()),
                        property_id: property.id.clone(),
                        value,
                    });
                }
            }
        });
    });
    ui.horizontal(|ui| {
        if ui
            .add_enabled(item.type_id.is_some(), egui::Button::new("Duplicate"))
            .on_hover_text("Create a Phenomenon with these properties")
            .clicked()
        {
            if let Some(command) = duplicate_command(item, model) {
                pending.push(command);
            }
        }
        if item.type_id.is_some() {
            if ui
                .button("Remove")
                .on_hover_text("Remove this Phenomenon")
                .clicked()
            {
                pending.push(RuntimeCommand::RemovePhenomenon {
                    phenomenon_id: item.id,
                });
            }
        }
    });
    pending
}

fn humanize_property_name(name: &str) -> String {
    let words = name
        .split(['_', '-', ' '])
        .filter(|word| !word.is_empty())
        .map(|word| {
            let mut chars = word.chars();
            chars.next().map_or_else(String::new, |first| {
                first.to_uppercase().collect::<String>() + chars.as_str()
            })
        })
        .collect::<Vec<_>>();
    words.join(" ")
}

fn duplicate_command(
    item: &PhenomenonSnapshot,
    model: Option<&PhenomenonModelSnapshot>,
) -> Option<RuntimeCommand> {
    Some(RuntimeCommand::CreatePhenomenon {
        type_id: item.type_id.clone()?,
        scale: model?.scale.clone(),
        properties: item
            .properties
            .iter()
            .filter(|property| property.id != "mass")
            .map(|property| PhenomenonPropertyValue {
                id: property.id.clone(),
                value: property.value.clone(),
            })
            .collect(),
    })
}

fn contains_ref(value: &InspectableValue, id: PhenomenonId) -> bool {
    match value {
        InspectableValue::PhenomenonRef(found) => *found == id,
        InspectableValue::Record { fields, .. } => {
            fields.iter().any(|(_, value)| contains_ref(value, id))
        }
        InspectableValue::Sequence(values) => values.iter().any(|value| contains_ref(value, id)),
        _ => false,
    }
}

fn snapshot_has_spatial_point(
    snapshot: &UniverseSnapshot,
    selected: Option<PhenomenonId>,
    property_id: Option<&str>,
) -> bool {
    let Some(property_id) = property_id else {
        return false;
    };
    let context = ObservationContext {
        selected_phenomenon: selected,
        ..Default::default()
    };
    providers::provide(
        snapshot,
        &context,
        &ProviderRequest::PhenomenonPoints {
            property_id: property_id.into(),
            phenomenon_id: selected,
        },
    )
    .is_ok_and(|data| matches!(data.data, Dataset::WorldPoints(ref points) if !points.is_empty()))
}

fn matches_filter(item: &PhenomenonSnapshot, filter: &str) -> bool {
    filter.is_empty()
        || item.name.to_lowercase().contains(&filter.to_lowercase())
        || item.kind.to_lowercase().contains(&filter.to_lowercase())
        || item.id.get().to_string().contains(filter)
}

/// A finite display projection: all source rows are emitted once, even with
/// duplicate IDs, missing parents, self-links, or association cycles.
fn hierarchy_rows(items: &[PhenomenonSnapshot]) -> Vec<DisplayRow> {
    let known: BTreeSet<_> = items.iter().map(|item| item.id).collect();
    let children = |parent: PhenomenonId| {
        items
            .iter()
            .enumerate()
            .filter(|(_, item)| item.parent_id == Some(parent))
            .map(|(index, _)| index)
            .collect::<Vec<_>>()
    };
    let mut emitted = BTreeSet::new();
    let mut rows = Vec::with_capacity(items.len());
    fn visit(
        index: usize,
        depth: usize,
        diagnostic: Option<String>,
        items: &[PhenomenonSnapshot],
        children: &impl Fn(PhenomenonId) -> Vec<usize>,
        emitted: &mut BTreeSet<usize>,
        rows: &mut Vec<DisplayRow>,
    ) {
        if !emitted.insert(index) {
            return;
        }
        let item = &items[index];
        rows.push(DisplayRow {
            index,
            depth,
            diagnostic,
        });
        for child in children(item.id) {
            visit(child, depth + 1, None, items, children, emitted, rows);
        }
    }
    for (index, item) in items.iter().enumerate() {
        if item.parent_id.is_none()
            || item
                .parent_id
                .is_some_and(|parent| !known.contains(&parent))
        {
            let diagnostic = item
                .parent_id
                .filter(|parent| !known.contains(parent))
                .map(|parent| format!("missing parent #{}", parent.get()));
            visit(
                index,
                0,
                diagnostic,
                items,
                &children,
                &mut emitted,
                &mut rows,
            );
        }
    }
    if emitted.len() < items.len() {
        let mut remaining = Vec::new();
        for index in 0..items.len() {
            if !emitted.contains(&index) {
                remaining.push(index);
            }
        }
        for index in remaining {
            if !emitted.contains(&index) {
                visit(
                    index,
                    0,
                    Some("unattached / cyclic associations".into()),
                    items,
                    &children,
                    &mut emitted,
                    &mut rows,
                );
            }
        }
    }
    rows
}
