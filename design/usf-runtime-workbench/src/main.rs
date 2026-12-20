mod runtime;
mod session;

fn main() -> eframe::Result {
    let session = session::WorkbenchSession::new(usf_poc::gravity_poc(), 42);
    runtime::run_native("USF Runtime Workbench", session)
}
