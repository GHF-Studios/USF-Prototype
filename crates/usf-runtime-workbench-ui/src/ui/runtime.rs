use crate::runtime::{DefinitionInventory, ObservationContext, ScaleSelection, UniverseSnapshot};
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
    ui::WorkbenchScenario,
};
use bevy::{prelude::*, window::WindowPlugin};
use bevy_egui::EguiPlugin;
use egui;
use std::time::{Duration, Instant};
use usf_core::{AddressedPosition, LocalPosition, Scale};

const UPDATE_INTERVAL: Duration = Duration::from_millis(10);

fn focus_view_on_snapshot(view: &mut ViewState, snapshot: &UniverseSnapshot, aspect: f32) {
    let active_scale = snapshot
        .selected_scale
        .as_deref()
        .and_then(|label| label.parse::<i8>().ok())
        .and_then(Scale::new);
    if let Some(scale) = active_scale {
        if let Ok(local) = LocalPosition::new(view.focus_point) {
            if let Ok(position) = AddressedPosition::root(Scale::COARSEST, [0; 3], local) {
                if let Ok(position) = position.at_scale(scale) {
                    view.focus_address = position.address().clone();
                }
            }
        }
    }
    let Some(extent) = snapshot.spatial_extent else {
        return;
    };
    let address = snapshot
        .selected_scale
        .as_deref()
        .and_then(|scale| {
            snapshot
                .spatial_geometry
                .iter()
                .find(|item| item.scale == scale)
        })
        .and_then(|geometry| geometry.realization_address.clone());
    view.focus_extent_in_address(extent.center, extent.radius, aspect, address);
}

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

pub(super) struct WorkbenchApp {
    inventory: DefinitionInventory,
    session: WorkbenchSession,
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
    scenarios: Vec<WorkbenchScenario>,
    active_scenario: usize,
}

impl WorkbenchApp {
    fn new_with_scenarios(
        mut session: WorkbenchSession,
        inventory: DefinitionInventory,
        provider_registry: crate::ui::visualization::providers::ProviderRegistry,
        scenarios: Vec<WorkbenchScenario>,
    ) -> Self {
        let initial_snapshot = session.observe();
        let content_scale = initial_snapshot
            .selected_scale
            .as_deref()
            .filter(|scale| {
                initial_snapshot
                    .scales
                    .iter()
                    .any(|available| available == scale)
            })
            .or_else(|| initial_snapshot.scales.first().map(String::as_str));
        if matches!(session.context().scale, ScaleSelection::Default) {
            if let Some(scale) = content_scale {
                session.context_mut().scale = ScaleSelection::Specific(scale.to_owned());
            }
        }
        let initial_snapshot = session.observe();
        let mut viewport = ViewState::default();
        viewport.composition =
            crate::ui::visualization::representations::default_universe_composition(
                &initial_snapshot,
                &provider_registry,
            );
        focus_view_on_snapshot(&mut viewport, &initial_snapshot, 16.0 / 9.0);
        session.context_mut().location = viewport.observation_origin().to_vec();
        session.context_mut().include_spatial_geometry =
            viewport.composition.layers.iter().any(|layer| {
                layer.visible
                    && layer.source.id()
                        == crate::ui::visualization::providers::ProviderId::SpatialGeometry
            });
        Self {
            inventory,
            session,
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
            scenarios,
            active_scenario: 0,
        }
    }
}

pub fn run_native(
    title: &'static str,
    session: WorkbenchSession,
    scenarios: Vec<WorkbenchScenario>,
) -> Result<(), String> {
    let inventory = session.definition_inventory();
    let workbench = WorkbenchApp::new_with_scenarios(
        session,
        inventory,
        crate::ui::visualization::providers::ProviderRegistry::builtins(),
        scenarios,
    );
    App::new()
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: title.into(),
                resolution: (1440, 900).into(),
                ..default()
            }),
            ..default()
        }))
        .add_plugins(EguiPlugin::default())
        .insert_resource(bevy_egui::EguiGlobalSettings {
            auto_create_primary_context: false,
            ..default()
        })
        .insert_non_send(workbench)
        .add_systems(Startup, super::viewport_scene::setup)
        .add_systems(
            bevy_egui::EguiPrimaryContextPass,
            super::viewport_scene::draw,
        )
        .run();
    Ok(())
}

