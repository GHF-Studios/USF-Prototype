use crate::runtime_api::{DefinitionInventory, ObservationContext, UniverseSnapshot};
use crate::{
    ui::canvas_navigation,
    ui::pages::fields::FieldsPage,
    ui::pages::{phenomena::PhenomenaPage, scales::ScalesPage, semantic_state::SemanticStatePage},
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

    fn selection_index(self) -> usize {
        match self {
            Self::Universe => 0,
            Self::Scales => 1,
            Self::Fields => 2,
            Self::Phenomena => 3,
            Self::SemanticState => 4,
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
    viewport_ui: ViewportUiState,
    fields_page: FieldsPage,
    scales_page: ScalesPage,
    phenomena_page: PhenomenaPage,
    semantic_state_page: SemanticStatePage,
    workspace_layout: WorkspaceLayoutState,
    selections: [SelectionState; 5],
}

impl WorkbenchApp {
    pub fn new(session: WorkbenchSession, inventory: DefinitionInventory) -> Self {
        let initial_snapshot = session.observe();
        let mut viewport = ViewState::default();
        viewport.composition =
            crate::ui::visualization::representations::default_universe_composition(
                &initial_snapshot,
            );
        let mut session = session;
        session.context_mut().location = viewport.observation_origin().to_vec();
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
            phenomena_page: PhenomenaPage::default(),
            semantic_state_page: SemanticStatePage::default(),
            workspace_layout: WorkspaceLayoutState::default(),
            selections: std::array::from_fn(|_| SelectionState::default()),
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
        let snapshot = self.session.observe();
        let previous_observation = self.session.context().clone();
        let mut step = false;
        let mut reset = false;
        let mut run_toggled = false;
        let mut pending_edit = None;
        let mut pending_commands = Vec::new();

        egui::Panel::top("workbench_header").show(ui, |ui| {
            let compact = WorkspaceLayoutState::is_compact_window(ui.available_width());
            crate::ui::panel_bar::show(ui, |ui| {
                ui.spacing_mut().item_spacing.x = 3.0;
                draw_usf_logo(ui);
                ui.separator();
                self.workspace_layout.draw_browser_toggle(ui, compact);
                let view = match self.page {
                    Page::Universe => Some(&mut self.viewport),
                    Page::Scales => None,
                    Page::Fields => self
                        .fields_page
                        .view_for_toolbar(&self.inventory, &snapshot),
                    Page::Phenomena => self.phenomena_page.view_for_toolbar(&snapshot),
                    Page::SemanticState => self.semantic_state_page.view_for_toolbar(&snapshot),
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
                        );
                    } else {
                        crate::ui::viewport_toolbar::draw_controls(
                            ui,
                            view,
                            selection,
                            &snapshot,
                            self.session.context_mut(),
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

        let mut requested_page = None;
        egui::Panel::left("workbench_navigator")
            .default_size(workspace_layout::NAVIGATOR_WIDTH)
            .min_size(workspace_layout::NAVIGATOR_WIDTH)
            .resizable(false)
            .show_separator_line(false)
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
                            egui::Button::selectable(self.page == page, "").min_size(egui::vec2(
                                crate::ui::menu::TOOLBAR_BUTTON_SIZE,
                                crate::ui::menu::TOOLBAR_BUTTON_SIZE,
                            )),
                        );
                        paint_page_icon(
                            ui.painter(),
                            response.rect.shrink(4.0),
                            page,
                            ui.visuals().text_color(),
                        );
                        if response.on_hover_text(page.label()).clicked() {
                            requested_page = Some(page);
                        }
                    }
                });
            });

        let mut central_panel_rect = egui::Rect::NOTHING;
        egui::CentralPanel::default().show(ui, |ui| {
            central_panel_rect = ui.max_rect();
            match self.page {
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
                                        let selected = self.session.context().selected_phenomenon;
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
                Page::Fields => {
                    let (observation, state) = self.session.observation_and_state_mut();
                    pending_commands = self.fields_page.draw(
                        ui,
                        &self.inventory,
                        &snapshot,
                        state,
                        observation,
                        &mut self.workspace_layout,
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
                        )
                        .map(|command| viewport_ui::PendingEdit {
                            command,
                            resume_after_success: false,
                        });
                }
            }
        });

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

fn draw_usf_logo(ui: &mut egui::Ui) {
    let (rect, response) = ui.allocate_exact_size(
        egui::vec2(
            crate::ui::menu::TOOLBAR_BUTTON_SIZE,
            crate::ui::menu::TOOLBAR_BUTTON_SIZE,
        ),
        egui::Sense::hover(),
    );
    let center = rect.center();
    let color = ui.visuals().strong_text_color();
    let stroke = egui::Stroke::new(1.5, color);
    let painter = ui.painter();
    painter.circle_stroke(center, 7.0, stroke);
    painter.line_segment(
        [
            center + egui::vec2(-4.5, 4.5),
            center + egui::vec2(4.5, -4.5),
        ],
        stroke,
    );
    painter.circle_filled(center + egui::vec2(4.0, -4.0), 2.0, color);
    response.on_hover_text("USF");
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
    for command in crate::ui::pages::phenomena::draw_property_controls(ui, phenomenon, definition) {
        let _ = session.apply(command);
    }
}
