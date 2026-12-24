use crate::runtime_api::{
    DefinitionInventory, InspectableValue, ObservationContext, UniverseSnapshot,
};
use crate::{
    ui::canvas_navigation,
    ui::pages::fields::FieldsPage,
    ui::pages::{phenomena::PhenomenaPage, scales::ScalesPage, semantic_state::SemanticStatePage},
    ui::selection::SelectionState,
    ui::session::WorkbenchSession,
    ui::viewport::{ProbeGridConfig, ProbeLayout, ProbePlane, ViewState},
    ui::viewport_ui::{self, ViewportUiState},
    ui::visualization::providers::ProviderId,
    ui::workspace_layout::{self as workspace_layout, WorkspaceLayoutState},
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
        let initial_snapshot = session.observe();
        let mut viewport = ViewState::default();
        viewport.instances =
            crate::ui::visualization::representations::default_world_instances(&initial_snapshot);
        let mut session = session;
        session.context_mut().location = viewport.observation_origin().to_vec();
        Self {
            inventory,
            session,
            page: Page::Universe,
            running: false,
            next_update: Instant::now() + UPDATE_INTERVAL,
            viewport,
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
        self.draw_ui(ui);
    }
}

impl WorkbenchApp {
    fn draw_ui(&mut self, ui: &mut egui::Ui) {
        let context = ui.ctx().clone();
        let selection_before_ui = self.session.context().selected_phenomenon;
        if self.page != Page::Universe {
            canvas_navigation::release_cursor(&context, &mut self.viewport);
        }
        if self.page != Page::Fields {
            self.fields_page.release_cursor(&context);
        }
        if self.page != Page::Phenomena {
            self.phenomena_page.release_cursor(&context);
        }
        if self.page != Page::SemanticState {
            self.semantic_state_page.release_cursor(&context);
        }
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
        let observer_position = std::array::from_fn(|axis| {
            self.session
                .context()
                .location
                .get(axis)
                .copied()
                .unwrap_or(0.0)
        });
        self.session.context_mut().field_probes = if previous_probe_demand {
            self.probe_grid.probes(observer_position)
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
            .default_size(54.0)
            .min_size(48.0)
            .resizable(false)
            .show(ui, |ui| {
                ui.vertical_centered(|ui| {
                    ui.add_space(4.0);
                    for page in [
                        Page::Universe,
                        Page::Scales,
                        Page::Fields,
                        Page::Phenomena,
                        Page::SemanticState,
                    ] {
                        let response = ui.add_enabled(
                            !self.viewport_ui.is_translating(),
                            egui::Button::selectable(self.page == page, "")
                                .min_size(egui::vec2(34.0, 34.0)),
                        );
                        paint_page_icon(
                            ui.painter(),
                            response.rect.shrink(8.0),
                            page,
                            ui.visuals().text_color(),
                        );
                        if response.on_hover_text(page.label()).clicked() {
                            self.page = page;
                        }
                    }
                });
            });

        egui::CentralPanel::default().show(ui, |ui| match self.page {
            Page::Universe => {
                let panes = self.workspace_layout.begin(ui);
                if let Some(rect) = panes.browse {
                    workspace_layout::show_pane(ui, rect, |ui| {
                        draw_universe_browse(
                            &snapshot,
                            self.session.context_mut(),
                            &mut self.selection,
                            ui,
                        );
                    });
                }
                workspace_layout::show_pane(ui, panes.view, |ui| {
                    ui.set_min_size(panes.view.size());
                    crate::ui::viewport_toolbar::draw(
                        ui,
                        &mut self.workspace_layout,
                        &mut self.viewport,
                        &snapshot,
                        self.session.context(),
                        |ui| {
                            crate::ui::menu::toolbar(
                                ui,
                                "Samples",
                                crate::ui::menu::ToolbarIcon::Samples,
                                |ui| draw_probe_controls(&mut self.probe_grid, ui),
                            );
                        },
                    );
                    pending_edit = viewport_ui::draw(
                        ui,
                        &mut self.viewport,
                        self.session.context_mut(),
                        &snapshot,
                        &mut self.viewport_ui,
                        &mut self.running,
                    );
                });
                if let Some(rect) = panes.inspector {
                    workspace_layout::show_pane(ui, rect, |ui| {
                        crate::ui::inspector::show(ui, "universe_inspector", |ui| {
                            crate::ui::inspector::section(ui, "Selected Phenomenon", true, |ui| {
                                let selected = self.session.context().selected_phenomenon;
                                draw_selected_phenomenon_inspector(
                                    &self.inventory,
                                    &snapshot,
                                    selected,
                                    &mut self.session,
                                    ui,
                                );
                            });
                            crate::ui::inspector::section(ui, "Field samples", true, |ui| {
                                draw_sample_inspector(&snapshot, ui)
                            });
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
                    self.session.context_mut(),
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
            } else if self.page == Page::Phenomena {
                self.phenomena_page.record_apply_results(results);
            }
            context.request_repaint();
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
        let focused = self.selection.focused();
        if focused != selection_before_ui {
            if let Some(extent) = focused
                .and_then(|id| snapshot.phenomena.iter().find(|item| item.id == id))
                .and_then(|item| item.spatial_extent)
            {
                self.viewport
                    .focus_extent(extent.center, extent.radius, 1.0);
                self.session.context_mut().location = self.viewport.observation_origin().to_vec();
            }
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
    }
}

fn paint_page_icon(painter: &egui::Painter, rect: egui::Rect, page: Page, color: egui::Color32) {
    use egui::{Pos2, Stroke};

    let stroke = Stroke::new(1.6, color);
    let center = rect.center();
    let r = rect.width().min(rect.height()) * 0.36;
    match page {
        Page::Universe => {
            painter.circle_stroke(center, r, stroke);
            painter.circle_filled(center, r * 0.22, color);
            painter.circle_filled(center + egui::vec2(r * 0.82, -r * 0.48), r * 0.15, color);
        }
        Page::Scales => {
            for (index, width) in [0.55, 0.82, 1.0].into_iter().enumerate() {
                let half = r * width;
                let y = center.y + (index as f32 - 1.0) * r * 0.62;
                painter.line_segment(
                    [Pos2::new(center.x - half, y), Pos2::new(center.x + half, y)],
                    stroke,
                );
            }
        }
        Page::Fields => {
            let gap = r * 0.18;
            let cell = (r * 2.0 - gap * 2.0) / 3.0;
            for row in 0..3 {
                for column in 0..3 {
                    let min = Pos2::new(
                        center.x - r + column as f32 * (cell + gap),
                        center.y - r + row as f32 * (cell + gap),
                    );
                    painter.rect_stroke(
                        egui::Rect::from_min_size(min, egui::vec2(cell, cell)),
                        1.0,
                        stroke,
                        egui::StrokeKind::Inside,
                    );
                }
            }
        }
        Page::Phenomena => {
            let left = center + egui::vec2(-r * 0.72, r * 0.55);
            let top = center + egui::vec2(0.0, -r * 0.72);
            let right = center + egui::vec2(r * 0.72, r * 0.55);
            painter.line_segment([left, top], stroke);
            painter.line_segment([top, right], stroke);
            painter.line_segment([right, left], stroke);
            for point in [left, top, right] {
                painter.circle_filled(point, r * 0.2, color);
            }
        }
        Page::SemanticState => {
            painter.rect_stroke(
                egui::Rect::from_center_size(center, egui::vec2(r * 1.55, r * 1.55)),
                2.0,
                stroke,
                egui::StrokeKind::Inside,
            );
            painter.line_segment(
                [
                    center + egui::vec2(-r * 0.42, 0.0),
                    center + egui::vec2(r * 0.42, 0.0),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    center + egui::vec2(0.0, -r * 0.42),
                    center + egui::vec2(0.0, r * 0.42),
                ],
                stroke,
            );
        }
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
                    ProviderId::ComputedVectors | ProviderId::ComputedScalars
                )
        }),
        Page::Fields => fields_page.needs_probe_lattice(),
        Page::Scales | Page::Phenomena | Page::SemanticState => false,
    }
}

fn draw_universe_browse(
    snapshot: &UniverseSnapshot,
    observation: &mut ObservationContext,
    selection: &mut SelectionState,
    ui: &mut egui::Ui,
) {
    egui::ScrollArea::vertical()
        .id_salt("universe_browse")
        .max_height(ui.available_height())
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.strong("Browser");
                ui.weak("Universe");
            });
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

fn draw_probe_controls(config: &mut ProbeGridConfig, ui: &mut egui::Ui) {
    ui.collapsing("Field sample locations", |ui| {
        ui.label(
            "Probe locations follow the active observer. Adjust their offset and extent here.",
        );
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
                        ui.label("observer offset");
                        ui.add(
                            egui::DragValue::new(&mut config.observer_offset[index])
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
        let count = config.probes([0.0; 3]).len();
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

fn draw_sample_result(result: &Result<InspectableValue, String>, ui: &mut egui::Ui) {
    match result {
        Ok(value) => super::value_view::draw_read_only(ui, value, 9),
        Err(error) => {
            ui.colored_label(egui::Color32::LIGHT_RED, format!("Sample failed: {error}"));
        }
    }
}
