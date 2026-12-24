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
mod visualization;
mod workspace_layout;

use crate::runtime_api::{DefinitionInventory, UniverseState};
use session::WorkbenchSession;

pub fn run_native(
    title: &'static str,
    state: Box<dyn UniverseState>,
    inventory: DefinitionInventory,
) -> eframe::Result {
    runtime::run_native(title, WorkbenchSession::from_state(state), inventory)
}
