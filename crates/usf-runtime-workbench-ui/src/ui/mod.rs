mod action_feedback;
mod browser;
mod canvas_navigation;
mod inspector;
mod menu;
mod numeric_field;
mod pages;
mod panel_bar;
mod runtime;
mod selection;
mod session;
mod slider;
mod value_view;
mod view_controls;
mod viewport;
mod viewport_canvas;
mod viewport_toolbar;
mod viewport_ui;
pub mod visualization;
mod workspace_layout;

use session::WorkbenchSession;

pub fn run_native<State>(title: &'static str, state: State) -> eframe::Result
where
    State: crate::runtime::RuntimeAccess + 'static,
{
    runtime::run_native(title, WorkbenchSession::from_state(Box::new(state)))
}

/// Launches with an application-selected runtime implementation.
pub fn run_native_with_boxed_state(
    title: &'static str,
    state: Box<dyn crate::runtime::RuntimeAccess>,
) -> eframe::Result {
    runtime::run_native(title, WorkbenchSession::from_state(state))
}
