//! Workbench display projection for Phenomenon associations and their current
//! POC manifestations. Association labels are never interpreted as ontology.
use crate::{
    canvas_navigation,
    selection::SelectionState,
    viewport::{ViewMode, ViewState},
    visualization::{
        providers::{self, ProviderId, ProviderRequest},
        representations::{canvas, controls, MethodId, ViewInstance},
        Dataset,
    },
    workspace_layout::WorkspaceLayoutState,
};
use eframe::egui;
use std::collections::{BTreeMap, BTreeSet};
use usf::{
    phenomenon::PhenomenonId,
    runtime::{
        InspectableValue, ObservationContext, PhenomenonPropertyValue, PhenomenonSnapshot,
        RuntimeCommand, UniverseSnapshot,
    },
};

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
}

impl PhenomenaPage {
    pub fn draw(
        &mut self,
        ui: &mut egui::Ui,
        snapshot: &UniverseSnapshot,
        observation: &mut ObservationContext,
        selection: &mut SelectionState,
        layout: &mut WorkspaceLayoutState,
    ) -> Vec<RuntimeCommand> {
        let mut pending = Vec::new();
        self.ensure_view();
        let panes = layout.allocate(ui.available_rect_before_wrap());
        layout.interact(ui, &panes);
        if let Some(rect) = panes.browse {
            ui.scope_builder(egui::UiBuilder::new().max_rect(rect), |ui| {
                self.draw_hierarchy(ui, snapshot, observation, selection);
            });
        }
        ui.scope_builder(egui::UiBuilder::new().max_rect(panes.view), |ui| {
            ui.set_min_size(panes.view.size());
            ui.horizontal(|ui| {
                ui.menu_button("Workspace panes", |ui| {
                    ui.checkbox(&mut layout.browse_visible, "Browse");
                    ui.checkbox(&mut layout.inspect_visible, "Inspect");
                });
            });
            egui::ScrollArea::vertical()
                .id_salt("phenomena_view")
                .show(ui, |ui| {
                    self.draw_spatial(ui, snapshot, observation, selection);
                });
        });
        if let Some(rect) = panes.inspector {
            ui.scope_builder(egui::UiBuilder::new().max_rect(rect), |ui| {
                if let Some(view) = &mut self.view {
                    draw_details(
                        ui,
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
        pending
    }

    fn draw_hierarchy(
        &mut self,
        ui: &mut egui::Ui,
        snapshot: &UniverseSnapshot,
        observation: &mut ObservationContext,
        selection: &mut SelectionState,
    ) {
        let rows = hierarchy_rows(&snapshot.phenomena);
        ui.vertical(|ui| {
            ui.vertical(|ui| {
                ui.set_min_width(ui.available_width().min(270.0));
                ui.heading("Phenomena");
                draw_selection_toolbar(ui, observation, selection);
                ui.label("Display associations supplied by this POC. They do not assert generative parentage.");
                ui.horizontal(|ui| { ui.label("Filter"); ui.text_edit_singleline(&mut self.filter); });
                egui::ScrollArea::vertical().id_salt("phenomena_hierarchy").show(ui, |ui| {
                    let mut duplicate_ids = BTreeMap::<PhenomenonId, usize>::new();
                    let mut showed_unattached_group = false;
                    for item in &snapshot.phenomena { *duplicate_ids.entry(item.id).or_default() += 1; }
                    let mut displayed = Vec::new();
                    for row in &rows {
                        let item = &snapshot.phenomena[row.index];
                        if matches_filter(item, &self.filter) && !displayed.contains(&item.id) {
                            displayed.push(item.id);
                        }
                    }
                    for row in &rows {
                        let item = &snapshot.phenomena[row.index];
                        if !matches_filter(item, &self.filter) { continue; }
                        if row.diagnostic.as_deref() == Some("unattached / cyclic associations") && !showed_unattached_group {
                            showed_unattached_group = true;
                            ui.strong("Unattached / cyclic associations");
                        }
                        let duplicate = duplicate_ids.get(&item.id).copied().unwrap_or_default() > 1;
                        let label = format!("{} · {} · #{}{}{}", item.name, item.kind, item.id.get(),
                            if duplicate { " ⚠ duplicate ID" } else { "" },
                            row.diagnostic.as_deref().map_or_else(String::new, |reason| format!(" · {reason}")));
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
                            }
                        });
                    }
                    if snapshot.phenomena.is_empty() { ui.weak("No Phenomena are exposed by this snapshot."); }
                    if rows.iter().any(|row| row.diagnostic.is_some()) {
                        ui.separator();
                        ui.colored_label(egui::Color32::YELLOW, "Association diagnostics are display-only; records are shown once without rewriting IDs or parents.");
                    }
                });
            });
        });
    }

    fn draw_spatial(
        &mut self,
        ui: &mut egui::Ui,
        snapshot: &UniverseSnapshot,
        observation: &mut ObservationContext,
        selection: &SelectionState,
    ) {
        ui.heading("Spatial manifestation · Scale 0");
        ui.label("This address currently exposes point-mass manifestations and stored paths when available.");
        if let Some(view) = &mut self.view {
            view.instances
                .iter_mut()
                .filter(|instance| {
                    matches!(
                        instance.provider.id,
                        ProviderId::PointMasses | ProviderId::Trajectories
                    )
                })
                .for_each(|instance| {
                    instance.provider.phenomenon_id = observation.selected_phenomenon
                });
            draw_view_modes(ui, view);
            let selected_ids = selection
                .summary()
                .selected
                .into_iter()
                .map(|key| match key {
                    crate::selection::SelectionKey::Phenomenon(id) => id,
                })
                .collect::<Vec<_>>();
            controls::draw(ui, &mut view.instances, snapshot, observation);
            let (rect, response) = ui.allocate_exact_size(
                egui::vec2(
                    ui.available_width().max(250.0),
                    ui.available_height().max(300.0),
                ),
                egui::Sense::click_and_drag(),
            );
            canvas_navigation::handle_canvas(ui, &response, rect, view);
            let render_view =
                view_with_selected_phenomena(view, &selected_ids, observation.selected_phenomenon);
            let output = canvas::draw_instances(
                &ui.painter_at(rect),
                rect,
                &render_view,
                snapshot,
                observation,
            );
            for error in output.errors {
                ui.colored_label(egui::Color32::LIGHT_RED, error);
            }
            if response.clicked() {
                if let Some(pointer) = response.interact_pointer_pos() {
                    if let Some(point) = output.points.iter().rev().find(|item| {
                        crate::viewport::project_world(item.point.position, view, rect).is_some_and(
                            |position| position.distance(pointer) <= item.radius_pixels + 4.0,
                        )
                    }) {
                        observation.selected_phenomenon = point.point.phenomenon_id;
                    }
                }
            }
            let has_point = snapshot_has_mass(snapshot, None);
            let selected_present = snapshot
                .phenomena
                .iter()
                .any(|item| Some(item.id) == observation.selected_phenomenon);
            if !has_point
                || (observation.selected_phenomenon.is_some()
                    && selected_present
                    && !snapshot_has_mass(snapshot, observation.selected_phenomenon))
            {
                ui.weak("No spatial manifestation is exposed for this Phenomenon at Scale 0. Selection remains available.");
            }
        }
    }

    fn ensure_view(&mut self) {
        if self.view.is_some() {
            return;
        }
        let mut view = ViewState::default();
        view.mode = ViewMode::Xy;
        view.instances = vec![
            ViewInstance::new(
                ProviderRequest::new(ProviderId::CoordinateFrame),
                MethodId::Grid,
            )
            .unwrap(),
            ViewInstance::new(
                ProviderRequest {
                    id: ProviderId::PointMasses,
                    field_id: None,
                    address: Some("0".into()),
                    phenomenon_id: None,
                },
                MethodId::Points,
            )
            .unwrap(),
            ViewInstance::new(
                ProviderRequest::new(ProviderId::Trajectories),
                MethodId::Paths,
            )
            .unwrap(),
        ];
        self.view = Some(view);
    }
}

/// Clone the persisted page view and expand only per-Phenomenon representations for
/// a multi-selection. Core observations remain focused on one Phenomenon, while this
/// local preview can show the full selected set without persisting generated instances.
fn view_with_selected_phenomena(
    view: &ViewState,
    selected: &[PhenomenonId],
    focused: Option<PhenomenonId>,
) -> ViewState {
    let mut render_view = view.clone();
    render_view.instances = view
        .instances
        .iter()
        .flat_map(|instance| {
            let is_per_phenomenon = matches!(
                instance.provider.id,
                ProviderId::PointMasses | ProviderId::Trajectories
            );
            if is_per_phenomenon && selected.len() > 1 {
                selected
                    .iter()
                    .map(|id| {
                        let mut selected_instance = instance.clone();
                        selected_instance.provider.phenomenon_id = Some(*id);
                        selected_instance
                    })
                    .collect::<Vec<_>>()
            } else {
                let mut focused_instance = instance.clone();
                if is_per_phenomenon {
                    focused_instance.provider.phenomenon_id = focused;
                }
                vec![focused_instance]
            }
        })
        .collect();
    render_view
}

fn draw_view_modes(ui: &mut egui::Ui, view: &mut ViewState) {
    ui.horizontal_wrapped(|ui| {
        for (mode, label) in [
            (ViewMode::Xy, "X/Y"),
            (ViewMode::Xz, "X/Z"),
            (ViewMode::Yz, "Y/Z"),
            (ViewMode::Perspective, "3D"),
        ] {
            ui.selectable_value(&mut view.mode, mode, label);
        }
    });
    ui.collapsing("Camera / world center", |ui| {
        for (index, axis) in ["X", "Y", "Z"].into_iter().enumerate() {
            ui.horizontal(|ui| {
                ui.label(axis);
                ui.add(
                    egui::DragValue::new(&mut view.center[index])
                        .speed(0.1)
                        .max_decimals(4),
                );
            });
        }
        if view.mode == ViewMode::Perspective {
            ui.add(
                egui::Slider::new(&mut view.yaw, -std::f64::consts::PI..=std::f64::consts::PI)
                    .text("Yaw"),
            );
            ui.add(egui::Slider::new(&mut view.pitch, -1.5..=1.5).text("Pitch"));
            ui.add(
                egui::DragValue::new(&mut view.distance)
                    .speed(0.1)
                    .range(0.1..=1.0e6)
                    .prefix("Distance "),
            );
        } else {
            ui.add(
                egui::DragValue::new(&mut view.range)
                    .speed(0.1)
                    .range(0.01..=1.0e6)
                    .prefix("Half range "),
            );
        }
    });
}

fn draw_selection_toolbar(
    ui: &mut egui::Ui,
    observation: &mut ObservationContext,
    selection: &mut SelectionState,
) {
    let summary = selection.summary();
    ui.horizontal(|ui| {
        ui.label(format!("{} selected", summary.count));
        ui.add_enabled_ui(summary.count > 0, |ui| {
            if ui.small_button("Clear").clicked() {
                selection.clear();
                observation.selected_phenomenon = None;
            }
        });
        if summary.count > 1 {
            ui.weak("Ctrl/Cmd-click toggles · Shift-click extends the visible range");
        }
    });
}

fn selected_positions(
    snapshot: &UniverseSnapshot,
    observation: &ObservationContext,
    selected: &[PhenomenonId],
) -> Result<Vec<[f64; 3]>, String> {
    if selected.is_empty() {
        return Err("Select at least one Phenomenon to frame.".into());
    }
    selected
        .iter()
        .map(|id| {
            let item = snapshot
                .phenomena
                .iter()
                .find(|item| item.id == *id)
                .ok_or_else(|| format!("Phenomenon #{} is no longer in the snapshot.", id.get()))?;
            let context = ObservationContext {
                scale: Some("0".into()),
                selected_phenomenon: Some(*id),
                ..observation.clone()
            };
            providers::provide(
                snapshot,
                &context,
                &ProviderRequest {
                    id: ProviderId::PointMasses,
                    field_id: None,
                    address: Some("0".into()),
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
                            "Cannot frame {}: no point manifestation at Scale 0.",
                            item.name
                        )
                    })
                }
                _ => Err(format!(
                    "Cannot frame {}: no point manifestation at Scale 0.",
                    item.name
                )),
            })
        })
        .collect()
}

