//! Data-only descriptions of the concepts authored by a Universe Definition.
//!
//! These records make content definitions inspectable without prescribing
//! storage, execution, serialization, or a runtime registry. Their references
//! describe authored relationships; they do not prove that implementations
//! satisfy those relationships.

/// Explicit authored descriptions exposed by one Universe Definition.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DefinitionInventory {
    pub phenomenon_types: Vec<PhenomenonTypeDefinition>,
    pub fields: Vec<FieldDefinition>,
    pub kernels: Vec<KernelDefinition>,
    pub classifiers: Vec<ClassifierDefinition>,
    pub semantic_states: Vec<SemanticStateDefinition>,
}

/// A content-defined kind of Phenomenon, distinct from its runtime instances.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PhenomenonTypeDefinition {
    pub id: String,
    pub name: String,
    /// Rust diagnostic type name; not a stable identity or reflection handle.
    pub rust_type: String,
    pub description: String,
    pub properties: Vec<DefinitionProperty>,
    pub manifested_by_fields: Vec<String>,
}

/// A stored or computed Field declared by the content.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FieldDefinition {
    pub id: String,
    pub name: String,
    /// Rust diagnostic type name; not a stable identity or reflection handle.
    pub rust_type: String,
    pub address_type: String,
    pub value_type: String,
    pub description: String,
    pub kind: FieldDefinitionKind,
    pub source_field_ids: Vec<String>,
}

/// Whether a Field stores values or computes them from declared source Fields.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FieldDefinitionKind {
    Stored,
    Computed,
}

/// A typed Rust Kernel and the content dependencies it declares.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KernelDefinition {
    pub id: String,
    pub name: String,
    /// Rust diagnostic type name; not a stable identity or reflection handle.
    pub rust_type: String,
    pub description: String,
    pub input_field_ids: Vec<String>,
    pub input_phenomenon_type_ids: Vec<String>,
    pub output_field_ids: Vec<String>,
}

/// A classifier declaration and the Rust type returned by its evaluation.
/// The result may be evidence consumed by other content logic rather than a
/// Semantic State value.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClassifierDefinition {
    pub id: String,
    pub name: String,
    /// Rust diagnostic type name; not a stable identity or reflection handle.
    pub rust_type: String,
    pub description: String,
    pub input_field_ids: Vec<String>,
    pub input_phenomenon_type_ids: Vec<String>,
    pub result_rust_type: String,
}

/// A declared schema for content-defined Semantic State.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SemanticStateDefinition {
    pub id: String,
    pub name: String,
    /// Rust diagnostic type name; not a stable identity or reflection handle.
    pub rust_type: String,
    pub description: String,
    pub properties: Vec<DefinitionProperty>,
}

/// One explicitly described named property in a Phenomenon or Semantic State.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DefinitionProperty {
    pub name: String,
    /// Rust diagnostic type name; not a stable identity or reflection handle.
    pub rust_type: String,
    pub description: String,
}
