use crate::runtime_api::{
    DefinitionInventory, InspectableValue, ObservationContext, UniverseSnapshot,
};
use crate::{
    ui::pages::fields::FieldsPage,
    ui::pages::{phenomena::PhenomenaPage, scales::ScalesPage, semantic_state::SemanticStatePage},
    ui::selection::SelectionState,
    ui::session::WorkbenchSession,
    ui::viewport::{ProbeGridConfig, ProbeLayout, ProbePlane, ViewState},
    ui::viewport_ui::{self, ViewportUiState},
    ui::visualization::providers::ProviderId,
    ui::workspace_layout::WorkspaceLayoutState,
};
use eframe::egui;
use std::time::{Duration, Instant};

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
    inventory: DefinitionInventory,
    session: WorkbenchSession,
    page: Page,
    running: bool,
    next_update: Instant,
    viewport: ViewState,
    probe_grid: ProbeGridConfig,
    viewport_ui: ViewportUiState,
    fields_page: FieldsPage,
    scales_page: ScalesPage,
    phenomena_page: PhenomenaPage,
    semantic_state_page: SemanticStatePage,
    workspace_layout: WorkspaceLayoutState,
    selection: SelectionState,
}

impl WorkbenchApp {
    pub fn new(session: WorkbenchSession, inventory: DefinitionInventory) -> Self {
        Self {
            inventory,
            session,
            page: Page::Universe,
            running: false,
            next_update: Instant::now() + UPDATE_INTERVAL,
            viewport: ViewState::default(),
            probe_grid: ProbeGridConfig::default(),
            viewport_ui: ViewportUiState::default(),
            fields_page: FieldsPage::default(),
            scales_page: ScalesPage::default(),
            phenomena_page: PhenomenaPage::default(),
            semantic_state_page: SemanticStatePage::default(),
            workspace_layout: WorkspaceLayoutState::default(),
            selection: SelectionState::default(),
        }
    }
}

pub fn run_native(
    title: &'static str,
    session: WorkbenchSession,
    inventory: DefinitionInventory,
) -> eframe::Result {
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
        Box::new(move |_| Ok(Box::new(WorkbenchApp::new(session, inventory)))),
    )
}

impl eframe::App for WorkbenchApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let _ = self.draw_ui(ui);
    }
}

impl WorkbenchApp {
    fn draw_ui(&mut self, ui: &mut egui::Ui) -> Option<viewport_ui::ViewportOutput> {
        let context = ui.ctx().clone();
        let previous_probe_demand =
            needs_field_probe_lattice(self.page, &self.viewport, &self.fields_page);
        if context_wants_clear(&context) {
            self.selection.clear();
        }
        self.selection.reconcile(
            &self
                .session
                .observe()
                .phenomena
                .iter()
                .map(|item| item.id)
                .collect::<Vec<_>>(),
        );
        self.session.context_mut().selected_phenomenon = self.selection.focused();
        self.session.context_mut().field_probes = if previous_probe_demand {
            self.probe_grid.probes()
        } else {
            Vec::new()
        };
        let snapshot = self.session.observe();
        let previous_observation = self.session.context().clone();
        let previous_probe_grid = self.probe_grid.clone();
        let mut step = false;
        let mut reset = false;
        let mut run_toggled = false;
        let mut pending_edit = None;
        let mut viewport_output = None;
        let mut pending_commands = Vec::new();

        egui::Panel::top("workbench_header").show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.heading("USF Runtime Workbench");
                ui.separator();
                ui.label(format!(
                    "Seed {} · Update {}",
                    snapshot.seed, snapshot.update_count
                ));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.add_enabled_ui(!self.viewport_ui.is_translating(), |ui| {
                        reset = ui.button("Reset").clicked();
                        step = ui.button("Step").clicked();
                        if ui
                            .button(if self.running { "Pause" } else { "Run" })
                            .clicked()
                        {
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
                    for page in [
                        Page::Universe,
                        Page::Scales,
                        Page::Fields,
                        Page::Phenomena,
                        Page::SemanticState,
                    ] {
                        if ui
                            .selectable_label(self.page == page, page.label())
                            .clicked()
                        {
                            self.page = page;
                        }
                    }
                });
            });

