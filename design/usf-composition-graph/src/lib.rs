//! Compile-time Rust composition tooling shared by the graph editor and POC
//! build script. This crate describes and validates Rust calls and emits Rust
//! statements; it is not part of USF's semantic Core.

mod catalog;
mod codegen;
mod graph;

pub use catalog::{
    Catalog, CatalogDocument, CatalogError, CatalogResolveError, FieldPort, ResolvedRustUnit,
    RustUnit, RustUnitVariant, ValuePort,
};
pub use codegen::generate_rust_body;
pub use graph::{
    AccessMode, CompiledDescription, CompiledFieldUse, CompiledNode, CompiledValueInput,
    FieldBinding, FieldUse, Graph, GraphError, Node, NodeId, RustCall, ValueConnection, ValueInput,
    ValueTransfer,
};
