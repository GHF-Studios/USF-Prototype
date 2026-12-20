use std::{env, fs, path::PathBuf};

use usf_poc_composition::{Catalog, Graph};

fn main() {
    let graph_path =
        PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").unwrap()).join("graphs/gravity.toml");
    let units_path =
        PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").unwrap()).join("graphs/rust-units.toml");
    println!("cargo:rerun-if-changed={}", graph_path.display());
    println!("cargo:rerun-if-changed={}", units_path.display());

    let source = fs::read_to_string(&graph_path).expect("read gravity graph");
    let graph: Graph = toml::from_str(&source).expect("parse gravity graph");
    let units = fs::read_to_string(&units_path).expect("read Rust unit catalogue");
    let catalog = Catalog::from_toml(&units).expect("parse Rust unit catalogue");
    let calls = graph.ordered_rust_calls(&catalog).unwrap_or_else(|errors| {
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
        .map(|call| {
            let generic_types = if call.field_key_types.is_empty() {
                String::new()
            } else {
                format!("::<{}>", call.field_key_types.join(", "))
            };
            format!("    {}{}(context);\n", call.path, generic_types)
        })
        .collect::<String>();
    let generated = format!(
        "pub(super) fn apply_graph(context: &mut crate::composition::Context<'_, '_>) {{\n{body}}}\n"
    );
    let out_dir = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    fs::write(out_dir.join("gravity_graph.rs"), generated).expect("write generated gravity graph");
}
