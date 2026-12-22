mod canvas_navigation;
mod pages;
mod runtime;
mod selection;
mod session;
mod viewport;
mod viewport_ui;
mod visualization;
mod workspace_layout;

use session::WorkbenchSession;
use usf_runtime_workbench_api::UniverseState;

pub fn run_native(title: &'static str, state: Box<dyn UniverseState>) -> eframe::Result {
    runtime::run_native(title, WorkbenchSession::from_state(state))
}
