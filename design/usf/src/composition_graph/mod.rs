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
    FieldBinding, FieldUse, Graph, GraphError, Node, NodeId, RustCall, ValueConnection,
    ValueInput, ValueTransfer,
};