        egui::CentralPanel::default().show(ui, |ui| match self.page {
            Page::Universe => {
                let panes = self
                    .workspace_layout
                    .allocate(ui.available_rect_before_wrap());
                self.workspace_layout.interact(ui, &panes);
                if let Some(rect) = panes.browse {
                    ui.scope_builder(egui::UiBuilder::new().max_rect(rect), |ui| {
                        draw_universe_browse(
                            &snapshot,
                            self.session.context_mut(),
                            &mut self.selection,
                            ui,
                        );
                    });
                }
                ui.scope_builder(egui::UiBuilder::new().max_rect(panes.view), |ui| {
                    ui.set_min_size(panes.view.size());
                    ui.horizontal(|ui| {
                        ui.menu_button("Workspace panes", |ui| {
                            ui.checkbox(&mut self.workspace_layout.browse_visible, "Browse");
                            ui.checkbox(&mut self.workspace_layout.inspect_visible, "Inspect");
                        });
                        ui.menu_button("Observation", |ui| {
                            draw_observation_location_controls(self.session.context_mut(), ui);
                        });
                        ui.menu_button("Camera", |ui| draw_view_controls(&mut self.viewport, ui));
                        ui.menu_button("Field samples", |ui| {
                            draw_probe_controls(&mut self.probe_grid, ui)
                        });
                    });
                    let mut output = viewport_ui::draw(
                        ui,
                        &mut self.viewport,
                        self.session.context_mut(),
                        &snapshot,
                        &mut self.viewport_ui,
                        &mut self.running,
                    );
                    pending_edit = output.pending_edit.take();
                    viewport_output = Some(output);
                });
                if let Some(rect) = panes.inspector {
                    ui.scope_builder(egui::UiBuilder::new().max_rect(rect), |ui| {
                        egui::ScrollArea::vertical().show(ui, |ui| {
                            let selected = self.session.context().selected_phenomenon;
                            draw_selected_phenomenon_inspector(
                                &self.inventory,
                                &snapshot,
                                selected,
                                &mut self.session,
                                ui,
                            );
                            ui.separator();
                            draw_sample_inspector(&snapshot, ui);
                        });
                    });
                }
            }
            Page::Scales => {
                self.scales_page.draw(
                    ui,
                    &snapshot,
                    self.session.context_mut(),
                    &mut self.workspace_layout,
                );
            }
            Page::Fields => {
                pending_commands = self.fields_page.draw(
                    ui,
                    &self.inventory,
                    &snapshot,
                    &previous_observation,
                    &mut self.workspace_layout,
                );
            }
            Page::Phenomena => {
                pending_commands = self.phenomena_page.draw(
                    ui,
                    &self.inventory,
                    &snapshot,
                    self.session.context_mut(),
                    &mut self.selection,
                    &mut self.workspace_layout,
                );
            }
            Page::SemanticState => {
                ui.heading(self.page.label());
                ui.separator();
                pending_edit = self
                    .semantic_state_page
                    .draw(
                        ui,
                        &self.inventory,
                        &snapshot,
                        self.session.context_mut(),
                        &mut self.workspace_layout,
                    )
                    .map(|command| viewport_ui::PendingEdit {
                        command,
                        resume_after_success: false,
                    });
            }
        });

        if !pending_commands.is_empty() {
            let results = pending_commands
                .into_iter()
                .map(|command| self.session.apply(command))
                .collect::<Vec<_>>();
            if self.page == Page::Fields {
                self.fields_page.record_apply_results(results);
            }
        }

        if let Some(edit) = pending_edit {
            let result = self.session.apply(edit.command);
            if self.page == Page::SemanticState {
                self.semantic_state_page.record_apply_result(result);
            }
            if edit.resume_after_success {
                self.running = true;
                self.next_update = Instant::now() + UPDATE_INTERVAL;
            }
        }

        // Viewport picks and the Universe hierarchy remain single-focus gestures;
        // mirror them into the workbench selection without changing Core's contract.
        if self.session.context().selected_phenomenon != self.selection.focused() {
            let focused = self.session.context().selected_phenomenon;
            self.selection.focus_only(focused);
        }

        if reset {
            self.session.reset();
            self.running = false;
        } else if step || (self.running && Instant::now() >= self.next_update) {
            self.session.step();
            self.next_update = Instant::now() + UPDATE_INTERVAL;
        }
        if *self.session.context() != previous_observation
            || self.probe_grid != previous_probe_grid
            || needs_field_probe_lattice(self.page, &self.viewport, &self.fields_page)
                != previous_probe_demand
            || step
            || reset
            || run_toggled
        {
            context.request_repaint();
        }
        if self.running {
            context
                .request_repaint_after(self.next_update.saturating_duration_since(Instant::now()));
        }
        viewport_output
    }
}

fn context_wants_clear(context: &egui::Context) -> bool {
    !context.egui_wants_keyboard_input()
        && context.input(|input| input.key_pressed(egui::Key::Escape))
}

