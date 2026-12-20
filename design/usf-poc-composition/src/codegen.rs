use std::collections::BTreeMap;

use crate::{RustCall, ValueTransfer};

/// Emit ordinary Rust statements for the graph's validated call sequence.
pub fn generate_rust_body(calls: &[RustCall]) -> String {
    let output_locals: BTreeMap<_, _> = calls
        .iter()
        .enumerate()
        .flat_map(|(node_index, call)| {
            call.outputs
                .iter()
                .enumerate()
                .map(move |(output_index, port)| {
                    (
                        (call.node.clone(), port.clone()),
                        format!("_node_{node_index}_output_{output_index}"),
                    )
                })
        })
        .collect();

    calls
        .iter()
        .map(|call| {
            let generic_types = if call.field_key_types.is_empty() {
                String::new()
            } else {
                format!("::<{}>", call.field_key_types.join(", "))
            };
            let inputs = call
                .inputs
                .iter()
                .map(|input| {
                    let local = output_locals
                        .get(&(input.source_node.clone(), input.source_port.clone()))
                        .expect("validated input has a generated source local")
                        .clone();
                    match input.transfer {
                        ValueTransfer::Move => local,
                        ValueTransfer::Clone => format!("{local}.clone()"),
                    }
                })
                .collect::<Vec<_>>();
            let args = if inputs.is_empty() {
                String::new()
            } else {
                format!(", {}", inputs.join(", "))
            };
            let invocation = format!("{}{}(context{})", call.path, generic_types, args);

            match call.outputs.len() {
                0 => format!("    let () = {invocation};\n"),
                1 => {
                    let local = output_locals
                        .get(&(call.node.clone(), call.outputs[0].clone()))
                        .expect("declared output has a generated local");
                    format!("    let {local} = {invocation};\n")
                }
                _ => {
                    let locals = call
                        .outputs
                        .iter()
                        .map(|port| {
                            output_locals
                                .get(&(call.node.clone(), port.clone()))
                                .expect("declared output has a generated local")
                                .as_str()
                        })
                        .collect::<Vec<_>>()
                        .join(", ");
                    format!("    let ({locals}) = {invocation};\n")
                }
            }
        })
        .collect()
}
