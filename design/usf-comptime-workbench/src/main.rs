mod graph_editor;

use std::path::PathBuf;

use eframe::egui;
use graph_editor::GraphEditor;
use usf_poc_composition::Catalog;

fn main() -> eframe::Result {
    let graph_path =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../usf-poc/graphs/gravity.toml");
    let editor = match Catalog::gravity_poc() {
        Ok(catalog) => GraphEditor::load(graph_path.clone(), catalog),
        Err(error) => Err(format!("load Rust unit catalogue: {error}")),
    }
    .unwrap_or_else(|error| GraphEditor::failed(graph_path, error));

    eframe::run_native(
        "USF Compile-time Workbench",
        eframe::NativeOptions {
            viewport: egui::ViewportBuilder::default()
                .with_inner_size([1280.0, 800.0])
                .with_min_inner_size([900.0, 600.0]),
            ..Default::default()
        },
        Box::new(move |_| Ok(Box::new(editor))),
    )
}
