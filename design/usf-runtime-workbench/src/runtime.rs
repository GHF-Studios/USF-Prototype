use crate::{
    session::WorkbenchSession,
    viewport::ViewState,
    viewport_ui::{self, ViewportUiState},
};
use eframe::egui;
use std::time::{Duration, Instant};
use usf::runtime::{InspectableValue, ObservationContext, RuntimeCommand, UniverseSnapshot};

const UPDATE_INTERVAL: Duration = Duration::from_millis(10);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Page {
    Universe,
    Scales,
    Fields,
    Phenomena,
    SemanticState,
}

impl Page {
    fn label(self) -> &'static str {
        match self {
            Self::Universe => "Universe",
            Self::Scales => "Scales",
            Self::Fields => "Fields",
            Self::Phenomena => "Phenomena",
            Self::SemanticState => "Semantic state",
        }
    }
}

pub struct WorkbenchApp {
    session: WorkbenchSession,
    page: Page,
    running: bool,
    next_update: Instant,
    viewport: ViewState,
    viewport_ui: ViewportUiState,
}

impl WorkbenchApp {
    pub fn new(session: WorkbenchSession) -> Self {
        Self {
            session,
            page: Page::Universe,
            running: false,
            next_update: Instant::now() + UPDATE_INTERVAL,
            viewport: ViewState::default(),
            viewport_ui: ViewportUiState::default(),
        }
    }
}

pub fn run_native(title: &'static str, session: WorkbenchSession) -> eframe::Result {
    let options = eframe::NativeOptions {
        renderer: eframe::Renderer::Glow,
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1440.0, 900.0])
            .with_min_inner_size([960.0, 640.0]),
        ..Default::default()
    };
    eframe::run_native(
        title,
        options,
        Box::new(move |_| Ok(Box::new(WorkbenchApp::new(session)))),
    )
}

impl eframe::App for WorkbenchApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let context = ui.ctx().clone();
        let snapshot = self.session.observe();
        let previous_observation = self.session.context().clone();
        let mut step = false;
        let mut reset = false;
        let mut run_toggled = false;
        let mut pending_edit = None;

        egui::Panel::top("workbench_header").show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.heading("USF Runtime Workbench");
                ui.separator();
                ui.label(format!("Seed {} · Update {}", snapshot.seed, snapshot.update_count));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.add_enabled_ui(!self.viewport_ui.is_translating(), |ui| {
                        reset = ui.button("Reset").clicked();
                        step = ui.button("Step").clicked();
                        if ui.button(if self.running { "Pause" } else { "Run" }).clicked() {
                            self.running = !self.running;
                            run_toggled = true;
                            self.next_update = Instant::now() + UPDATE_INTERVAL;
                        }
                    });
                });
            });
        });

        egui::Panel::bottom("workbench_status")
            .exact_size(36.0)
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(self.page.label());
                    ui.separator();
                    ui.label(&snapshot.status);
                });
            });

        egui::Panel::left("workbench_navigator")
            .default_size(190.0)
            .resizable(true)
            .show(ui, |ui| {
                ui.heading("Navigate");
                ui.separator();
                ui.add_enabled_ui(!self.viewport_ui.is_translating(), |ui| {
                    for page in [Page::Universe, Page::Scales, Page::Fields, Page::Phenomena, Page::SemanticState] {
                        if ui.selectable_label(self.page == page, page.label()).clicked() {
                            self.page = page;
                        }
                    }
                });
            });

        egui::Panel::right("workbench_observation")
            .default_size(340.0)
            .resizable(true)
            .show(ui, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| {
                    draw_observation_controls(self.session.context_mut(), ui);
                    draw_view_controls(&mut self.viewport, ui);
                    let selected = self.session.context().selected_phenomenon;
                    let scale = self.session.context().scale.clone().unwrap_or_else(|| "0".into());
                    draw_selected_mass_inspector(&snapshot, selected, &scale, &mut self.session, ui);
                    ui.separator();
                    draw_sample_inspector(&snapshot, ui);
                });
            });

        egui::CentralPanel::default().show(ui, |ui| {
            ui.heading(self.page.label());
            ui.separator();
            match self.page {
                Page::Universe => {
                    pending_edit = viewport_ui::draw(
                        ui,
                        &mut self.viewport,
                        self.session.context_mut(),
                        &snapshot,
                        &mut self.viewport_ui,
                        &mut self.running,
                    );
                }
                Page::Scales => draw_scales(&snapshot, self.session.context(), ui),
                Page::Fields => { egui::ScrollArea::vertical().show(ui, |ui| draw_fields(&snapshot, &mut self.session, ui)); }
                Page::Phenomena => { egui::ScrollArea::vertical().show(ui, |ui| draw_phenomena(&snapshot, self.session.context_mut(), ui)); }
                Page::SemanticState => {
                    pending_edit = viewport_ui::draw_semantic_controls(ui, &snapshot);
                }
            }
        });

        if let Some(edit) = pending_edit {
            let _ = self.session.apply(edit.command);
            if edit.resume_after_success {
                self.running = true;
                self.next_update = Instant::now() + UPDATE_INTERVAL;
            }
        }

        if reset {
            self.session.reset();
            self.running = false;
        } else if step || (self.running && Instant::now() >= self.next_update) {
            self.session.step();
            self.next_update = Instant::now() + UPDATE_INTERVAL;
        }
        if *self.session.context() != previous_observation || step || reset || run_toggled {
            context.request_repaint();
        }
        if self.running {
            context.request_repaint_after(self.next_update.saturating_duration_since(Instant::now()));
        }
    }
}

