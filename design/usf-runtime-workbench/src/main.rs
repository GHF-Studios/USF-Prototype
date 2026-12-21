mod canvas_navigation;
mod pages;
mod runtime;
mod selection;
mod session;
mod viewport;
mod viewport_ui;
mod visualization;
mod workspace_layout;

fn main() -> eframe::Result {
    let session = session::WorkbenchSession::new(usf_poc::gravity_poc(), 42);
    runtime::run_native("USF Runtime Workbench", session)
}
