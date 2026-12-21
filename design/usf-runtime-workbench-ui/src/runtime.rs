use crate::{
    pages::fields::FieldsPage,
    pages::{phenomena::PhenomenaPage, scales::ScalesPage, semantic_state::SemanticStatePage},
    selection::SelectionState,
    session::WorkbenchSession,
    viewport::{ProbeGridConfig, ProbeLayout, ProbePlane, ViewState},
    viewport_ui::{self, ViewportUiState},
    visualization::providers::ProviderId,
    workspace_layout::WorkspaceLayoutState,
};
use eframe::egui;
use std::time::{Duration, Instant};
use usf_runtime_api::{InspectableValue, ObservationContext, UniverseSnapshot};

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
    pub fn new(session: WorkbenchSession) -> Self {
        Self {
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
                            let scale = self
                                .session
                                .context()
                                .scale
                                .clone()
                                .unwrap_or_else(|| "0".into());
                            draw_selected_mass_inspector(
                                &snapshot,
                                selected,
                                &scale,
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
                    &snapshot,
                    &previous_observation,
                    &mut self.workspace_layout,
                );
            }
            Page::Phenomena => {
                pending_commands = self.phenomena_page.draw(
                    ui,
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
        if view.mode == crate::viewport::ViewMode::Perspective {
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
        ui.colored_label(
            egui::Color32::LIGHT_RED,
            format!("Phenomenon #{} is not in this snapshot.", id.get()),
        );
        return;
    };
    ui.label(format!("{} · {}", phenomenon.name, phenomenon.kind));
    ui.monospace(format!("Phenomenon #{} · identity is read-only", id.get()));
    if scale != "0" {
        ui.weak("Point-mass properties belong to the Scale 0 manifestation.");
    }
    for command in crate::pages::phenomena::draw_property_controls(ui, phenomenon) {
        let _ = session.apply(command);
    }
}

#[cfg(test)]
mod probe_demand_tests {
    use super::{needs_field_probe_lattice, Page};
    use crate::{
        pages::fields::FieldsPage, viewport::ViewState, visualization::providers::ProviderId,
    };

    #[test]
    fn only_visible_universe_computed_views_and_active_fields_lattices_request_probes() {
        let fields = FieldsPage::default();
        let mut viewport = ViewState::default();
        assert!(needs_field_probe_lattice(
            Page::Universe,
            &viewport,
            &fields
        ));
        assert!(!needs_field_probe_lattice(Page::Scales, &viewport, &fields));
        assert!(!needs_field_probe_lattice(
            Page::Phenomena,
            &viewport,
            &fields
        ));
        assert!(!needs_field_probe_lattice(
            Page::SemanticState,
            &viewport,
            &fields
        ));
        assert!(!needs_field_probe_lattice(Page::Fields, &viewport, &fields));

        for instance in &mut viewport.instances {
            if matches!(
                instance.provider.id,
                ProviderId::ComputedVectors
                    | ProviderId::ComputedScalars
                    | ProviderId::ComputedMagnitude
            ) {
                instance.visible = false;
            }
        }
        assert!(!needs_field_probe_lattice(
            Page::Universe,
            &viewport,
            &fields
        ));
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

#[cfg(test)]
mod universe_startup_tests {
    use super::*;

    #[test]
    fn universe_startup_root_layout_keeps_a_visible_canvas_and_two_mass_targets() {
        for (size, minimum_canvas) in [
            (egui::vec2(1440.0, 900.0), egui::vec2(500.0, 350.0)),
            (egui::vec2(960.0, 640.0), egui::vec2(350.0, 300.0)),
        ] {
            let context = egui::Context::default();
            let mut app = WorkbenchApp::new(WorkbenchSession::new(usf_poc::gravity_poc(), 42));
            let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, size);
            let input = egui::RawInput {
                screen_rect: Some(screen),
                ..Default::default()
            };
            let mut viewport = None;
            let mut frame = context.run_ui(input, |ui| viewport = app.draw_ui(ui));
            frame.textures_delta.clear();
            let viewport = viewport.expect("Universe viewport should be drawn at startup");
            eprintln!(
                "{size:?} startup canvas {:?}, point targets {}, errors {:?}",
                viewport.canvas_rect, viewport.point_target_count, viewport.errors
            );
            assert!(
                viewport.canvas_rect.width() >= minimum_canvas.x,
                "canvas too narrow: {:?}",
                viewport.canvas_rect
            );
            assert!(
                viewport.canvas_rect.height() >= minimum_canvas.y,
                "canvas too short: {:?}",
                viewport.canvas_rect
            );
            assert!(
                screen.contains_rect(viewport.canvas_rect),
                "canvas outside window: {:?}",
                viewport.canvas_rect
            );
            assert_eq!(viewport.point_target_count, 2);
            assert!(viewport.errors.is_empty(), "{:?}", viewport.errors);
            assert!(viewport.empty_state.is_none());
            let visible_masses = frame
                .shapes
                .iter()
                .filter(|clipped| {
                    matches!(&clipped.shape, egui::Shape::Circle(circle)
                    if circle.fill == egui::Color32::from_rgb(92, 178, 246)
                    && viewport.canvas_rect.contains(circle.center)
                    && clipped.clip_rect.contains(circle.center))
                })
                .count();
            assert_eq!(
                visible_masses, 2,
                "both mass markers must be visibly painted"
            );
        }
    }
}

#[cfg(test)]
mod runtime_ui_action_tests {
    use super::*;

    fn draw_frame(
        context: &egui::Context,
        app: &mut WorkbenchApp,
        size: egui::Vec2,
        events: Vec<egui::Event>,
    ) -> egui::FullOutput {
        let mut output = context.run_ui(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                events,
                ..Default::default()
            },
            |ui| {
                let _ = app.draw_ui(ui);
            },
        );
        output.textures_delta.clear();
        output
    }

    fn text_position(frame: &egui::FullOutput, label: &str) -> egui::Pos2 {
        frame
            .shapes
            .iter()
            .find_map(|clipped| match &clipped.shape {
                egui::Shape::Text(text) if text.galley.text() == label => {
                    Some(text.pos + text.galley.size() * 0.5)
                }
                _ => None,
            })
            .unwrap_or_else(|| panic!("visible UI label not found: {label}"))
    }

    fn click_label(context: &egui::Context, app: &mut WorkbenchApp, size: egui::Vec2, label: &str) {
        let frame = draw_frame(context, app, size, vec![]);
        let position = text_position(&frame, label);
        let _ = draw_frame(
            context,
            app,
            size,
            vec![
                egui::Event::PointerMoved(position),
                egui::Event::PointerButton {
                    pos: position,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
        let _ = draw_frame(
            context,
            app,
            size,
            vec![egui::Event::PointerButton {
                pos: position,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::NONE,
            }],
        );
    }

    #[test]
    fn phenomenon_property_edit_duplicate_and_remove_refresh_selection_and_inspector() {
        use usf_runtime_api::RuntimeCommand;
        let context = egui::Context::default();
        let mut app = WorkbenchApp::new(WorkbenchSession::new(usf_poc::gravity_poc(), 42));
        let size = egui::vec2(1800.0, 1200.0);
        let id = app
            .session
            .observe()
            .phenomena
            .iter()
            .find(|item| item.type_id.as_deref() == Some("point-mass"))
            .unwrap()
            .id;
        app.session
            .apply(RuntimeCommand::SetPhenomenonProperty {
                phenomenon_id: id,
                property_id: "mass".into(),
                value: InspectableValue::Scalar(7.25),
            })
            .unwrap();
        app.selection.select_only(id);
        app.session.context_mut().selected_phenomenon = Some(id);
        app.page = Page::Phenomena;
        let frame = draw_frame(&context, &mut app, size, vec![]);
        let position = frame
            .shapes
            .iter()
            .find_map(|clipped| match &clipped.shape {
                egui::Shape::Text(text) if text.galley.text().parse::<f64>() == Ok(7.25) => {
                    Some(text.pos + text.galley.size() * 0.5)
                }
                _ => None,
            })
            .expect("editable mass property should be visible");
        draw_frame(
            &context,
            &mut app,
            size,
            vec![
                egui::Event::PointerMoved(position),
                egui::Event::PointerButton {
                    pos: position,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
        let moved = position + egui::vec2(50.0, 0.0);
        draw_frame(
            &context,
            &mut app,
            size,
            vec![egui::Event::PointerMoved(moved)],
        );
        draw_frame(
            &context,
            &mut app,
            size,
            vec![egui::Event::PointerMoved(moved + egui::vec2(20.0, 0.0))],
        );
        draw_frame(
            &context,
            &mut app,
            size,
            vec![egui::Event::PointerButton {
                pos: moved + egui::vec2(20.0, 0.0),
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::NONE,
            }],
        );
        let edited = app
            .session
            .observe()
            .phenomena
            .into_iter()
            .find(|item| item.id == id)
            .unwrap();
        assert_ne!(
            edited
                .properties
                .iter()
                .find(|p| p.id == "mass")
                .unwrap()
                .value,
            InspectableValue::Scalar(7.25)
        );
        assert_eq!(app.selection.focused(), Some(id));
        click_label(&context, &mut app, size, "Duplicate Phenomenon");
        let created = app.selection.focused().expect("new identity is selected");
        assert_ne!(created, id);
        let snapshot = app.session.observe();
        let duplicate = snapshot
            .phenomena
            .iter()
            .find(|item| item.id == created)
            .unwrap();
        assert_eq!(duplicate.properties, edited.properties);
        let frame = draw_frame(&context, &mut app, size, vec![]);
        text_position(&frame, &format!("Identity: #{}", created.get()));
        click_label(&context, &mut app, size, "Remove Phenomenon");
        assert_eq!(app.selection.focused(), None);
        assert_eq!(app.session.context().selected_phenomenon, None);
        assert!(!app
            .session
            .observe()
            .phenomena
            .iter()
            .any(|item| item.id == created));
        assert!(app
            .session
            .observe()
            .phenomena
            .iter()
            .any(|item| item.id == id));
        let frame = draw_frame(&context, &mut app, size, vec![]);
        text_position(&frame, "Choose a row or a point in the map.");
    }

    #[test]
    fn transport_navigation_and_scale_selection_work_through_the_ui() {
        let context = egui::Context::default();
        let mut app = WorkbenchApp::new(WorkbenchSession::new(usf_poc::gravity_poc(), 42));
        let size = egui::vec2(1440.0, 900.0);

        let initial_updates = app.session.observe().update_count;
        click_label(&context, &mut app, size, "Step");
        assert_eq!(app.session.observe().update_count, initial_updates + 1);

        click_label(&context, &mut app, size, "Reset");
        assert_eq!(app.session.observe().update_count, 0);

        click_label(&context, &mut app, size, "Run");
        assert!(app.running);
        click_label(&context, &mut app, size, "Pause");
        assert!(!app.running);

        click_label(&context, &mut app, size, "Scales");
        assert_eq!(app.page, Page::Scales);
        click_label(&context, &mut app, size, "1");
        assert_eq!(app.session.context().scale.as_deref(), Some("1"));
    }
}

#[cfg(test)]
mod universe_diagnostic_tests {
    use super::*;

    fn draw_snapshot(
        snapshot: &UniverseSnapshot,
        mut view: ViewState,
    ) -> (viewport_ui::ViewportOutput, egui::FullOutput) {
        let context = egui::Context::default();
        let mut observation = WorkbenchSession::new(usf_poc::gravity_poc(), 42)
            .context()
            .clone();
        let mut interaction = ViewportUiState::default();
        let mut running = false;
        let mut result = None;
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1440.0, 900.0),
            )),
            ..Default::default()
        };
        let mut frame = context.run_ui(input, |ui| {
            egui::CentralPanel::default().show(ui, |ui| {
                result = Some(viewport_ui::draw(
                    ui,
                    &mut view,
                    &mut observation,
                    snapshot,
                    &mut interaction,
                    &mut running,
                ));
            });
        });
        frame.textures_delta.clear();
        (result.unwrap(), frame)
    }

    fn visible_text(frame: &egui::FullOutput, text: &str, canvas: egui::Rect) -> bool {
        frame.shapes.iter().any(|clipped| {
            matches!(&clipped.shape, egui::Shape::Text(shape)
                if shape.galley.text().contains(text)
                && clipped.clip_rect.intersects(canvas)
                && canvas.contains(shape.pos)
                && clipped.clip_rect.contains(shape.pos))
        })
    }

    #[test]
    fn universe_startup_missing_mass_source_reports_a_visible_error() {
        let mut snapshot = WorkbenchSession::new(usf_poc::gravity_poc(), 42).observe();
        snapshot
            .phenomena
            .iter_mut()
            .find(|item| item.type_id.as_deref() == Some("point-mass"))
            .unwrap()
            .properties
            .retain(|property| property.id != "position");
        let (output, frame) = draw_snapshot(&snapshot, ViewState::default());
        assert_eq!(output.point_target_count, 0);
        assert!(!output.errors.is_empty());
        assert!(visible_text(&frame, &output.errors[0], output.canvas_rect));
        assert!(
            output.empty_state.is_none(),
            "source failure must not look like valid empty data"
        );
    }

    #[test]
    fn universe_startup_hidden_layers_report_a_visible_empty_state() {
        let snapshot = WorkbenchSession::new(usf_poc::gravity_poc(), 42).observe();
        let mut view = ViewState::default();
        for instance in &mut view.instances {
            instance.visible = false;
        }
        let (output, frame) = draw_snapshot(&snapshot, view);
        assert_eq!(output.point_target_count, 0);
        assert!(output.errors.is_empty());
        let text = output
            .empty_state
            .expect("hidden layers need an explicit empty state");
        assert!(visible_text(&frame, &text, output.canvas_rect));
    }

    #[test]
    fn universe_startup_empty_mass_source_reports_a_visible_empty_state() {
        let mut snapshot = WorkbenchSession::new(usf_poc::gravity_poc(), 42).observe();
        snapshot.phenomena.clear();
        let (output, frame) = draw_snapshot(&snapshot, ViewState::default());
        assert_eq!(output.point_target_count, 0);
        assert!(output.errors.is_empty(), "{:?}", output.errors);
        let text = output
            .empty_state
            .expect("valid empty data needs an explicit empty state");
        assert!(visible_text(&frame, &text, output.canvas_rect));
    }
}
