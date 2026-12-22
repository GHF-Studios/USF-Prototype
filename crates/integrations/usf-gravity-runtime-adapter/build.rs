use std::{env, fs, path::PathBuf};

use usf_rust_composition_graph::{
    generate_rust_body, AccessMode, Catalog, CatalogDocument, CompiledNode, Graph, ValueTransfer,
};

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
    let document: CatalogDocument = toml::from_str(&units).expect("parse Rust unit catalogue");
    let catalog = Catalog::try_new(document.units).expect("validate Rust unit catalogue");
    let description = graph
        .compiled_description(&catalog)
        .unwrap_or_else(|errors| {
            panic!(
                "invalid gravity graph: {}",
                errors
                    .iter()
                    .map(ToString::to_string)
                    .collect::<Vec<_>>()
                    .join("; ")
            )
        });

    let body = generate_rust_body(&description.calls);
    let generated = format!(
        "pub(super) fn apply_graph(context: &mut crate::composition::Context<'_, '_>) {{\n{body}}}\n{}",
        generate_description(&description.nodes)
    );
    let out_dir = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    fs::write(out_dir.join("gravity_graph.rs"), generated).expect("write generated gravity graph");
}

fn generate_description(nodes: &[CompiledNode]) -> String {
    let nodes = nodes
        .iter()
        .map(|node| {
            let variant = node
                .variant
                .as_deref()
                .map_or_else(|| "None".to_owned(), |value| format!("Some({value:?})"));
            let inputs = node
                .inputs
                .iter()
                .map(|input| {
                    let transfer = match input.transfer {
                        ValueTransfer::Move => "move",
                        ValueTransfer::Clone => "clone",
                    };
                    format!(
                        "crate::composition::CompiledInput {{ port: {:?}, value_type: {:?}, source_node: {:?}, source_port: {:?}, transfer: {:?} }},\n",
                        input.port, input.value_type, input.source_node.0, input.source_port, transfer
                    )
                })
                .collect::<String>();
            let fields = node
                .fields
                .iter()
                .map(|field| {
                    let access = match field.access {
                        AccessMode::Initialize => "initialize",
                        AccessMode::Read => "read",
                        AccessMode::Write => "write",
                        AccessMode::ReadWrite => "read_write",
                    };
                    format!(
                        "crate::composition::CompiledFieldUse {{ binding_id: {:?}, port: {:?}, value_type: {:?}, address_type: {:?}, rust_key_type: {:?}, access: {:?} }},\n",
                        field.binding_id, field.port, field.value_type, field.address_type, field.rust_key_type, access
                    )
                })
                .collect::<String>();
            format!(
                "crate::composition::CompiledNode {{ id: {:?}, unit: {:?}, variant: {variant}, callable: {:?}, inputs: &[{inputs}], fields: &[{fields}] }},\n",
                node.id.0, node.unit, node.callable
            )
        })
        .collect::<String>();
    format!(
        "pub(crate) static COMPILED_GRAPH: &[crate::composition::CompiledNode] = &[\n{nodes}];\n"
    )
}