fn frame_world_points(view: &mut ViewState, positions: &[[f64; 3]], aspect: f32) {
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
    view.center = std::array::from_fn(|axis| (minimum[axis] + maximum[axis]) * 0.5);
    let extent = std::array::from_fn::<_, 3, _>(|axis| maximum[axis] - minimum[axis]);
    let aspect = f64::from(aspect).max(0.1);
    match view.mode {
        ViewMode::Xy => view.range = (extent[1].max(extent[0] / aspect) * 0.6).max(0.1),
        ViewMode::Xz => view.range = (extent[2].max(extent[0] / aspect) * 0.6).max(0.1),
        ViewMode::Yz => view.range = (extent[2].max(extent[1] / aspect) * 0.6).max(0.1),
        ViewMode::Perspective => {
            let radius = (extent[0] * extent[0] + extent[1] * extent[1] + extent[2] * extent[2])
                .sqrt()
                * 0.5;
            let vertical_half_fov = std::f64::consts::FRAC_PI_6;
            let horizontal_half_fov = (vertical_half_fov.tan() * aspect).atan();
            let limiting_half_fov = vertical_half_fov.min(horizontal_half_fov);
            view.distance = (radius + radius * 1.15 / limiting_half_fov.tan()).max(0.1);
        }
    }
}