fn needs_field_probe_lattice(page: Page, viewport: &ViewState, fields_page: &FieldsPage) -> bool {
    match page {
        Page::Universe => viewport.instances.iter().any(|instance| {
            instance.visible
                && matches!(
                    instance.provider.id,
                    ProviderId::ComputedVectors
                        | ProviderId::ComputedScalars
                        | ProviderId::ComputedMagnitude
                )
        }),
        Page::Fields => fields_page.needs_probe_lattice(),
        Page::Scales | Page::Phenomena | Page::SemanticState => false,
    }
}

fn draw_observation_location_controls(observation: &mut ObservationContext, ui: &mut egui::Ui) {
    ui.strong("World-space sample location");
    ui.label("World coordinates, separate from the camera and probe lattice.");
    for (index, axis) in ["X", "Y", "Z"].into_iter().enumerate() {
        if observation.location.len() <= index {
            observation.location.resize(index + 1, 0.0);
        }
        ui.horizontal(|ui| {
            ui.label(axis);
            ui.add(
                egui::DragValue::new(&mut observation.location[index])
                    .speed(0.05)
                    .max_decimals(4),
            );
        });
    }
}

fn draw_universe_browse(
    snapshot: &UniverseSnapshot,
    observation: &mut ObservationContext,
    selection: &mut SelectionState,
    ui: &mut egui::Ui,
) {
    egui::ScrollArea::vertical().show(ui, |ui| {
        ui.heading("Universe");
        ui.separator();
        ui.label("Scale");
        egui::ComboBox::from_id_salt("universe_scale")
            .selected_text(observation.scale.as_deref().unwrap_or("0"))
            .show_ui(ui, |ui| {
                for scale in &snapshot.scales {
                    ui.selectable_value(&mut observation.scale, Some(scale.clone()), scale);
                }
            });
        ui.separator();
        ui.horizontal(|ui| {
            ui.heading("Phenomena");
            ui.label(format!("{} selected", selection.summary().count));
            if ui.small_button("Clear").clicked() {
                selection.clear();
                observation.selected_phenomenon = None;
            }
        });
        let displayed = snapshot
            .phenomena
            .iter()
            .map(|phenomenon| phenomenon.id)
            .collect::<Vec<_>>();
        for phenomenon in &snapshot.phenomena {
            if ui
                .selectable_label(
                    selection.contains(phenomenon.id),
                    format!("{} · {}", phenomenon.name, phenomenon.kind),
                )
                .clicked()
            {
                let modifiers = ui.input(|input| input.modifiers);
                if modifiers.shift {
                    selection.extend_range(phenomenon.id, &displayed);
                } else if modifiers.command || modifiers.ctrl {
                    selection.toggle(phenomenon.id);
                } else {
                    selection.select_only(phenomenon.id);
                }
                observation.selected_phenomenon = selection.focused();
            }
        }
    });
}

fn draw_view_controls(view: &mut ViewState, ui: &mut egui::Ui) {
    ui.collapsing("View position", |ui| {
        for (index, axis) in ["X", "Y", "Z"].into_iter().enumerate() {
            ui.horizontal(|ui| {
                ui.label(axis);
                ui.add(
                    egui::DragValue::new(&mut view.center[index])
                        .speed(0.05)
                        .max_decimals(5),
                );
            });
        }
        if view.mode == crate::ui::viewport::ViewMode::Perspective {
            ui.horizontal(|ui| {
                ui.label("Distance");
                ui.add(
                    egui::DragValue::new(&mut view.distance)
                        .speed(0.1)
                        .range(0.1..=1.0e6),
                );
            });
        } else {
            ui.horizontal(|ui| {
                ui.label("Half range");
                ui.add(
                    egui::DragValue::new(&mut view.range)
                        .speed(0.1)
                        .range(0.01..=1.0e6),
                );
            });
        }
    });
}