fn draw_observation_controls(observation: &mut ObservationContext, ui: &mut egui::Ui) {
    ui.heading("Observation");
    ui.horizontal(|ui| {
        ui.label("Scale");
        let mut scale = observation.scale.clone().unwrap_or_default();
        if ui.text_edit_singleline(&mut scale).changed() {
            observation.scale = (!scale.is_empty()).then_some(scale);
        }
    });
    ui.horizontal(|ui| {
        ui.label("Radius");
        ui.add(egui::DragValue::new(&mut observation.radius).speed(0.05));
    });
}

fn draw_view_controls(view: &mut ViewState, ui: &mut egui::Ui) {
    ui.collapsing("View position", |ui| {
        for (index, axis) in ["X", "Y", "Z"].into_iter().enumerate() {
            ui.horizontal(|ui| {
                ui.label(axis);
                ui.add(egui::DragValue::new(&mut view.center[index]).speed(0.05).max_decimals(5));
            });
        }
        if view.mode == crate::viewport::ViewMode::Perspective {
            ui.horizontal(|ui| {
                ui.label("Distance");
                ui.add(egui::DragValue::new(&mut view.distance).speed(0.1).range(0.1..=1.0e6));
            });
        } else {
            ui.horizontal(|ui| {
                ui.label("Half range");
                ui.add(egui::DragValue::new(&mut view.range).speed(0.1).range(0.01..=1.0e6));
            });
        }
    });
}

fn draw_selected_mass_inspector(
    snapshot: &UniverseSnapshot,
    selected: Option<usf::phenomenon::PhenomenonId>,
    scale: &str,
    session: &mut WorkbenchSession,
    ui: &mut egui::Ui,
) {
    ui.heading("Selection");
    let Some(id) = selected else {
        ui.label("Select a visible mass to inspect it.");
        return;
    };
    let Some(phenomenon) = snapshot.phenomena.iter().find(|item| item.id == id) else {
        ui.colored_label(egui::Color32::LIGHT_RED, format!("Phenomenon #{} is not in this snapshot.", id.get()));
        return;
    };
    ui.label(format!("{} · {}", phenomenon.name, phenomenon.kind));
    ui.monospace(format!("Phenomenon #{} · identity is read-only", id.get()));
    let Some(field) = snapshot.fields.iter().find(|field| field.id == "point-masses") else { return };
    let Some(entry) = field.entries.iter().find(|entry| entry.address == scale) else {
        ui.label("No PointMasses value exists at this scale.");
        return;
    };
    let mut value = entry.value.clone();
    let InspectableValue::Sequence(items) = &mut value else { return };
    let Some(InspectableValue::Record { fields, .. }) = items.iter_mut().find(|item| {
        matches!(item, InspectableValue::Record { fields, .. } if fields.iter().any(|(name, value)| name == "phenomenon" && matches!(value, InspectableValue::PhenomenonRef(item_id) if *item_id == id)))
    }) else {
        ui.label("This Phenomenon has no point-mass value at the selected scale.");
        return;
    };
    let mut changed = false;
    for (name, value) in fields {
        match (name.as_str(), value) {
            ("mass", InspectableValue::Scalar(mass)) => {
                ui.horizontal(|ui| {
                    ui.label("Mass");
                    changed |= ui.add(egui::DragValue::new(mass).speed(0.01).range(0.000001..=1.0e12).max_decimals(6)).changed();
                });
            }
            ("position", InspectableValue::Vector(vector)) => {
                ui.label("Position");
                draw_vector_editor(vector, &mut changed, ui);
            }
            ("velocity", InspectableValue::Vector(vector)) => {
                ui.label("Velocity");
                draw_vector_editor(vector, &mut changed, ui);
            }
            ("phenomenon", InspectableValue::PhenomenonRef(_)) => {}
            _ => {}
        }
    }
    if changed {
        let _ = session.apply(RuntimeCommand::SetFieldValue {
            field_id: field.id.clone(),
            address: entry.address.clone(),
            value,
        });
    }
}