fn draw_details(
    ui: &mut egui::Ui,
    snapshot: &UniverseSnapshot,
    observation: &ObservationContext,
    selection: &SelectionState,
    view: &mut ViewState,
    view_aspect: f32,
    pending: &mut Vec<RuntimeCommand>,
) {
    ui.heading("Selected Phenomenon");
    egui::ScrollArea::vertical()
        .id_salt("phenomena_details")
        .show(ui, |ui| {
            let selected_ids = selection
                .summary()
                .selected
                .into_iter()
                .map(|key| match key {
                    crate::selection::SelectionKey::Phenomenon(id) => id,
                })
                .collect::<Vec<_>>();
            let frame_positions = selected_positions(snapshot, observation, &selected_ids);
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
                    frame_world_points(view, positions, view_aspect.max(0.1));
                }
            }
            ui.separator();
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
            ui.strong(&item.name);
            ui.label(format!("Kind: {}", item.kind));
            ui.label(format!("Identity: #{}", item.id.get()));
            ui.label(match item.parent_id {
                Some(parent) => format!(
                    "Displayed parent association: #{}{}",
                    parent.get(),
                    snapshot
                        .phenomena
                        .iter()
                        .find(|candidate| candidate.id == parent)
                        .map_or_else(
                            || " (missing)".into(),
                            |candidate| format!(" · {}", candidate.name)
                        )
                ),
                None => "No parent association supplied".into(),
            });
            ui.separator();
            pending.extend(draw_property_controls(ui, item));
            ui.separator();
            ui.strong("Stored entries that reference this identity");
            let mut found = false;
            for field in &snapshot.fields {
                for entry in &field.entries {
                    if contains_ref(&entry.value, id) {
                        found = true;
                        ui.collapsing(format!("{} · {}", field.name, entry.address), |ui| {
                            draw_value(&entry.value, ui)
                        });
                    }
                }
            }
            if !found {
                ui.weak(
                    "No stored field entry references this Phenomenon in the current snapshot.",
                );
            }
            let context = ObservationContext {
                scale: Some("0".into()),
                selected_phenomenon: Some(id),
                ..Default::default()
            };
            let point_request = ProviderRequest {
                id: ProviderId::PointMasses,
                field_id: None,
                address: Some("0".into()),
                phenomenon_id: Some(id),
            };
            if let Ok(data) = providers::provide(snapshot, &context, &point_request) {
                if let Dataset::WorldPoints(points) = data.data {
                    if let Some(point) = points.first() {
                        ui.label(format!(
                            "Current mass value: {} (source unit not declared)",
                            point.weight.map_or_else(
                                || "not exposed".into(),
                                |value| format!("{value:.8}")
                            )
                        ));
                        ui.label(format!(
                            "Current position: [{:.5}, {:.5}, {:.5}]",
                            point.position[0], point.position[1], point.position[2]
                        ));
                    }
                }
            }
            let paths = snapshot
                .trajectories
                .iter()
                .filter(|path| path.phenomenon_id == id)
                .count();
            ui.label(format!("Available path segments: {paths}"));
            if !snapshot_has_mass(snapshot, Some(id)) {
                ui.weak("No point-mass manifestation is exposed at Scale 0.");
            }
        });
}

