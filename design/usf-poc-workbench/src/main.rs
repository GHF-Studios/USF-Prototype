mod app;

fn main() -> eframe::Result {
    usf_runtime_workbench::run_native(
        "USF Runtime Workbench · Gravity POC",
        app::PocWorkbench::new(42),
    )
}
