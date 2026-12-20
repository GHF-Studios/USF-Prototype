mod graph_editor;

use std::path::PathBuf;

use eframe::egui;
use graph_editor::GraphEditor;
use usf_poc::composition_graph::Catalog;

fn main() -> eframe::Result {
    let graph_path =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../usf-poc/graphs/gravity.toml");
    let units_path =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../usf-poc/graphs/rust-units.toml");
    let catalog_source = std::fs::read_to_string(&units_path)
        .map_err(|error| format!("{}: {error}", units_path.display()));
    let editor = match catalog_source.and_then(|source| Catalog::from_toml(&source)) {
        Ok(catalog) => match GraphEditor::load(graph_path.clone(), catalog.clone()) {
            Ok(editor) => editor,
            Err(error) => GraphEditor::failed(graph_path, error, catalog),
        },
        Err(error) => GraphEditor::failed(
            graph_path,
            format!("load Rust unit catalogue: {error}"),
            Catalog::default(),
        ),
    };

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
