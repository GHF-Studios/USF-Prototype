use std::{env, fs, path::PathBuf};

use usf_poc_composition::{Catalog, Graph};

fn main() {
    let graph_path =
        PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").unwrap()).join("graphs/gravity.toml");
    println!("cargo:rerun-if-changed={}", graph_path.display());

    let source = fs::read_to_string(&graph_path).expect("read gravity graph");
    let graph: Graph = toml::from_str(&source).expect("parse gravity graph");
    let catalog = Catalog::gravity_poc().expect("build gravity Rust unit catalogue");
    let calls = graph.ordered_rust_paths(&catalog).unwrap_or_else(|errors| {
        panic!(
            "invalid gravity graph: {}",
            errors
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join("; ")
        )
    });

    let body = calls
        .iter()
        .map(|path| format!("    {path}(context);\n"))
        .collect::<String>();
    let generated = format!(
        "pub(super) fn apply_graph(context: &mut crate::composition::Context<'_, '_>) {{\n{body}}}\n"
    );
    let out_dir = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    fs::write(out_dir.join("gravity_graph.rs"), generated).expect("write generated gravity graph");
}
