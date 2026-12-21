//! Shared, workbench-owned allocation for browse, view, and inspect regions.
//!
//! This module contains presentation state only. It does not own observation,
//! camera, or simulation state.

use eframe::egui::{self, Align, Layout, Pos2, Rect, Sense, UiBuilder, Vec2};

const MAIN_MIN_WIDTH: f32 = 500.0;
#[cfg(test)]
const MAIN_MIN_HEIGHT: f32 = 350.0;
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
    #[cfg(test)]
    pub compact: bool,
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
            #[cfg(test)]
            compact: false,
        }
    }
}

impl WorkspaceLayoutState {
    /// Allocate panes while keeping the main view at least 500×350 whenever
    /// the workbench itself offers that much space.
    pub fn allocate(&self, available: Rect) -> WorkspacePaneRects {
        let compact = available.width() < COMPACT_BREAKPOINT;
        let mut result = WorkspacePaneRects {
            #[cfg(test)]
            compact,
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

#[cfg(test)]
mod tests {
    use super::*;

    fn run_interaction_frame(
        context: &egui::Context,
        state: &mut WorkspaceLayoutState,
        size: Vec2,
        events: Vec<egui::Event>,
    ) -> WorkspacePaneRects {
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
            events,
            ..Default::default()
        };
        let mut panes = WorkspacePaneRects::default();
        let mut output = context.run_ui(input, |ui| {
            egui::CentralPanel::default().show(ui, |ui| {
                panes = state.allocate(ui.available_rect_before_wrap());
                state.interact(ui, &panes);
            });
        });
        output.textures_delta.clear();
        panes
    }

    fn move_pointer(position: Pos2) -> egui::Event {
        egui::Event::PointerMoved(position)
    }

    fn pointer_button(position: Pos2, pressed: bool) -> egui::Event {
        egui::Event::PointerButton {
            pos: position,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        }
    }

    fn assert_non_overlapping(panes: WorkspacePaneRects) {
        for side in [panes.browse, panes.inspector].into_iter().flatten() {
            let non_overlapping = if panes.compact {
                side.max.x <= panes.view.min.x
            } else if side.center().x < panes.view.center().x {
                side.max.x <= panes.view.min.x
            } else {
                panes.view.max.x <= side.min.x
            };
            assert!(non_overlapping, "side pane overlaps main view: {panes:?}");
        }
    }

    #[test]
    fn full_size_shows_three_non_overlapping_useful_panes() {
        let state = WorkspaceLayoutState::default();
        let panes = state.allocate(Rect::from_min_size(Pos2::ZERO, Vec2::new(1440.0, 900.0)));
        assert!(!panes.compact);
        assert!(panes.browse.is_some());
        assert!(panes.inspector.is_some());
        assert!(panes.view.width() >= MAIN_MIN_WIDTH, "{:?}", panes.view);
        assert!(panes.view.height() >= MAIN_MIN_HEIGHT, "{:?}", panes.view);
        assert_non_overlapping(panes);
    }

    #[test]
    fn constrained_size_uses_drawer_tabs_and_preserves_a_useful_view() {
        let state = WorkspaceLayoutState::default();
        let panes = state.allocate(Rect::from_min_size(Pos2::ZERO, Vec2::new(960.0, 640.0)));
        assert!(panes.compact);
        assert!(panes.browse_tab.is_some() && panes.inspect_tab.is_some());
        assert!(panes.browse.is_some());
        assert!(panes.inspector.is_none());
        assert!(panes.view.width() >= MAIN_MIN_WIDTH, "{:?}", panes.view);
        assert!(panes.view.height() >= MAIN_MIN_HEIGHT, "{:?}", panes.view);
        assert_non_overlapping(panes);
    }

    #[test]
    fn compact_drawer_tabs_switch_between_browse_and_inspect() {
        let context = egui::Context::default();
        let mut state = WorkspaceLayoutState::default();
        let size = Vec2::new(960.0, 640.0);
        let initial = run_interaction_frame(&context, &mut state, size, vec![]);
        let inspect = initial.inspect_tab.unwrap().center();
        run_interaction_frame(&context, &mut state, size, vec![move_pointer(inspect)]);
        run_interaction_frame(
            &context,
            &mut state,
            size,
            vec![pointer_button(inspect, true)],
        );
        run_interaction_frame(
            &context,
            &mut state,
            size,
            vec![pointer_button(inspect, false)],
        );

        let panes = state.allocate(Rect::from_min_size(Pos2::ZERO, size));
        assert!(panes.browse.is_none());
        assert!(panes.inspector.is_some());
        assert!(panes.view.width() >= MAIN_MIN_WIDTH);
        assert_non_overlapping(panes);

        let browse = panes.browse_tab.unwrap().center();
        run_interaction_frame(&context, &mut state, size, vec![move_pointer(browse)]);
        run_interaction_frame(
            &context,
            &mut state,
            size,
            vec![pointer_button(browse, true)],
        );
        run_interaction_frame(
            &context,
            &mut state,
            size,
            vec![pointer_button(browse, false)],
        );

        let panes = state.allocate(Rect::from_min_size(Pos2::ZERO, size));
        assert!(panes.browse.is_some());
        assert!(panes.inspector.is_none());
        assert!(panes.view.width() >= MAIN_MIN_WIDTH);
        assert_non_overlapping(panes);
    }

    #[test]
    fn desktop_splitter_drag_changes_browse_width() {
        let context = egui::Context::default();
        let mut state = WorkspaceLayoutState::default();
        let size = Vec2::new(1440.0, 900.0);
        let panes = run_interaction_frame(&context, &mut state, size, vec![]);
        let splitter = panes.browse_splitter.unwrap().center();
        run_interaction_frame(&context, &mut state, size, vec![move_pointer(splitter)]);
        run_interaction_frame(
            &context,
            &mut state,
            size,
            vec![pointer_button(splitter, true)],
        );
        run_interaction_frame(
            &context,
            &mut state,
            size,
            vec![move_pointer(splitter + Vec2::new(40.0, 0.0))],
        );
        run_interaction_frame(
            &context,
            &mut state,
            size,
            vec![pointer_button(splitter + Vec2::new(40.0, 0.0), false)],
        );

        assert_eq!(state.browse_width, 260.0);
        let panes = state.allocate(Rect::from_min_size(Pos2::ZERO, size));
        assert!((panes.browse.unwrap().width() - 260.0).abs() < 0.1);
        assert_non_overlapping(panes);
    }
}
