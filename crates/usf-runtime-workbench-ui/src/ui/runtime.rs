use super::WorkbenchScenario;
use crate::runtime::{
    DefinitionInventory, ObservationContext, RuntimeCommand, ScaleSelection, UniverseSnapshot,
};
use crate::{
    ui::canvas_navigation,
    ui::pages::fields::FieldsPage,
    ui::pages::{
        mechanisms::MechanismsPage, phenomena::PhenomenaPage, scales::ScalesPage,
        semantic_state::SemanticStatePage,
    },
    ui::selection::SelectionState,
    ui::session::WorkbenchSession,
    ui::viewport::ViewState,
    ui::viewport_ui::{self, ViewportUiState},
    ui::workspace_layout::{self as workspace_layout, WorkspaceLayoutState},
};
use eframe::egui;
use std::time::{Duration, Instant};

const UPDATE_INTERVAL: Duration = Duration::from_millis(10);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Page {
    Universe,
    Scales,
    Mechanisms,
    Fields,
    Phenomena,
    SemanticState,
}

impl Page {
    fn has_viewport(self) -> bool {
        matches!(
            self,
            Self::Universe | Self::Fields | Self::Phenomena | Self::SemanticState
        )
    }

    fn label(self) -> &'static str {
        match self {
            Self::Universe => "Universe",
            Self::Scales => "Scales",
            Self::Mechanisms => "Mechanisms",
            Self::Fields => "Fields",
            Self::Phenomena => "Phenomena",
            Self::SemanticState => "Semantic state",
        }
    }

    fn toolbar_icon(self) -> crate::ui::menu::ToolbarIcon {
        match self {
            Self::Universe => crate::ui::menu::ToolbarIcon::Universe,
            Self::Scales => crate::ui::menu::ToolbarIcon::Scales,
            Self::Mechanisms => crate::ui::menu::ToolbarIcon::Mechanisms,
            Self::Fields => crate::ui::menu::ToolbarIcon::Fields,
            Self::Phenomena => crate::ui::menu::ToolbarIcon::Phenomena,
            Self::SemanticState => crate::ui::menu::ToolbarIcon::SemanticState,
        }
    }

    fn selection_index(self) -> usize {
        match self {
            Self::Universe => 0,
            Self::Scales => 1,
            Self::Mechanisms => 2,
            Self::Fields => 3,
            Self::Phenomena => 4,
            Self::SemanticState => 5,
        }
    }
}

pub struct WorkbenchApp {
    inventory: DefinitionInventory,
    session: WorkbenchSession,
    scenarios: Vec<WorkbenchScenario>,
    selected_scenario: Option<usize>,
    page: Page,
    running: bool,
    next_update: Instant,
    viewport: ViewState,
    viewport_ui: ViewportUiState,
    fields_page: FieldsPage,
    scales_page: ScalesPage,
    mechanisms_page: MechanismsPage,
    phenomena_page: PhenomenaPage,
    semantic_state_page: SemanticStatePage,
    workspace_layout: WorkspaceLayoutState,
    selections: [SelectionState; 6],
    provider_registry: crate::ui::visualization::providers::ProviderRegistry,
}

impl WorkbenchApp {
    fn new_with_provider_registry(
        mut session: WorkbenchSession,
        scenarios: Vec<WorkbenchScenario>,
        provider_registry: crate::ui::visualization::providers::ProviderRegistry,
    ) -> Self {
        let selected_scenario = scenarios
            .iter()
            .position(WorkbenchScenario::has_active_state);
        let initial_scale = selected_scenario
            .and_then(|index| scenarios.get(index))
            .and_then(WorkbenchScenario::initial_scale);
        let viewport = configure_scenario_view(&mut session, initial_scale, &provider_registry);
        let inventory = session.definition_inventory();
        Self {
            inventory,
            session,
            scenarios,
            selected_scenario,
            page: Page::Universe,
            running: false,
            next_update: Instant::now() + UPDATE_INTERVAL,
            viewport,
            viewport_ui: ViewportUiState::default(),
            fields_page: FieldsPage::default(),
            scales_page: ScalesPage::default(),
            mechanisms_page: MechanismsPage::default(),
            phenomena_page: PhenomenaPage::default(),
            semantic_state_page: SemanticStatePage::default(),
            workspace_layout: WorkspaceLayoutState::default(),
            selections: std::array::from_fn(|_| SelectionState::default()),
            provider_registry,
        }
    }
}