impl WorkbenchApp {
    pub(super) fn draw_ui(&mut self, ui: &mut egui::Ui) {
        #[cfg(feature = "profiling-tracy")]
        let _span = bevy::log::info_span!("usf.workbench.draw_ui").entered();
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
            self.selections[self.page.selection_index()].clear();
        }
        let current = self.session.observe();
        let current_phenomena = current
            .phenomena
            .iter()
            .map(|item| item.id)
            .collect::<Vec<_>>();
        for selection in &mut self.selections {
            selection.reconcile(&current_phenomena);
            selection.reconcile_semantic_state(&current);
        }
        let selection = &mut self.selections[self.page.selection_index()];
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
                        if !self.scenarios.is_empty() {
                            egui::ComboBox::from_id_salt("startup_scenario")
                                .selected_text(self.scenarios[self.active_scenario].name)
                                .show_ui(ui, |ui| {
                                    for (index, scenario) in self.scenarios.iter().enumerate() {
                                        if ui
                                            .selectable_label(
                                                self.active_scenario == index,
                                                scenario.name,
                                            )
                                            .on_hover_text(scenario.description)
                                            .clicked()
                                        {
                                            requested_scenario = Some(index);
                                        }
                                    }
                                });
                        }
                    },
                    |ui| {
                        self.workspace_layout.draw_browser_toggle(ui, compact);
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

        if let Some(index) = requested_scenario {
            let scenario = &self.scenarios[index];
            self.session
                .replace_state(scenario.create_state(), scenario.initial_scale());
            self.active_scenario = index;
            self.inventory = self.session.definition_inventory();
            self.running = false;
            self.viewport = ViewState::default();
            let snapshot = self.session.observe();
            self.viewport.composition =
                crate::ui::visualization::representations::default_universe_composition(
                    &snapshot,
                    &self.provider_registry,
                );
            focus_view_on_snapshot(&mut self.viewport, &snapshot, 16.0 / 9.0);
            self.session.context_mut().location = self.viewport.observation_origin().to_vec();
            self.session.context_mut().include_spatial_geometry =
                self.viewport.composition.layers.iter().any(|layer| {
                    layer.visible
                        && layer.source.id()
                            == crate::ui::visualization::providers::ProviderId::SpatialGeometry
                });
            self.selections = std::array::from_fn(|_| SelectionState::default());
            context.request_repaint();
            return;
        }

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

        let central_panel_response =
            egui::CentralPanel::default()
                .frame(egui::Frame::NONE)
                .show(ui, |ui| match self.page {
                    Page::Universe => {
                        let panes = self.workspace_layout.begin(ui);
                        if let Some(rect) = panes.browse {
                            workspace_layout::show_pane(ui, rect, |ui| {
                                draw_universe_browse(
                                    &snapshot,
                                    self.session.context_mut(),
                                    selection,
                                    ui,
                                );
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
                                    crate::ui::inspector::section(
                                        ui,
                                        "Selected Phenomenon",
                                        true,
                                        |ui| {
                                            let selected =
                                                self.session.context().selected_phenomenon;
                                            draw_selected_phenomenon_inspector(
                                                &self.inventory,
                                                &snapshot,
                                                selected,
                                                &mut self.session,
                                                ui,
                                            );
                                        },
                                    );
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
        let observation_page = requested_page.unwrap_or(self.page);
        let include_spatial_geometry = match observation_page {
            Page::Universe => visible_geometry_layer(&self.viewport),
            Page::Scales | Page::Mechanisms => false,
            Page::Fields => self
                .fields_page
                .view_for_toolbar(&self.inventory, &snapshot)
                .is_some_and(|view| visible_geometry_layer(view)),
            Page::Phenomena => self
                .phenomena_page
                .view_for_toolbar(&snapshot, &self.provider_registry)
                .is_some_and(|view| visible_geometry_layer(view)),
            Page::SemanticState => self
                .semantic_state_page
                .view_for_toolbar(&snapshot, &self.provider_registry)
                .is_some_and(|view| visible_geometry_layer(view)),
        };
        self.session.context_mut().include_spatial_geometry = include_spatial_geometry;
    }
}

fn visible_geometry_layer(view: &ViewState) -> bool {
    view.composition.layers.iter().any(|layer| {
        layer.visible
            && layer.source.id() == crate::ui::visualization::providers::ProviderId::SpatialGeometry
    })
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
    crate::ui::browser::Browser::new("universe_browse").show(ui, |ui| {
        let current_scale = observation
            .scale
            .specific()
            .or(snapshot.selected_scale.as_deref())
            .or_else(|| snapshot.scales.first().map(String::as_str));
        ui.horizontal(|ui| {
            ui.weak("View");
            match current_scale {
                Some(scale) if observation.is_composite() => {
                    ui.label(format!("S{scale} · nested scales"));
                }
                Some(scale) => {
                    ui.label(format!("S{scale}"));
                }
                None => {
                    ui.weak("No scale");
                }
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
    let context = session.context();
    let model = snapshot
        .phenomenon_models
        .iter()
        .find(|model| {
            model.phenomenon_id == id && context.selected_realization == Some(model.realization_id)
        })
        .or_else(|| {
            snapshot.phenomenon_models.iter().find(|model| {
                model.phenomenon_id == id && context.scale.specific() == Some(model.scale.as_str())
            })
        })
        .or_else(|| {
            snapshot
                .phenomenon_models
                .iter()
                .find(|model| model.phenomenon_id == id)
        });
    let fallback_scale = context
        .scale
        .specific()
        .or(snapshot.selected_scale.as_deref())
        .or_else(|| snapshot.scales.first().map(String::as_str))
        .unwrap_or_default();
    for command in crate::ui::pages::phenomena::draw_property_controls(
        ui,
        phenomenon,
        model,
        fallback_scale,
        definition,
    ) {
        let _ = session.apply(command);
    }
}