fn draw_probe_controls(config: &mut ProbeGridConfig, ui: &mut egui::Ui) {
    ui.collapsing("Field sample locations", |ui| {
        ui.label("World-space probe locations. Camera movement and panel size do not change them.");
        egui::ComboBox::from_id_salt("probe_layout")
            .selected_text(match config.layout {
                ProbeLayout::Volume => "3D volume",
                ProbeLayout::Plane(ProbePlane::Xy) => "XY plane",
                ProbeLayout::Plane(ProbePlane::Xz) => "XZ plane",
                ProbeLayout::Plane(ProbePlane::Yz) => "YZ plane",
            })
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut config.layout, ProbeLayout::Volume, "3D volume");
                ui.selectable_value(
                    &mut config.layout,
                    ProbeLayout::Plane(ProbePlane::Xy),
                    "XY plane",
                );
                ui.selectable_value(
                    &mut config.layout,
                    ProbeLayout::Plane(ProbePlane::Xz),
                    "XZ plane",
                );
                ui.selectable_value(
                    &mut config.layout,
                    ProbeLayout::Plane(ProbePlane::Yz),
                    "YZ plane",
                );
            });
        for (index, axis) in ["X", "Y", "Z"].into_iter().enumerate() {
            ui.horizontal(|ui| {
                ui.label(axis);
                ui.vertical(|ui| {
                    ui.horizontal(|ui| {
                        ui.label("center");
                        ui.add(
                            egui::DragValue::new(&mut config.center[index])
                                .speed(0.05)
                                .max_decimals(4),
                        );
                    });
                    let fixed_axis = match config.layout {
                        ProbeLayout::Plane(ProbePlane::Xy) => 2,
                        ProbeLayout::Plane(ProbePlane::Xz) => 1,
                        ProbeLayout::Plane(ProbePlane::Yz) => 0,
                        ProbeLayout::Volume => usize::MAX,
                    };
                    ui.add_enabled_ui(index != fixed_axis, |ui| {
                        ui.horizontal(|ui| {
                            ui.label("half extent");
                            ui.add(
                                egui::DragValue::new(&mut config.half_extent[index])
                                    .speed(0.05)
                                    .range(0.0..=1.0e9),
                            );
                        });
                        ui.horizontal(|ui| {
                            ui.label("steps");
                            ui.add(
                                egui::DragValue::new(&mut config.counts[index])
                                    .speed(0.1)
                                    .range(1..=15),
                            );
                        });
                    });
                });
            });
        }
        let count = config.probes().len();
        ui.weak(format!("{count} stable probe locations"));
    });
}

fn draw_selected_phenomenon_inspector(
    inventory: &DefinitionInventory,
    snapshot: &UniverseSnapshot,
    selected: Option<usf_core::phenomenon::PhenomenonId>,
    session: &mut WorkbenchSession,
    ui: &mut egui::Ui,
) {
    ui.heading("Selected Phenomenon");
    let Some(id) = selected else {
        ui.label("Select a Phenomenon to inspect it.");
        return;
    };
    let Some(phenomenon) = snapshot.phenomena.iter().find(|item| item.id == id) else {
        ui.colored_label(
            egui::Color32::LIGHT_RED,
            format!("Phenomenon #{} is not in this snapshot.", id.get()),
        );
        return;
    };
    let definition = phenomenon
        .type_id
        .as_deref()
        .and_then(|id| inventory.phenomenon_types.iter().find(|ty| ty.id == id));
    ui.label(format!(
        "{} · {}",
        phenomenon.name,
        definition.map_or(phenomenon.kind.as_str(), |ty| ty.name.as_str())
    ));
    ui.monospace(format!("Phenomenon #{} · identity is read-only", id.get()));
    for command in crate::ui::pages::phenomena::draw_property_controls(ui, phenomenon, definition) {
        let _ = session.apply(command);
    }
}

fn draw_sample_inspector(snapshot: &UniverseSnapshot, ui: &mut egui::Ui) {
    ui.heading("Computed fields");
    for center in snapshot
        .computed_field_samples
        .iter()
        .filter(|sample| sample.probe_id.is_none())
    {
        ui.strong(&center.field_name);
        ui.label(&center.description);
        ui.label(format!("Center at {:?}", center.location));
        draw_sample_result(&center.result, ui);
    }
    let errors: Vec<_> = snapshot
        .computed_field_samples
        .iter()
        .filter(|sample| sample.probe_id.is_some() && sample.result.is_err())
        .collect();
    if !errors.is_empty() {
        ui.collapsing(format!("{} failed field probes", errors.len()), |ui| {
            for sample in errors {
                ui.group(|ui| {
                    ui.label(format!(
                        "{} · Probe {} at {:?}",
                        sample.field_name,
                        sample.probe_id.unwrap_or_default(),
                        sample.location
                    ));
                    draw_sample_result(&sample.result, ui);
                });
            }
        });
    }
}

fn draw_value(value: &InspectableValue, ui: &mut egui::Ui) {
    match value {
        InspectableValue::Scalar(value) => {
            ui.monospace(format!("{value:.9}"));
        }
        InspectableValue::Vector(values) => {
            ui.monospace(format!("{values:?}"));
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

fn draw_sample_result(result: &Result<InspectableValue, String>, ui: &mut egui::Ui) {
    match result {
        Ok(value) => draw_value(value, ui),
        Err(error) => {
            ui.colored_label(egui::Color32::LIGHT_RED, format!("Sample failed: {error}"));
        }
    }
}
