mod graph_editor;

use std::path::PathBuf;

use eframe::egui;
use graph_editor::GraphEditor;
use usf_rust_composition_graph::{Catalog, CatalogDocument};

fn main() -> eframe::Result {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    let editor = match args.as_slice() {
        [graph, units] => {
            let graph_path = PathBuf::from(graph);
            let units_path = PathBuf::from(units);
            let catalog = std::fs::read_to_string(&units_path)
                .map_err(|error| format!("{}: {error}", units_path.display()))
                .and_then(|source| {
                    toml::from_str::<CatalogDocument>(&source)
                        .map_err(|error| format!("{}: {error}", units_path.display()))
                })
                .and_then(|document| {
                    Catalog::try_new(document.units).map_err(|error| error.to_string())
                });
            match catalog {
                Ok(catalog) => match GraphEditor::load(graph_path.clone(), catalog.clone()) {
                    Ok(editor) => editor,
                    Err(error) => GraphEditor::failed(graph_path, error, catalog),
                },
                Err(error) => GraphEditor::failed(
                    graph_path,
                    format!("load Rust unit catalogue: {error}"),
                    Catalog::default(),
                ),
            }
        }
        _ => GraphEditor::failed(
            PathBuf::from("graph.toml"),
            "Usage: usf-definition-workbench <graph.toml> <rust-units.toml>".into(),
            Catalog::default(),
        ),
    };

    eframe::run_native(
        "USF Definition Workbench",
        eframe::NativeOptions {
            viewport: egui::ViewportBuilder::default()
                .with_inner_size([1280.0, 800.0])
                .with_min_inner_size([900.0, 600.0]),
            ..Default::default()
        },
        Box::new(move |_| Ok(Box::new(editor))),
    )
}