fn draw_vector_editor(values: &mut [f64], changed: &mut bool, ui: &mut egui::Ui) {
    ui.horizontal(|ui| {
        for (axis, value) in ["X", "Y", "Z"].into_iter().zip(values.iter_mut()) {
            ui.label(axis);
            *changed |= ui.add(egui::DragValue::new(value).speed(0.01).max_decimals(5)).changed();
        }
    });
}

fn draw_sample_inspector(snapshot: &UniverseSnapshot, ui: &mut egui::Ui) {
    ui.heading("Computed gravity field");
    if let Some(center) = snapshot.computed_field_samples.iter().find(|sample| sample.probe_id.is_none()) {
        ui.label(&center.description);
        ui.label(format!("Center at {:?}", center.location));
        draw_sample_result(&center.result, ui);
    } else {
        ui.label("No center sample is available.");
    }
    let errors: Vec<_> = snapshot.computed_field_samples.iter().filter(|sample| sample.probe_id.is_some() && sample.result.is_err()).collect();
    if !errors.is_empty() {
        ui.collapsing(format!("{} failed field probes", errors.len()), |ui| {
            for sample in errors {
                ui.group(|ui| {
                    ui.label(format!("Probe {} at {:?}", sample.probe_id.unwrap_or_default(), sample.location));
                    draw_sample_result(&sample.result, ui);
                });
            }
        });
    }
}

fn draw_scales(snapshot: &UniverseSnapshot, observation: &ObservationContext, ui: &mut egui::Ui) {
    ui.label("Scales exposed by this runtime observation.");
    for scale in &snapshot.scales {
        let selected = observation.scale.as_deref() == Some(scale.as_str());
        ui.horizontal(|ui| {
            ui.label(if selected { "●" } else { "○" });
            ui.monospace(scale);
        });
    }
}

fn draw_fields(snapshot: &UniverseSnapshot, session: &mut WorkbenchSession, ui: &mut egui::Ui) {
    if snapshot.fields.is_empty() {
        ui.label("No fields are exposed by this Universe snapshot.");
    }
    for field in &snapshot.fields {
        ui.collapsing(format!("{} · {} → {}", field.name, field.address_type, field.value_type), |ui| {
            ui.label(format!("Field ID: {}", field.id));
            for entry in &field.entries {
                ui.group(|ui| {
                    ui.label(format!("Address: {}", entry.address));
                    let mut value = entry.value.clone();
                    if edit_value(&mut value, &field.id, &entry.address, &mut Vec::new(), session, ui) {
                        let _ = session.apply(RuntimeCommand::SetFieldValue {
                            field_id: field.id.clone(),
                            address: entry.address.clone(),
                            value,
                        });
                    }
                });
            }
        });
    }
    for sample in &snapshot.computed_field_samples {
        ui.collapsing(format!("Computed · {}", sample.field_name), |ui| {
            ui.label(format!("Source field: {} · {}", sample.source_field_id, sample.field_id));
            ui.label(&sample.description);
            ui.label(format!("Address: {} · Location: {:?}", sample.address, sample.location));
            draw_sample_result(&sample.result, ui);
        });
    }
}

