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
};
use eframe::egui;
use std::collections::{BTreeMap, BTreeSet};
use usf::{
    phenomenon::PhenomenonId,
    runtime::{InspectableValue, ObservationContext, PhenomenonSnapshot, UniverseSnapshot},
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
    ) {
        self.ensure_view();
        if uses_stacked_layout(ui.available_width()) {
            egui::ScrollArea::vertical()
                .id_salt("phenomena_stacked")
                .show(ui, |ui| {
                    self.draw_hierarchy(ui, snapshot, observation, selection);
                    ui.separator();
                    draw_details(ui, snapshot, observation.selected_phenomenon);
                    ui.separator();
                    self.draw_spatial(ui, snapshot, observation);
                });
        } else {
            ui.horizontal(|ui| {
                ui.vertical(|ui| self.draw_hierarchy(ui, snapshot, observation, selection));
                ui.separator();
                ui.vertical(|ui| draw_details(ui, snapshot, observation.selected_phenomenon));
                ui.separator();
                ui.vertical(|ui| self.draw_spatial(ui, snapshot, observation));
            });
        }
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
            let frame_position = focused_position(snapshot, observation);
            ui.add_enabled_ui(frame_position.is_some(), |ui| {
                let button = ui.button("Frame focused");
                if button.clicked() {
                    if let Some(position) = frame_position {
                        view.center = position;
                    }
                }
                if frame_position.is_none() {
                    button.on_hover_text(
                        "The focused Phenomenon has no point-mass manifestation at Scale 0.",
                    );
                }
            });
            controls::draw(ui, &mut view.instances, snapshot, observation);
            let (rect, response) = ui.allocate_exact_size(
                egui::vec2(
                    ui.available_width().max(250.0),
                    ui.available_height().max(300.0),
                ),
                egui::Sense::click_and_drag(),
            );
            canvas_navigation::handle_canvas(ui, &response, rect, view);
            let output =
                canvas::draw_instances(&ui.painter_at(rect), rect, view, snapshot, observation);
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
            let has_point = snapshot.fields.iter().any(|field| {
                field.id == "point-masses" && field.entries.iter().any(|entry| entry.address == "0")
            });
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

fn focused_position(
    snapshot: &UniverseSnapshot,
    observation: &ObservationContext,
) -> Option<[f64; 3]> {
    let id = observation.selected_phenomenon?;
    let context = ObservationContext {
        scale: Some("0".into()),
        selected_phenomenon: Some(id),
        ..observation.clone()
    };
    providers::provide(
        snapshot,
        &context,
        &ProviderRequest {
            id: ProviderId::PointMasses,
            field_id: None,
            address: Some("0".into()),
            phenomenon_id: Some(id),
        },
    )
    .ok()
    .and_then(|data| match data.data {
        Dataset::WorldPoints(points) => points.first().map(|point| point.position),
        _ => None,
    })
}

fn draw_details(ui: &mut egui::Ui, snapshot: &UniverseSnapshot, selected: Option<PhenomenonId>) {
    ui.heading("Selected Phenomenon");
    egui::ScrollArea::vertical()
        .id_salt("phenomena_details")
        .show(ui, |ui| {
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

fn uses_stacked_layout(width: f32) -> bool {
    width < 900.0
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
            phenomena: vec![item(5, Some(404), "Orphan")],
            trajectories: vec![],
            computed_field_samples: vec![],
        };
        assert!(!snapshot_has_mass(&snapshot, Some(id(5))));
        assert_eq!(hierarchy_rows(&snapshot.phenomena).len(), 1);
    }

    #[test]
    fn phenomena_page_stacks_at_the_supported_narrow_window_width() {
        assert!(uses_stacked_layout(430.0));
        assert!(uses_stacked_layout(899.0));
        assert!(!uses_stacked_layout(900.0));
    }
}