pub fn run_native(
    title: &'static str,
    session: WorkbenchSession,
    scenarios: Vec<WorkbenchScenario>,
) -> eframe::Result {
    run_native_with_provider_registry(
        title,
        session,
        scenarios,
        crate::ui::visualization::providers::ProviderRegistry::builtins(),
    )
}

pub fn run_native_with_provider_registry(
    title: &'static str,
    session: WorkbenchSession,
    scenarios: Vec<WorkbenchScenario>,
    provider_registry: crate::ui::visualization::providers::ProviderRegistry,
) -> eframe::Result {
    let options = eframe::NativeOptions {
        renderer: eframe::Renderer::Glow,
        depth_buffer: 24,
        stencil_buffer: 8,
        multisampling: 4,
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1440.0, 900.0])
            .with_min_inner_size([960.0, 640.0]),
        ..Default::default()
    };
    eframe::run_native(
        title,
        options,
        Box::new(move |_| {
            Ok(Box::new(WorkbenchApp::new_with_provider_registry(
                session,
                scenarios,
                provider_registry,
            )))
        }),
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
        let previous_observation = self.session.context().clone();
        if context_wants_clear(&context) {
            crate::ui::selection::clear(
                &mut self.selections[self.page.selection_index()],
                self.session.context_mut(),
            );
        }
        if self.page.has_viewport() {
            self.session.service_view_demand();
        } else if self.session.context().view_demand.is_some() {
            // A non-viewport page must not keep servicing its predecessor's
            // camera request. Service one empty demand to release any view-only
            // residency, then leave the runtime alone until a viewport returns.
            self.session.context_mut().view_demand = None;
            self.session.service_view_demand();
        }
        let current = self.session.observe();
        let current_phenomena = current
            .phenomena
            .iter()
            .map(|item| item.id)
            .collect::<Vec<_>>();
        let selection = &mut self.selections[self.page.selection_index()];
        // A snapshot can be scale-scoped. Reconcile only the active page's
        // selection so an unrelated page does not lose remembered IDs merely
        // because they are absent from this page's observation.
        selection.reconcile(&current_phenomena);
        selection.reconcile_semantic_state(&current);
        self.session.context_mut().selected_phenomenon = selection.focused();
        // Reuse this frame's projection. A selection-dependent content view
        // gets a follow-up repaint below instead of triggering a second full
        // observation and trajectory prediction in this same frame.
        let snapshot = current;
        let mut step = false;
        let mut reset = false;
        let mut run_toggled = false;
        let mut pending_edit = None;
        let mut pending_commands = Vec::new();
        let mut requested_scenario = None;

        egui::Panel::top("workbench_header")
            .frame(
                egui::Frame::side_top_panel(&ui.style())
                    .inner_margin(egui::Margin::symmetric(0, 0)),
            )
            .show(ui, |ui| {
                let compact = WorkspaceLayoutState::is_compact_window(ui.available_width());
                crate::ui::panel_bar::show(
                    ui,
                    |ui| {
                        crate::ui::menu::icon_button(ui, "USF", crate::ui::menu::ToolbarIcon::Usf);
                    },
                    |ui| {
                        self.workspace_layout.draw_browser_toggle(ui, compact);
                        if !self.scenarios.is_empty() {
                            let selected_name = self
                                .selected_scenario
                                .and_then(|index| self.scenarios.get(index))
                                .map_or("Choose scenario", |scenario| scenario.name);
                            let label = format!("Scenario: {selected_name}");
                            crate::ui::menu::toolbar(
                                ui,
                                &label,
                                crate::ui::menu::ToolbarIcon::Scenario,
                                |ui| {
                                    for (index, choice) in self.scenarios.iter().enumerate() {
                                        let item = ui.selectable_label(
                                            Some(index) == self.selected_scenario,
                                            choice.name,
                                        );
                                        if item.on_hover_text(choice.description).clicked() {
                                            requested_scenario = Some(index);
                                            ui.close();
                                        }
                                    }
                                },
                            );
                        }
                        let view = match self.page {
                            Page::Universe => Some(&mut self.viewport),
                            Page::Scales => None,
                            Page::Mechanisms => None,
                            Page::Fields => self
                                .fields_page
                                .view_for_toolbar(&self.inventory, &snapshot),
                            Page::Phenomena => self
                                .phenomena_page
                                .view_for_toolbar(&snapshot, &self.provider_registry),
                            Page::SemanticState => self
                                .semantic_state_page
                                .view_for_toolbar(&snapshot, &self.provider_registry),
                        };
                        if let Some(view) = view {
                            if self.page == Page::SemanticState {
                                let mut view_observation = self.session.context().clone();
                                view_observation.selected_phenomenon = None;
                                crate::ui::viewport_toolbar::draw_controls(
                                    ui,
                                    view,
                                    selection,
                                    &snapshot,
                                    &mut view_observation,
                                    &self.provider_registry,
                                );
                            } else {
                                crate::ui::viewport_toolbar::draw_controls(
                                    ui,
                                    view,
                                    selection,
                                    &snapshot,
                                    self.session.context_mut(),
                                    &self.provider_registry,
                                );
                            }
                        }
                        self.workspace_layout.draw_inspector_toggle(ui, compact);
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.add_enabled_ui(!self.viewport_ui.is_translating(), |ui| {
                                reset = crate::ui::menu::icon_button(
                                    ui,
                                    "Reset",
                                    crate::ui::menu::ToolbarIcon::Reset,
                                )
                                .clicked();
                                step = crate::ui::menu::icon_button(
                                    ui,
                                    "Step",
                                    crate::ui::menu::ToolbarIcon::Step,
                                )
                                .clicked();
                                let label = if self.running { "Pause" } else { "Run" };
                                let icon = if self.running {
                                    crate::ui::menu::ToolbarIcon::Pause
                                } else {
                                    crate::ui::menu::ToolbarIcon::Run
                                };
                                if crate::ui::menu::icon_button(ui, label, icon).clicked() {
                                    self.running = !self.running;
                                    run_toggled = true;
                                    self.next_update = Instant::now() + UPDATE_INTERVAL;
                                }
                            });
                        });
                    },
                );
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

        let mut requested_page = None;
        egui::Panel::left("workbench_navigator")
            .default_size(workspace_layout::NAVIGATOR_WIDTH)
            .min_size(workspace_layout::NAVIGATOR_WIDTH)
            .frame(
                egui::Frame::side_top_panel(&ui.style()).inner_margin(egui::Margin::symmetric(
                    crate::ui::menu::TOOLBAR_EDGE_INSET,
                    crate::ui::menu::TOOLBAR_EDGE_INSET,
                )),
            )
            .resizable(false)
            .show_separator_line(false)
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = crate::ui::menu::TOOLBAR_ITEM_SPACING;
                ui.vertical_centered(|ui| {
                    for page in [
                        Page::Universe,
                        Page::Scales,
                        Page::Mechanisms,
                        Page::Fields,
                        Page::Phenomena,
                        Page::SemanticState,
                    ] {
                        let response = ui
                            .add_enabled_ui(!self.viewport_ui.is_translating(), |ui| {
                                crate::ui::menu::toggle_button(
                                    ui,
                                    page.label(),
                                    page.toolbar_icon(),
                                    self.page == page,
                                )
                            })
                            .inner;
                        if response.clicked() {
                            requested_page = Some(page);
                        }
                    }
                });
            });

        let central_panel_response = egui::CentralPanel::default().show(ui, |ui| match self.page {
            Page::Universe => {
                let panes = self.workspace_layout.begin(ui);
                if let Some(rect) = panes.browse {
                    workspace_layout::show_pane(ui, rect, |ui| {
                        draw_universe_browse(&snapshot, self.session.context_mut(), selection, ui);
                    });
                }
                workspace_layout::show_pane(ui, panes.view, |ui| {
                    ui.set_min_size(panes.view.size());
                    let (observation, state) = self.session.observation_and_state_mut();
                    pending_edit = viewport_ui::draw(
                        ui,
                        &mut self.viewport,
                        observation,
                        &snapshot,
                        state,
                        &mut self.viewport_ui,
                        &mut self.running,
                        &self.provider_registry,
                    );
                });
                if let Some(rect) = panes.inspector {
                    workspace_layout::show_pane(ui, rect, |ui| {
                        crate::ui::inspector::show(ui, "universe_inspector", |ui| {
                            crate::ui::inspector::section(ui, "Selected Phenomenon", true, |ui| {
                                let selected = self.session.context().selected_phenomenon;
                                pending_commands.extend(draw_selected_phenomenon_inspector(
                                    &self.inventory,
                                    &snapshot,
                                    selected,
                                    ui,
                                ));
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
            Page::Mechanisms => {
                self.mechanisms_page.draw(
                    ui,
                    &self.inventory,
                    &snapshot,
                    &mut self.workspace_layout,
                );
            }
            Page::Fields => {
                let (observation, state) = self.session.observation_and_state_mut();
                pending_commands = self.fields_page.draw(
                    ui,
                    &self.inventory,
                    &snapshot,
                    state,
                    observation,
                    &mut self.workspace_layout,
                    &self.provider_registry,
                );
            }
            Page::Phenomena => {
                let (observation, state) = self.session.observation_and_state_mut();
                pending_commands = self.phenomena_page.draw(
                    ui,
                    &self.inventory,
                    &snapshot,
                    state,
                    observation,
                    selection,
                    &mut self.workspace_layout,
                    &self.provider_registry,
                );
            }
            Page::SemanticState => {
                let (observation, state) = self.session.observation_and_state_mut();
                pending_edit = self
                    .semantic_state_page
                    .draw(
                        ui,
                        &self.inventory,
                        &snapshot,
                        state,
                        observation,
                        selection,
                        &mut self.workspace_layout,
                        &self.provider_registry,
                    )
                    .map(|command| viewport_ui::PendingEdit {
                        command,
                        resume_after_success: false,
                    });
            }
        });
        let central_panel_rect = central_panel_response.response.rect;
        self.workspace_layout
            .paint_splitters(ui, central_panel_rect);

        workspace_layout::paint_vertical_divider(
            ui,
            ui.ctx().content_rect().left() + workspace_layout::NAVIGATOR_WIDTH,
            egui::Rangef::new(ui.ctx().content_rect().top(), central_panel_rect.bottom()),
        );

        let pending_command_count = pending_commands.len();
        let pending_edit = pending_edit.map(|edit| {
            let resume_after_success = edit.resume_after_success;
            pending_commands.push(edit.command);
            resume_after_success
        });
        if !pending_commands.is_empty() {
            let results = self.session.apply_batch(pending_commands);
            if self.page == Page::Fields {
                self.fields_page
                    .record_apply_results(results[..pending_command_count].to_vec());
            } else if self.page == Page::Phenomena {
                self.phenomena_page
                    .record_apply_results(results[..pending_command_count].to_vec());
            }
            if pending_edit.is_some() {
                let result = results[pending_command_count].clone();
                if self.page == Page::SemanticState {
                    self.semantic_state_page.record_apply_result(result.clone());
                }
                if pending_edit == Some(true) && result.is_ok() {
                    self.running = true;
                    self.next_update = Instant::now() + UPDATE_INTERVAL;
                }
            }
            context.request_repaint();
        }

        if let Some(index) = requested_scenario {
            self.select_scenario(index);
            context.request_repaint();
            return;
        }

        // Viewport picks and the Universe hierarchy remain single-focus gestures;
        // mirror them into the workbench selection without changing Core's contract.
        if self.session.context().selected_phenomenon != selection.focused() {
            let focused = self.session.context().selected_phenomenon;
            selection.focus_only(focused);
            if self.page != Page::SemanticState {
                selection.select_semantic_state(None);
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
            context
                .request_repaint_after(self.next_update.saturating_duration_since(Instant::now()));
        }
        if let Some(page) = requested_page {
            self.page = page;
            context.request_repaint();
        }
    }

    fn select_scenario(&mut self, index: usize) {
        if Some(index) == self.selected_scenario || index >= self.scenarios.len() {
            return;
        }

        let initial_scale = self.scenarios[index].initial_scale();
        let state = self.scenarios[index].create_state();
        self.session.replace_state(state);
        self.inventory = self.session.definition_inventory();

        self.page = Page::Universe;
        self.running = false;
        self.next_update = Instant::now() + UPDATE_INTERVAL;
        self.selections = std::array::from_fn(|_| SelectionState::default());
        self.viewport =
            configure_scenario_view(&mut self.session, initial_scale, &self.provider_registry);
        self.viewport_ui = ViewportUiState::default();
        self.selected_scenario = Some(index);
    }
}

fn configure_scenario_view(
    session: &mut WorkbenchSession,
    initial_scale: Option<&str>,
    provider_registry: &crate::ui::visualization::providers::ProviderRegistry,
) -> ViewState {
    session.context_mut().scale = ScaleSelection::Default;
    let initial_snapshot = session.observe();
    if let Some(scale) = initial_scale.filter(|scale| {
        initial_snapshot
            .scales
            .iter()
            .any(|available| available == scale)
    }) {
        session.context_mut().scale = ScaleSelection::Specific(scale.to_owned());
    }
    let snapshot = session.observe();
    let mut viewport = ViewState::default();
    viewport.composition = crate::ui::visualization::representations::default_universe_composition(
        &snapshot,
        provider_registry,
    );
    if let Some(extent) = snapshot.spatial_extent {
        viewport.focus_extent(extent.center, extent.radius, 16.0 / 9.0);
    }
    session.context_mut().location = viewport.observation_origin().to_vec();
    viewport
}

fn context_wants_clear(context: &egui::Context) -> bool {
    !context.egui_wants_keyboard_input()
        && context.input(|input| input.key_pressed(egui::Key::Escape))
}

fn draw_universe_browse(
    snapshot: &UniverseSnapshot,
    observation: &mut ObservationContext,
    selection: &mut SelectionState,
    ui: &mut egui::Ui,
) {
    crate::ui::browser::Browser::new("universe_browse").scroll(ui, |ui| {
        ui.label("Scale");
        egui::ComboBox::from_id_salt("universe_scale")
            .selected_text(match &observation.scale {
                ScaleSelection::Default => snapshot.selected_scale.as_deref().map_or_else(
                    || "Default".to_owned(),
                    |scale| format!("Default · {scale}"),
                ),
                ScaleSelection::All => "All scales".to_owned(),
                ScaleSelection::Specific(scale) => scale.clone(),
            })
            .show_ui(ui, |ui| {
                if ui
                    .selectable_label(observation.scale.is_all(), "All scales")
                    .clicked()
                {
                    observation.scale = ScaleSelection::All;
                }
                for scale in &snapshot.scales {
                    ui.selectable_value(
                        &mut observation.scale,
                        ScaleSelection::Specific(scale.clone()),
                        scale,
                    );
                }
            });
        ui.separator();
        ui.horizontal(|ui| {
            ui.heading("Phenomena");
            ui.label(format!("{} selected", selection.summary().count));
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

fn draw_selected_phenomenon_inspector(
    inventory: &DefinitionInventory,
    snapshot: &UniverseSnapshot,
    selected: Option<usf_core::phenomenon::PhenomenonId>,
    ui: &mut egui::Ui,
) -> Vec<RuntimeCommand> {
    let Some(id) = selected else {
        ui.label("Select a Phenomenon to inspect it.");
        return Vec::new();
    };
    let Some(phenomenon) = snapshot.phenomena.iter().find(|item| item.id == id) else {
        ui.colored_label(
            egui::Color32::LIGHT_RED,
            format!("Phenomenon #{} is not in this snapshot.", id.get()),
        );
        return Vec::new();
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
    crate::ui::pages::phenomena::draw_property_controls(ui, phenomenon, definition)
}
