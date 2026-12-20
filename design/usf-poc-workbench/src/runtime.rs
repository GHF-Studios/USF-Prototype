use eframe::egui;
use std::time::{Duration, Instant};

const UPDATE_INTERVAL: Duration = Duration::from_millis(10);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WorkbenchPage {
    Universe,
    Definition,
    Scales,
    Fields,
    Phenomena,
    SemanticState,
}

impl WorkbenchPage {
    fn label(self) -> &'static str {
        match self {
            Self::Universe => "Universe",
            Self::Definition => "Definition / Kernels",
            Self::Scales => "Scales",
            Self::Fields => "Fields",
            Self::Phenomena => "Phenomena",
            Self::SemanticState => "Semantic state",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
/// Workbench-local view. This is not Universe state.
pub struct RuntimeView {
    /// Scale selected for this view; a POC adapter may use the same scale as a field address.
    pub scale: i32,
    pub position: [f64; 3],
    pub radius: f64,
    pub selected_phenomenon: Option<u64>,
}

impl Default for RuntimeView {
    fn default() -> Self {
        Self {
            scale: 0,
            position: [0.0; 3],
            radius: 2.0,
            selected_phenomenon: None,
        }
    }
}

/// Owned display copy. Phenomenon parent links supplied here must form a forest with unique IDs.
#[derive(Clone, Debug, PartialEq)]
pub struct WorkbenchSnapshot {
    /// Recorded run context; this demo does not use it to generate state.
    pub seed: u64,
    pub update_count: u64,
    pub status: String,
    pub scales: Vec<i32>,
    pub fields: Vec<FieldSnapshot>,
    pub phenomena: Vec<PhenomenonSnapshot>,
    pub computed_field_samples: Vec<ComputedFieldSample>,
    pub compiled_composition: Vec<CompiledNodeSnapshot>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CompiledNodeSnapshot {
    pub id: String,
    pub unit: String,
    pub variant: Option<String>,
    pub callable: String,
    pub inputs: Vec<CompiledInputSnapshot>,
    pub fields: Vec<CompiledFieldUseSnapshot>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CompiledInputSnapshot {
    pub port: String,
    pub value_type: String,
    pub source_node: String,
    pub source_port: String,
    pub transfer: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CompiledFieldUseSnapshot {
    pub binding_id: String,
    pub port: String,
    pub value_type: String,
    pub address_type: String,
    pub rust_key_type: String,
    pub access: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct FieldSnapshot {
    pub id: String,
    pub name: String,
    pub address_type: String,
    pub value_type: String,
    pub entries: Vec<FieldEntrySnapshot>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct FieldEntrySnapshot {
    pub address: FieldAddress,
    pub value: InspectableValue,
}

#[derive(Clone, Debug, PartialEq)]
pub enum FieldAddress {
    Scale(i32),
}

#[derive(Clone, Debug, PartialEq)]
#[allow(dead_code)] // Opaque and textual values allow explicit future adapter projections.
pub enum InspectableValue {
    Scalar(f64),
    Vector3([f64; 3]),
    Text(String),
    PhenomenonRef(u64),
    Record {
        type_name: String,
        fields: Vec<(String, InspectableValue)>,
    },
    Sequence(Vec<InspectableValue>),
    Opaque {
        type_name: String,
        summary: String,
    },
}

#[derive(Clone, Debug, PartialEq)]
/// A presentation hierarchy relation, not a generative-parent rule.
pub struct PhenomenonSnapshot {
    pub id: u64,
    pub name: String,
    pub kind: String,
    pub parent_id: Option<u64>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ComputedFieldSample {
    pub field_id: String,
    pub source_field_id: String,
    pub field_name: String,
    pub description: String,
    pub address: FieldAddress,
    pub location: [f64; 3],
    pub value: InspectableValue,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WorkbenchCommand {
    Step,
    Reset,
}

pub trait WorkbenchBackend: 'static {
    fn snapshot(&self, view: &RuntimeView) -> WorkbenchSnapshot;
    fn apply(&mut self, command: WorkbenchCommand);
}

/// POC-specific egui extensions. Shared Fields and Phenomena pages use snapshots.
pub trait EguiWorkbenchContent: WorkbenchBackend {
    fn draw_page(
        &mut self,
        page: WorkbenchPage,
        snapshot: &WorkbenchSnapshot,
        view: &mut RuntimeView,
        ui: &mut egui::Ui,
    );
    fn draw_phenomena_actions(
        &mut self,
        _snapshot: &WorkbenchSnapshot,
        _view: &mut RuntimeView,
        _ui: &mut egui::Ui,
    ) -> bool {
        false
    }
    fn draw_inspector(
        &mut self,
        snapshot: &WorkbenchSnapshot,
        view: &mut RuntimeView,
        ui: &mut egui::Ui,
    );
}

pub struct WorkbenchApp<B: EguiWorkbenchContent> {
    backend: B,
    page: WorkbenchPage,
    view: RuntimeView,
    running: bool,
    next_update: Instant,
}

impl<B: EguiWorkbenchContent> WorkbenchApp<B> {
    pub fn new(backend: B) -> Self {
        Self {
            backend,
            page: WorkbenchPage::Universe,
            view: RuntimeView::default(),
            running: false,
            next_update: Instant::now() + UPDATE_INTERVAL,
        }
    }
}

pub fn run_native<B: EguiWorkbenchContent>(title: &'static str, backend: B) -> eframe::Result {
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
        Box::new(move |_| Ok(Box::new(WorkbenchApp::new(backend)))),
    )
}

impl<B: EguiWorkbenchContent> eframe::App for WorkbenchApp<B> {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let context = ui.ctx().clone();
        let view_at_frame_start = self.view;
        let snapshot = self.backend.snapshot(&self.view);
        let mut step_requested = false;
        let mut reset_requested = false;
        let mut run_state_changed = false;

        egui::Panel::top("workbench_header").show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.heading("USF Runtime Workbench");
                ui.separator();
                ui.label(format!(
                    "Run seed {} (recorded only) · Update {}",
                    snapshot.seed, snapshot.update_count
                ));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("Reset").clicked() {
                        reset_requested = true;
                    }
                    if ui.button("Step").clicked() {
                        step_requested = true;
                    }
                    if ui
                        .button(if self.running { "Pause" } else { "Run" })
                        .clicked()
                    {
                        self.running = !self.running;
                        run_state_changed = true;
                        if self.running {
                            self.next_update = Instant::now() + UPDATE_INTERVAL;
                        }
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
                for page in [
                    WorkbenchPage::Universe,
                    WorkbenchPage::Definition,
                    WorkbenchPage::Scales,
                    WorkbenchPage::Fields,
                    WorkbenchPage::Phenomena,
                    WorkbenchPage::SemanticState,
                ] {
                    if ui
                        .selectable_label(self.page == page, page.label())
                        .clicked()
                    {
                        self.page = page;
                    }
                }
                ui.add_space(12.0);
                ui.label("This view observes a running Universe.");
            });

        egui::Panel::right("workbench_inspector")
            .default_size(340.0)
            .resizable(true)
            .show(ui, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| {
                    draw_computed_field_inspector(&snapshot, ui);
                    ui.separator();
                    self.backend.draw_inspector(&snapshot, &mut self.view, ui);
                });
            });

        egui::Panel::top("workbench_workspace_title")
            .resizable(false)
            .show(ui, |ui| {
                ui.heading(self.page.label());
            });
        let mut content_changed = false;
        egui::ScrollArea::vertical()
            .id_salt(("workbench_workspace_content", self.page.label()))
            .auto_shrink([false, false])
            .show(ui, |ui| {
                content_changed = match self.page {
                    WorkbenchPage::Scales => {
                        draw_scales(&snapshot, &mut self.view, ui);
                        false
                    }
                    WorkbenchPage::Fields => {
                        draw_fields(&snapshot, self.view.scale, ui);
                        false
                    }
                    WorkbenchPage::Phenomena => {
                        draw_phenomena(&snapshot.phenomena, &mut self.view, ui);
                        self.backend
                            .draw_phenomena_actions(&snapshot, &mut self.view, ui)
                    }
                    page => {
                        self.backend.draw_page(page, &snapshot, &mut self.view, ui);
                        false
                    }
                };
            });

        if reset_requested {
            self.backend.apply(WorkbenchCommand::Reset);
            self.running = false;
        } else if step_requested {
            self.backend.apply(WorkbenchCommand::Step);
        } else if self.running && Instant::now() >= self.next_update {
            self.backend.apply(WorkbenchCommand::Step);
            self.next_update = Instant::now() + UPDATE_INTERVAL;
        }

        if content_changed
            || self.view != view_at_frame_start
            || step_requested
            || reset_requested
            || run_state_changed
        {
            context.request_repaint();
        }
        if self.running {
            context
                .request_repaint_after(self.next_update.saturating_duration_since(Instant::now()));
        }
    }
}

fn draw_scales(snapshot: &WorkbenchSnapshot, view: &mut RuntimeView, ui: &mut egui::Ui) {
    ui.label("Configured structural scale indices for this runtime adapter.");
    ui.horizontal_wrapped(|ui| {
        for scale in &snapshot.scales {
            if ui
                .selectable_label(view.scale == *scale, scale.to_string())
                .clicked()
            {
                view.scale = *scale;
            }
        }
    });
    ui.add_space(8.0);
    for field in &snapshot.fields {
        let has_value = field.entries.iter().any(
            |entry| matches!(&entry.address, FieldAddress::Scale(scale) if *scale == view.scale),
        );
        ui.label(format!(
            "{}: {} at Scale {}",
            field.name,
            if has_value {
                "stored value"
            } else {
                "no stored value"
            },
            view.scale
        ));
    }
}

fn draw_phenomena(phenomena: &[PhenomenonSnapshot], view: &mut RuntimeView, ui: &mut egui::Ui) {
    ui.label("Phenomena declared by this runtime adapter");
    for root in phenomena.iter().filter(|item| item.parent_id.is_none()) {
        draw_phenomenon(root, phenomena, view, ui, 0);
    }
}

fn draw_phenomenon(
    phenomenon: &PhenomenonSnapshot,
    all: &[PhenomenonSnapshot],
    view: &mut RuntimeView,
    ui: &mut egui::Ui,
    depth: usize,
) {
    let response = ui.selectable_label(
        view.selected_phenomenon == Some(phenomenon.id),
        format!("{} · {}", phenomenon.name, phenomenon.kind),
    );
    if response.clicked() {
        view.selected_phenomenon = Some(phenomenon.id);
    }
    for child in all
        .iter()
        .filter(|child| child.parent_id == Some(phenomenon.id))
    {
        ui.indent((phenomenon.id, depth), |ui| {
            draw_phenomenon(child, all, view, ui, depth + 1);
        });
    }
}

fn draw_fields(snapshot: &WorkbenchSnapshot, selected_scale: i32, ui: &mut egui::Ui) {
    ui.label("Stored values are shown separately from their field addresses.");
    for field in &snapshot.fields {
        ui.collapsing(
            format!("{} · {} -> {}", field.name, field.address_type, field.value_type),
            |ui| {
                for entry in field.entries.iter().filter(|entry| {
                    matches!(&entry.address, FieldAddress::Scale(scale) if *scale == selected_scale)
                }) {
                    ui.label(format!("Address: {}", address_label(&entry.address)));
                    draw_value(&entry.value, ui);
                }
                if field.entries.iter().all(|entry| {
                    !matches!(&entry.address, FieldAddress::Scale(scale) if *scale == selected_scale)
                }) {
                    ui.label("No stored value at the selected scale.");
                }
            },
        );
    }
    for sample in &snapshot.computed_field_samples {
        ui.add_space(10.0);
        let source = snapshot
            .fields
            .iter()
            .find(|field| field.id == sample.source_field_id)
            .map(|field| field.name.as_str())
            .unwrap_or(sample.source_field_id.as_str());
        ui.collapsing(
            format!(
                "Computed field · {} · sample from {source}",
                sample.field_name
            ),
            |ui| {
                ui.label(&sample.description);
                ui.label(format!("Sample location: {:?}", sample.location));
                draw_value(&sample.value, ui);
            },
        );
    }
}

fn address_label(address: &FieldAddress) -> String {
    match address {
        FieldAddress::Scale(scale) => format!("Scale {scale}"),
    }
}

fn draw_value(value: &InspectableValue, ui: &mut egui::Ui) {
    match value {
        InspectableValue::Scalar(value) => {
            ui.label(format!("{value:.9}"));
        }
        InspectableValue::Vector3(value) => {
            ui.label(format!(
                "[{:.9}, {:.9}, {:.9}]",
                value[0], value[1], value[2]
            ));
        }
        InspectableValue::Text(value) => {
            ui.label(value);
        }
        InspectableValue::PhenomenonRef(id) => {
            ui.label(format!("Phenomenon #{id}"));
        }
        InspectableValue::Opaque { type_name, summary } => {
            ui.label(format!("{type_name}: {summary}"));
        }
        InspectableValue::Record { type_name, fields } => {
            ui.label(type_name);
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

fn draw_computed_field_inspector(snapshot: &WorkbenchSnapshot, ui: &mut egui::Ui) {
    ui.heading("Computed field at viewpoint");
    if snapshot.computed_field_samples.is_empty() {
        ui.label("No computed-field sample at this scale and location.");
        return;
    }

    for sample in &snapshot.computed_field_samples {
        ui.label(&sample.field_name);
        ui.label(&sample.description);
        ui.label(computed_field_sample_location(sample));
        draw_value(&sample.value, ui);
        ui.add_space(6.0);
    }
}

fn computed_field_sample_location(sample: &ComputedFieldSample) -> String {
    format!(
        "{} · [{:.6}, {:.6}, {:.6}]",
        address_label(&sample.address),
        sample.location[0],
        sample.location[1],
        sample.location[2]
    )
}

#[cfg(test)]
mod tests {
    use super::{
        computed_field_sample_location, ComputedFieldSample, FieldAddress, InspectableValue,
    };

    #[test]
    fn computed_field_inspector_location_includes_scale_and_all_three_coordinates() {
        let sample = ComputedFieldSample {
            field_id: "gravity".into(),
            source_field_id: "point_masses".into(),
            field_name: "Gravitational acceleration".into(),
            description: "Sampled from current masses".into(),
            address: FieldAddress::Scale(0),
            location: [1.25, -2.0, 0.5],
            value: InspectableValue::Vector3([3.0, -4.25, 0.125]),
        };

        assert_eq!(
            computed_field_sample_location(&sample),
            "Scale 0 · [1.250000, -2.000000, 0.500000]"
        );
    }
}
