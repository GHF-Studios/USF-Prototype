mod canvas_navigation;
mod pages;
mod runtime;
mod selection;
mod session;
mod viewport;
mod viewport_ui;
mod visualization;
mod workspace_layout;

use crate::runtime_api::UniverseState;
use session::WorkbenchSession;

pub fn run_native(title: &'static str, state: Box<dyn UniverseState>) -> eframe::Result {
    runtime::run_native(title, WorkbenchSession::from_state(state))
}
