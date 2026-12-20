use crate::session::WorkbenchSession;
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
}

impl WorkbenchApp {
    pub fn new(session: WorkbenchSession) -> Self {
        Self {
            session,
            page: Page::Universe,
            running: false,
            next_update: Instant::now() + UPDATE_INTERVAL,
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

        egui::Panel::top("workbench_header").show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.heading("USF Runtime Workbench");
                ui.separator();
                ui.label(format!("Seed {} · Update {}", snapshot.seed, snapshot.update_count));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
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
                for page in [Page::Universe, Page::Scales, Page::Fields, Page::Phenomena, Page::SemanticState] {
                    if ui.selectable_label(self.page == page, page.label()).clicked() {
                        self.page = page;
                    }
                }
            });

        egui::Panel::right("workbench_observation")
            .default_size(340.0)
            .resizable(true)
            .show(ui, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| {
                    draw_observation_controls(self.session.context_mut(), ui);
                    ui.separator();
                    ui.heading("Computed field samples");
                    if snapshot.computed_field_samples.is_empty() {
                        ui.label("No computed field samples in this observation.");
                    }
                    for sample in &snapshot.computed_field_samples {
                        ui.group(|ui| {
                            ui.strong(&sample.field_name);
                            ui.label(&sample.description);
                            ui.label(format!("{} at {:?}", sample.address, sample.location));
                            draw_value(&sample.value, ui);
                        });
                    }
                });
            });

        egui::CentralPanel::default().show(ui, |ui| {
            ui.heading(self.page.label());
            ui.separator();
            egui::ScrollArea::vertical().show(ui, |ui| match self.page {
                Page::Universe => draw_universe(&snapshot, ui),
                Page::Scales => draw_scales(&snapshot, self.session.context(), ui),
                Page::Fields => draw_fields(&snapshot, &mut self.session, ui),
                Page::Phenomena => draw_phenomena(&snapshot, self.session.context_mut(), ui),
                Page::SemanticState => {
                    ui.label("Semantic state is not projected by this Universe snapshot.");
                }
            });
        });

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
    for (index, axis) in ["x", "y", "z"].into_iter().enumerate() {
        if observation.location.len() <= index {
            observation.location.resize(index + 1, 0.0);
        }
        ui.horizontal(|ui| {
            ui.label(axis);
            ui.add(egui::DragValue::new(&mut observation.location[index]).speed(0.01));
        });
    }
    ui.horizontal(|ui| {
        ui.label("Radius");
        ui.add(egui::DragValue::new(&mut observation.radius).speed(0.05));
    });
}

fn draw_universe(snapshot: &UniverseSnapshot, ui: &mut egui::Ui) {
    ui.label(format!("Status: {}", snapshot.status));
    ui.label(format!("{} scales · {} fields · {} Phenomena", snapshot.scales.len(), snapshot.fields.len(), snapshot.phenomena.len()));
    ui.add_space(12.0);
    ui.heading("Fields");
    for field in &snapshot.fields {
        ui.label(format!("{} · {} → {} · {} entries", field.name, field.address_type, field.value_type, field.entries.len()));
    }
    ui.add_space(12.0);
    ui.heading("Phenomena");
    for item in snapshot.phenomena.iter().filter(|item| item.parent_id.is_none()) {
        draw_phenomenon(item.id, &snapshot.phenomena, &mut None, ui, 0);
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
                        session.apply(RuntimeCommand::SetFieldValue {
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
            draw_value(&sample.value, ui);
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
                        session.apply(RuntimeCommand::DuplicateSequenceItem {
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
        InspectableValue::PhenomenonRef(id) => {
            let mut raw_id = id.get();
            let changed = ui
                .add(egui::DragValue::new(&mut raw_id).speed(1.0))
                .changed();
            if changed {
                *id = usf::phenomenon::PhenomenonId::new(raw_id);
            }
            changed
        }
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