/// Properties belong to this identity. Commands cross Core; content validates
/// edits and allocates identities for copies. No actor is rewritten as a Field.
pub(crate) fn draw_property_controls(
    ui: &mut egui::Ui,
    item: &PhenomenonSnapshot,
) -> Vec<RuntimeCommand> {
    let mut pending = Vec::new();
    ui.strong("Phenomenon properties");
    for property in &item.properties {
        ui.push_id((item.id.get(), &property.id), |ui| {
            ui.label(&property.id);
            let mut value = property.value.clone();
            let mut changed = false;
            match &mut value {
                InspectableValue::Scalar(number) => {
                    changed = ui
                        .add(egui::DragValue::new(number).speed(0.01).max_decimals(9))
                        .changed();
                }
                InspectableValue::Vector(values) => {
                    ui.horizontal_wrapped(|ui| {
                        for (axis, number) in values.iter_mut().enumerate() {
                            ui.label(["X", "Y", "Z"].get(axis).copied().unwrap_or("·"));
                            changed |= ui
                                .add(egui::DragValue::new(number).speed(0.01).max_decimals(9))
                                .changed();
                        }
                    });
                }
                _ => draw_value(&value, ui),
            }
            if changed {
                pending.push(RuntimeCommand::SetPhenomenonProperty {
                    phenomenon_id: item.id,
                    property_id: property.id.clone(),
                    value,
                });
            }
        });
    }
    ui.horizontal(|ui| {
        if ui
            .add_enabled(
                item.type_id.is_some(),
                egui::Button::new("Duplicate Phenomenon"),
            )
            .clicked()
        {
            if let Some(command) = duplicate_command(item) {
                pending.push(command);
            }
        }
        if ui.button("Remove Phenomenon").clicked() {
            pending.push(RuntimeCommand::RemovePhenomenon {
                phenomenon_id: item.id,
            });
        }
    });
    pending
}