fn edit_value(
    value: &mut InspectableValue,
    field_id: &str,
    address: &str,
    path: &mut Vec<usize>,
    session: &mut WorkbenchSession,
    ui: &mut egui::Ui,
) -> bool {
    match value {
        InspectableValue::Scalar(value) => ui
            .add(egui::DragValue::new(value).speed(0.01).max_decimals(9))
            .changed(),
        InspectableValue::Vector(values) => {
            let mut changed = false;
            for (index, component) in values.iter_mut().enumerate() {
                ui.horizontal(|ui| {
                    ui.label(format!("[{index}]"));
                    changed |= ui
                        .add(egui::DragValue::new(component).speed(0.01).max_decimals(9))
                        .changed();
                });
            }
            changed
        }
        InspectableValue::Record { type_name, fields } => {
            let mut changed = false;
            ui.strong(type_name.as_str());
            for (name, value) in fields {
                ui.horizontal(|ui| {
                    ui.label(format!("{name}:"));
                    changed |= edit_value(value, field_id, address, path, session, ui);
                });
            }
            changed
        }
        InspectableValue::Sequence(values) => {
            let mut changed = false;
            let mut removed_indices = Vec::new();
            for (index, value) in values.iter_mut().enumerate() {
                ui.collapsing(format!("[{index}]"), |ui| {
                    if ui.button("Duplicate item").clicked() {
                        let mut item_path = path.clone();
                        item_path.push(index);
                        let _ = session.apply(RuntimeCommand::DuplicateSequenceItem {
                            field_id: field_id.into(),
                            address: address.into(),
                            path: item_path,
                        });
                    }
                    if ui.button("Remove item").clicked() {
                        removed_indices.push(index);
                    }
                    path.push(index);
                    changed |= edit_value(value, field_id, address, path, session, ui);
                    path.pop();
                });
            }
            if !removed_indices.is_empty() {
                let mut index = 0;
                values.retain(|_| {
                    let keep = !removed_indices.contains(&index);
                    index += 1;
                    keep
                });
                changed = true;
            }
            changed
        }
        InspectableValue::Text(value) => {
            ui.label(value.as_str());
            false
        }
        InspectableValue::PhenomenonRef(id) => { ui.label(format!("Phenomenon #{}", id.get())); false }
        InspectableValue::Opaque { type_name, summary } => {
            ui.label(format!("{type_name}: {summary}"));
            false
        }
    }
}

fn draw_phenomena(snapshot: &UniverseSnapshot, observation: &mut ObservationContext, ui: &mut egui::Ui) {
    if snapshot.phenomena.is_empty() {
        ui.label("No Phenomena are exposed by this Universe snapshot.");
    }
    for item in snapshot.phenomena.iter().filter(|item| item.parent_id.is_none()) {
        draw_phenomenon(
            item.id,
            &snapshot.phenomena,
            &mut observation.selected_phenomenon,
            ui,
            0,
        );
    }
}

fn draw_phenomenon(
    id: usf::phenomenon::PhenomenonId,
    all: &[usf::runtime::PhenomenonSnapshot],
    selected: &mut Option<usf::phenomenon::PhenomenonId>,
    ui: &mut egui::Ui,
    depth: usize,
) {
    let Some(item) = all.iter().find(|item| item.id == id) else { return };
    let response = ui.horizontal(|ui| {
        ui.add_space(depth as f32 * 14.0);
        ui.selectable_label(
            *selected == Some(item.id),
            format!("{} · {} · #{}", item.name, item.kind, item.id.get()),
        )
    });
    if response.inner.clicked() {
        *selected = Some(item.id);
    }
    for child in all.iter().filter(|child| child.parent_id == Some(item.id)) {
        draw_phenomenon(child.id, all, selected, ui, depth + 1);
    }
}

fn draw_value(value: &InspectableValue, ui: &mut egui::Ui) {
    match value {
        InspectableValue::Scalar(value) => { ui.monospace(format!("{value:.9}")); }
        InspectableValue::Vector(values) => { ui.monospace(format!("{values:?}")); }
        InspectableValue::Text(value) => { ui.label(value); }
        InspectableValue::PhenomenonRef(id) => { ui.label(format!("Phenomenon #{}", id.get())); }
        InspectableValue::Opaque { type_name, summary } => { ui.label(format!("{type_name}: {summary}")); }
        InspectableValue::Record { type_name, fields } => {
            ui.strong(type_name);
            for (name, value) in fields {
                ui.horizontal(|ui| { ui.label(format!("{name}:")); draw_value(value, ui); });
            }
        }
        InspectableValue::Sequence(values) => {
            for (index, value) in values.iter().enumerate() {
                ui.collapsing(format!("[{index}]"), |ui| draw_value(value, ui));
            }
        }
    }
}

fn draw_sample_result(result: &Result<InspectableValue, String>, ui: &mut egui::Ui) {
    match result {
        Ok(value) => draw_value(value, ui),
        Err(error) => { ui.colored_label(egui::Color32::LIGHT_RED, format!("Sample failed: {error}")); }
    }
}
