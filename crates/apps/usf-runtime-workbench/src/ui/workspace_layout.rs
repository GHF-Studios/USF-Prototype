//! Shared, workbench-owned allocation for browse, view, and inspect regions.
//!
//! This module contains presentation state only. It does not own observation,
//! camera, or simulation state.

use eframe::egui::{self, Pos2, Rect, Sense, UiBuilder};

const MAIN_MIN_WIDTH: f32 = 500.0;
const BROWSE_MIN_WIDTH: f32 = 160.0;
const INSPECT_MIN_WIDTH: f32 = 190.0;
const COMPACT_BREAKPOINT: f32 = 1_050.0;
pub const NAVIGATOR_WIDTH: f32 = crate::ui::menu::TOOLBAR_BUTTON_SIZE + 16.0;
const SPLITTER_WIDTH: f32 = 6.0;

#[derive(Clone, Debug)]
pub struct WorkspaceLayoutState {
    pub browse_visible: bool,
    pub inspect_visible: bool,
    pub browse_width: f32,
    pub inspect_width: f32,
    splitter_xs: [Option<f32>; 2],
}

impl Default for WorkspaceLayoutState {
    fn default() -> Self {
        Self {
            browse_visible: true,
            inspect_visible: true,
            browse_width: 220.0,
            inspect_width: 285.0,
            splitter_xs: [None, None],
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct WorkspacePaneRects {
    pub browse: Option<Rect>,
    pub view: Rect,
    pub inspector: Option<Rect>,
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

pub fn paint_vertical_divider(ui: &egui::Ui, x: f32, y_range: egui::Rangef) {
    let stroke = ui.visuals().widgets.noninteractive.bg_stroke;
    let overlap = stroke.width;
    let painter = ui.ctx().layer_painter(egui::LayerId::new(
        egui::Order::Foreground,
        egui::Id::unique("workspace_dividers"),
    ));
    painter.vline(
        x,
        egui::Rangef::new(y_range.min - overlap, y_range.max + overlap),
        stroke,
    );
}

impl Default for WorkspacePaneRects {
    fn default() -> Self {
        Self {
            browse: None,
            view: Rect::NOTHING,
            inspector: None,
            browse_splitter: None,
            inspect_splitter: None,
        }
    }
}

impl WorkspaceLayoutState {
    pub fn is_compact_window(width: f32) -> bool {
        width - NAVIGATOR_WIDTH < COMPACT_BREAKPOINT
    }

    /// Allocate the active page's shared Browse / View / Inspect workspace.
    pub fn begin(&mut self, ui: &mut egui::Ui) -> WorkspacePaneRects {
        let panes = self.allocate(ui.available_rect_before_wrap());
        self.interact(ui, &panes);
        panes
    }

    pub fn draw_browser_toggle(&mut self, ui: &mut egui::Ui, compact: bool) {
        if crate::ui::menu::toggle_button(
            ui,
            "Browser",
            crate::ui::menu::ToolbarIcon::Browser,
            self.browse_visible,
        )
        .clicked()
        {
            if compact {
                if self.browse_visible {
                    self.browse_visible = false;
                    self.inspect_visible = false;
                } else {
                    self.browse_visible = true;
                    self.inspect_visible = false;
                }
            } else {
                self.browse_visible = !self.browse_visible;
            }
        }
    }

    pub fn draw_inspector_toggle(&mut self, ui: &mut egui::Ui, compact: bool) {
        if crate::ui::menu::toggle_button(
            ui,
            "Inspector",
            crate::ui::menu::ToolbarIcon::Inspector,
            self.inspect_visible && (!compact || !self.browse_visible),
        )
        .clicked()
        {
            if compact {
                if self.inspect_visible && !self.browse_visible {
                    self.inspect_visible = false;
                } else {
                    self.inspect_visible = true;
                    self.browse_visible = false;
                }
            } else {
                self.inspect_visible = !self.inspect_visible;
            }
        }
    }

    /// Allocate panes while keeping the main view at least 500×350 whenever
    /// the workbench itself offers that much space.
    pub fn allocate(&self, available: Rect) -> WorkspacePaneRects {
        let compact = available.width() < COMPACT_BREAKPOINT;
        let mut result = WorkspacePaneRects {
            ..Default::default()
        };
        if compact {
            let show_browse = self.browse_visible;
            let show_inspector = self.inspect_visible && !self.browse_visible;
            let content = available;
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

    /// Draw splitters, updating only presentation widths and visibility.
    pub fn interact(&mut self, ui: &mut egui::Ui, panes: &WorkspacePaneRects) {
        self.splitter_xs = [
            panes.browse_splitter.map(|rect| rect.center().x),
            panes.inspect_splitter.map(|rect| rect.center().x),
        ];
        if let Some(rect) = panes.browse_splitter {
            let response = ui.interact(rect, ui.scope_id().with("browse_splitter"), Sense::drag());
            let response = response.on_hover_cursor(egui::CursorIcon::ResizeHorizontal);
            self.browse_width = (self.browse_width + response.drag_delta().x).max(BROWSE_MIN_WIDTH);
        }
        if let Some(rect) = panes.inspect_splitter {
            let response = ui.interact(rect, ui.scope_id().with("inspect_splitter"), Sense::drag());
            let response = response.on_hover_cursor(egui::CursorIcon::ResizeHorizontal);
            self.inspect_width =
                (self.inspect_width - response.drag_delta().x).max(INSPECT_MIN_WIDTH);
        }
    }

    pub fn paint_splitters(&self, ui: &egui::Ui, panel_rect: Rect) {
        let overlap = ui.visuals().widgets.noninteractive.bg_stroke.width * 0.5;
        let y_range = egui::Rangef::new(panel_rect.top() - overlap, panel_rect.bottom() + overlap);
        for x in self.splitter_xs.into_iter().flatten() {
            paint_vertical_divider(ui, x, y_range);
        }
    }
}