fn duplicate_command(item: &PhenomenonSnapshot) -> Option<RuntimeCommand> {
    Some(RuntimeCommand::CreatePhenomenon {
        type_id: item.type_id.clone()?,
        properties: item
            .properties
            .iter()
            .map(|property| PhenomenonPropertyValue {
                id: property.id.clone(),
                value: property.value.clone(),
            })
            .collect(),
    })
}

fn draw_value(value: &InspectableValue, ui: &mut egui::Ui) {
    match value {
        InspectableValue::Scalar(value) => {
            ui.monospace(format!("{value:.8}"));
        }
        InspectableValue::Vector(value) => {
            ui.monospace(format!("{value:?}"));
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
                    draw_value(value, ui);
                });
            }
        }
        InspectableValue::Sequence(values) => {
            for (index, value) in values.iter().enumerate() {
                ui.collapsing(format!("[{index}]"), |ui| draw_value(value, ui));
            }
        }
    }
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

fn snapshot_has_mass(snapshot: &UniverseSnapshot, selected: Option<PhenomenonId>) -> bool {
    let context = ObservationContext {
        scale: Some("0".into()),
        selected_phenomenon: selected,
        ..Default::default()
    };
    providers::provide(
        snapshot,
        &context,
        &ProviderRequest {
            id: ProviderId::PointMasses,
            field_id: None,
            address: Some("0".into()),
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
    let counts = items
        .iter()
        .fold(BTreeMap::<PhenomenonId, usize>::new(), |mut acc, item| {
            *acc.entry(item.id).or_default() += 1;
            acc
        });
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
        counts: &BTreeMap<PhenomenonId, usize>,
        emitted: &mut BTreeSet<usize>,
        rows: &mut Vec<DisplayRow>,
    ) {
        if !emitted.insert(index) {
            return;
        }
        let item = &items[index];
        let duplicate = counts.get(&item.id).copied().unwrap_or_default() > 1;
        rows.push(DisplayRow {
            index,
            depth,
            diagnostic: if duplicate {
                Some(format!("duplicate identity #{}", item.id.get()))
            } else {
                diagnostic
            },
        });
        for child in children(item.id) {
            visit(
                child,
                depth + 1,
                None,
                items,
                children,
                counts,
                emitted,
                rows,
            );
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
                &counts,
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
                    &counts,
                    &mut emitted,
                    &mut rows,
                );
            }
        }
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id(value: u64) -> PhenomenonId {
        PhenomenonId::new(value)
    }
    fn item(identity: u64, parent: Option<u64>, name: &str) -> PhenomenonSnapshot {
        PhenomenonSnapshot {
            id: id(identity),
            type_id: None,
            properties: vec![],
            name: name.into(),
            kind: "Body".into(),
            parent_id: parent.map(id),
        }
    }

    #[test]
    fn hierarchy_projection_includes_orphans_cycles_and_duplicate_rows_once() {
        let items = vec![
            item(1, None, "root"),
            item(2, Some(99), "orphan"),
            item(3, Some(4), "cycle-a"),
            item(4, Some(3), "cycle-b"),
            item(1, None, "duplicate"),
        ];
        let rows = hierarchy_rows(&items);
        assert_eq!(
            rows.iter().map(|row| row.index).collect::<BTreeSet<_>>(),
            (0..items.len()).collect()
        );
        assert_eq!(rows.len(), items.len());
        assert!(rows.iter().any(|row| {
            row.diagnostic
                .as_deref()
                .is_some_and(|text| text.contains("missing parent"))
        }));
        assert!(rows.iter().any(|row| {
            row.diagnostic
                .as_deref()
                .is_some_and(|text| text.contains("cyclic"))
        }));
        assert_eq!(
            rows.iter()
                .filter(|row| row
                    .diagnostic
                    .as_deref()
                    .is_some_and(|text| text.contains("duplicate identity")))
                .count(),
            2
        );
    }

    #[test]
    fn filter_does_not_change_identity_or_selection_value() {
        let chosen = id(7);
        let snapshot = vec![item(7, None, "Mass A")];
        assert!(matches_filter(&snapshot[0], "mass"));
        assert!(!matches_filter(&snapshot[0], "missing"));
        assert_eq!(Some(snapshot[0].id), Some(chosen));
    }

    #[test]
    fn missing_spatial_manifestation_does_not_require_a_validated_parent() {
        let snapshot = UniverseSnapshot {
            seed: 1,
            update_count: 0,
            status: "ok".into(),
            scales: vec!["0".into()],
            fields: vec![],
            semantic_states: vec![],
            phenomena: vec![item(5, Some(404), "Orphan")],
            trajectories: vec![],
            computed_field_samples: vec![],
        };
        assert!(!snapshot_has_mass(&snapshot, Some(id(5))));
        assert_eq!(hierarchy_rows(&snapshot.phenomena).len(), 1);
    }

    #[test]
    fn frame_selection_fits_bounds_and_reports_an_unsupported_member() {
        let mut view = ViewState::default();
        view.mode = ViewMode::Xy;
        frame_world_points(&mut view, &[[-3.0, 1.0, 4.0], [5.0, 7.0, 8.0]], 4.0 / 3.0);
        assert_eq!(view.center, [1.0, 4.0, 6.0]);
        assert!((view.range - 3.6).abs() < 1e-10);

        view.mode = ViewMode::Perspective;
        frame_world_points(&mut view, &[[-3.0, 1.0, 4.0], [5.0, 7.0, 8.0]], 4.0 / 3.0);
        let radius = (8.0_f64.powi(2) + 6.0_f64.powi(2) + 4.0_f64.powi(2)).sqrt() * 0.5;
        let expected_distance = radius + radius * 1.15 / std::f64::consts::FRAC_PI_6.tan();
        assert!((view.distance - expected_distance).abs() < 1e-10);

        let session = crate::session::WorkbenchSession::new(usf_poc::gravity_poc(), 42);
        let mut snapshot = session.observe();
        snapshot
            .phenomena
            .iter_mut()
            .find(|item| item.id == id(2))
            .unwrap()
            .type_id = None;
        let error = selected_positions(&snapshot, &ObservationContext::default(), &[id(1), id(2)])
            .unwrap_err();
        assert!(error.contains("Mass B"));
        assert!(error.contains("no point manifestation"));
    }

    #[test]
    fn multi_selection_preview_renders_and_frames_every_selected_phenomenon() {
        use crate::visualization::representations::canvas;
        use eframe::egui::{pos2, vec2};

        let session = crate::session::WorkbenchSession::new(usf_poc::gravity_poc(), 42);
        let snapshot = session.observe();
        let selected = [id(1), id(2)];
        let mut view = ViewState::default();
        view.mode = ViewMode::Xy;
        view.instances = vec![
            ViewInstance::new(
                ProviderRequest {
                    id: ProviderId::PointMasses,
                    field_id: None,
                    address: Some("0".into()),
                    phenomenon_id: None,
                },
                MethodId::Points,
            )
            .unwrap(),
            ViewInstance::new(
                ProviderRequest::new(ProviderId::Trajectories),
                MethodId::Paths,
            )
            .unwrap(),
        ];
        let render_view = view_with_selected_phenomena(&view, &selected, Some(selected[0]));
        let context = egui::Context::default();
        context.begin_pass(Default::default());
        let output = canvas::draw_instances(
            &context.layer_painter(egui::LayerId::background()),
            egui::Rect::from_min_size(pos2(0.0, 0.0), vec2(800.0, 600.0)),
            &render_view,
            &snapshot,
            session.context(),
        );
        let mut frame = context.end_pass();
        frame.textures_delta.clear();

        let mut visible = output
            .points
            .iter()
            .filter_map(|point| point.point.phenomenon_id)
            .collect::<Vec<_>>();
        visible.sort();
        assert_eq!(visible, selected);

        let positions = output
            .points
            .iter()
            .map(|point| point.point.position)
            .collect::<Vec<_>>();
        frame_world_points(&mut view, &positions, 4.0 / 3.0);
        let half_width = view.range * 4.0 / 3.0;
        assert!(positions.iter().all(|position| {
            (position[0] - view.center[0]).abs() <= half_width
                && (position[1] - view.center[1]).abs() <= view.range
        }));
    }

    #[test]
    fn hierarchy_filter_matches_name_kind_and_identity() {
        let item = PhenomenonSnapshot {
            id: PhenomenonId::new(37),
            type_id: None,
            properties: vec![],
            name: "Mass A".into(),
            kind: "Point mass".into(),
            parent_id: None,
        };
        assert!(matches_filter(&item, "mass a"));
        assert!(matches_filter(&item, "point"));
        assert!(matches_filter(&item, "37"));
        assert!(!matches_filter(&item, "missing"));
    }
}
