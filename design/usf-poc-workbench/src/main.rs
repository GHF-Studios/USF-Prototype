mod app;
mod runtime;

fn main() -> eframe::Result {
    runtime::run_native(
        "USF Runtime Workbench · Gravity POC",
        app::PocWorkbench::new(42),
    )
}
