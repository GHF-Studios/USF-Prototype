mod app;
mod runtime;
mod session;

fn main() -> eframe::Result {
    runtime::run_native(
        "USF Runtime Workbench · Gravity POC",
        app::PocWorkbench::new(42),
    )
}
