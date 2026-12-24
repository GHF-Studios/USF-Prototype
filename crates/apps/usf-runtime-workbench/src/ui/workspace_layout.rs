//! Shared, workbench-owned allocation for browse, view, and inspect regions.
//!
//! This module contains presentation state only. It does not own observation,
//! camera, or simulation state.

use eframe::egui::{self, Align, Layout, Pos2, Rect, Sense, UiBuilder, Vec2};

const MAIN_MIN_WIDTH: f32 = 500.0;
const BROWSE_MIN_WIDTH: f32 = 160.0;
const INSPECT_MIN_WIDTH: f32 = 190.0;
const COMPACT_BREAKPOINT: f32 = 1_050.0;
const DRAWER_BAR_HEIGHT: f32 = 30.0;
const SPLITTER_WIDTH: f32 = 6.0;

#[derive(Clone, Debug)]
pub struct WorkspaceLayoutState {
    pub browse_visible: bool,
    pub inspect_visible: bool,
    pub browse_width: f32,
    pub inspect_width: f32,
}

impl Default for WorkspaceLayoutState {
    fn default() -> Self {
        Self {
            browse_visible: true,
            inspect_visible: true,
            browse_width: 220.0,
            inspect_width: 285.0,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct WorkspacePaneRects {
    pub browse: Option<Rect>,
    pub view: Rect,
    pub inspector: Option<Rect>,
    pub browse_tab: Option<Rect>,
    pub inspect_tab: Option<Rect>,
    pub browse_splitter: Option<Rect>,
    pub inspect_splitter: Option<Rect>,
}

/// Draw an absolutely positioned workspace pane without allocating that pane
/// again in the parent's normal layout flow.
pub fn show_pane<R>(
    ui: &mut egui::Ui,
    rect: Rect,
    add_contents: impl FnOnce(&mut egui::Ui) -> R,
) -> R {
    let mut pane = ui.new_child(UiBuilder::new().max_rect(rect));
    add_contents(&mut pane)
}

impl Default for WorkspacePaneRects {
    fn default() -> Self {
        Self {
            browse: None,
            view: Rect::NOTHING,
            inspector: None,
            browse_tab: None,
            inspect_tab: None,
            browse_splitter: None,
            inspect_splitter: None,
        }
    }
}

impl WorkspaceLayoutState {
    /// Allocate the active page's shared Browse / View / Inspect workspace.
    pub fn begin(&mut self, ui: &mut egui::Ui) -> WorkspacePaneRects {
        let panes = self.allocate(ui.available_rect_before_wrap());
        self.interact(ui, &panes);
        panes
    }

    /// Show the one shared control for changing Browse and Inspect visibility.
    pub fn draw_menu(&mut self, ui: &mut egui::Ui) {
        crate::ui::menu::toolbar(ui, "Panes", crate::ui::menu::ToolbarIcon::Panes, |ui| {
            ui.checkbox(&mut self.browse_visible, "Browse");
            ui.checkbox(&mut self.inspect_visible, "Inspect");
        });
    }

    /// Allocate panes while keeping the main view at least 500×350 whenever
    /// the workbench itself offers that much space.
    pub fn allocate(&self, available: Rect) -> WorkspacePaneRects {
        let compact = available.width() < COMPACT_BREAKPOINT;
        let mut result = WorkspacePaneRects {
            ..Default::default()
        };
        if compact {
            let bar = Rect::from_min_size(
                available.min,
                Vec2::new(available.width(), DRAWER_BAR_HEIGHT.min(available.height())),
            );
            result.browse_tab = Some(Rect::from_min_size(
                bar.min,
                Vec2::new((bar.width() / 2.0).floor(), bar.height()),
            ));
            result.inspect_tab = Some(Rect::from_min_max(
                Pos2::new(bar.center().x, bar.min.y),
                bar.max,
            ));
            let content = Rect::from_min_max(Pos2::new(available.min.x, bar.max.y), available.max);
            let show_browse = self.browse_visible;
            let show_inspector = self.inspect_visible && !self.browse_visible;
            let side_width = if show_browse {
                Some(self.browse_width.clamp(
                    BROWSE_MIN_WIDTH,
                    (content.width() - MAIN_MIN_WIDTH - SPLITTER_WIDTH).max(BROWSE_MIN_WIDTH),
                ))
            } else if show_inspector {
                Some(self.inspect_width.clamp(
                    INSPECT_MIN_WIDTH,
                    (content.width() - MAIN_MIN_WIDTH - SPLITTER_WIDTH).max(INSPECT_MIN_WIDTH),
                ))
            } else {
                None
            };
            if let Some(width) = side_width {
                let side = Rect::from_min_max(
                    content.min,
                    Pos2::new(content.min.x + width, content.max.y),
                );
                let split = Rect::from_min_max(
                    Pos2::new(side.max.x, side.min.y),
                    Pos2::new((side.max.x + SPLITTER_WIDTH).min(content.max.x), side.max.y),
                );
                let view = Rect::from_min_max(Pos2::new(split.max.x, content.min.y), content.max);
                if show_browse {
                    result.browse = Some(side);
                    result.browse_splitter = Some(split);
                } else {
                    result.inspector = Some(side);
                    result.inspect_splitter = Some(split);
                }
                result.view = view;
            } else {
                result.view = content;
            }
        } else {
            let mut left = available.min.x;
            let mut right = available.max.x;
            if self.browse_visible {
                let max_width = (available.width()
                    - MAIN_MIN_WIDTH
                    - if self.inspect_visible {
                        INSPECT_MIN_WIDTH + SPLITTER_WIDTH
                    } else {
                        0.0
                    }
                    - SPLITTER_WIDTH)
                    .max(BROWSE_MIN_WIDTH);
                let width = self.browse_width.clamp(BROWSE_MIN_WIDTH, max_width);
                result.browse = Some(Rect::from_min_max(
                    available.min,
                    Pos2::new(left + width, available.max.y),
                ));
                left += width;
                result.browse_splitter = Some(Rect::from_min_max(
                    Pos2::new(left, available.min.y),
                    Pos2::new(left + SPLITTER_WIDTH, available.max.y),
                ));
                left += SPLITTER_WIDTH;
            }
            if self.inspect_visible {
                let max_width = (available.width()
                    - MAIN_MIN_WIDTH
                    - (left - available.min.x)
                    - SPLITTER_WIDTH)
                    .max(INSPECT_MIN_WIDTH);
                let width = self.inspect_width.clamp(INSPECT_MIN_WIDTH, max_width);
                right -= width;
                result.inspect_splitter = Some(Rect::from_min_max(
                    Pos2::new(right - SPLITTER_WIDTH, available.min.y),
                    Pos2::new(right, available.max.y),
                ));
                result.inspector = Some(Rect::from_min_max(
                    Pos2::new(right, available.min.y),
                    available.max,
                ));
                right -= SPLITTER_WIDTH;
            }
            result.view = Rect::from_min_max(
                Pos2::new(left, available.min.y),
                Pos2::new(right, available.max.y),
            );
        }
        result
    }

    /// Draw splitters and compact drawer tabs, updating only presentation widths/visibility.
    pub fn interact(&mut self, ui: &mut egui::Ui, panes: &WorkspacePaneRects) {
        if let Some(rect) = panes.browse_tab {
            ui.scope_builder(UiBuilder::new().max_rect(rect), |ui| {
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    let response = ui.add_sized(
                        ui.available_size(),
                        egui::Button::selectable(self.browse_visible, "Browse"),
                    );
                    if response.clicked() {
                        self.browse_visible = !self.browse_visible || self.inspect_visible;
                        self.inspect_visible = false;
                    }
                });
            });
        }
        if let Some(rect) = panes.inspect_tab {
            ui.scope_builder(UiBuilder::new().max_rect(rect), |ui| {
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    let response = ui.add_sized(
                        ui.available_size(),
                        egui::Button::selectable(
                            self.inspect_visible && !self.browse_visible,
                            "Inspect",
                        ),
                    );
                    if response.clicked() {
                        self.inspect_visible = !self.inspect_visible || self.browse_visible;
                        self.browse_visible = false;
                    }
                });
            });
        }
        if let Some(rect) = panes.browse_splitter {
            let response = ui.interact(rect, ui.scope_id().with("browse_splitter"), Sense::drag());
            let response = response.on_hover_cursor(egui::CursorIcon::ResizeHorizontal);
            ui.painter().vline(
                rect.center().x,
                rect.y_range(),
                ui.visuals().widgets.noninteractive.bg_stroke,
            );
            self.browse_width = (self.browse_width + response.drag_delta().x).max(BROWSE_MIN_WIDTH);
        }
        if let Some(rect) = panes.inspect_splitter {
            let response = ui.interact(rect, ui.scope_id().with("inspect_splitter"), Sense::drag());
            let response = response.on_hover_cursor(egui::CursorIcon::ResizeHorizontal);
            ui.painter().vline(
                rect.center().x,
                rect.y_range(),
                ui.visuals().widgets.noninteractive.bg_stroke,
            );
            self.inspect_width =
                (self.inspect_width - response.drag_delta().x).max(INSPECT_MIN_WIDTH);
        }
    }
}

/// A pane-owned vertical list with a viewport bound to the space left by its header.
/// Keeping that bound in one place prevents overflowing lists from taking the
/// wheel while leaving no visible scroll viewport.
pub fn vertical_scroll(
    ui: &mut egui::Ui,
    id_salt: &'static str,
    add_contents: impl FnOnce(&mut egui::Ui),
) {
    egui::ScrollArea::vertical()
        .id_salt(id_salt)
        .max_height(ui.available_height())
        .show(ui, add_contents);
}
