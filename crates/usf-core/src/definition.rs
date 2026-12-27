//! Owned descriptions exchanged between hosted content and runtime tools.
//!
//! These are authored descriptions for backend-neutral inspection. They are
//! not simulation identities or executable bindings; content owns the Rust
//! implementations, while this contract gives tools a stable description.

/// Explicit authored descriptions exposed by one Universe Definition.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DefinitionInventory {
    pub phenomenon_types: Vec<PhenomenonTypeDefinition>,
    pub fields: Vec<FieldDefinition>,
    pub kernels: Vec<KernelDefinition>,
    pub classifiers: Vec<ClassifierDefinition>,
    pub semantic_states: Vec<SemanticStateDefinition>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PhenomenonTypeDefinition {
    pub id: String,
    pub name: String,
    pub rust_type: String,
    pub description: String,
    pub properties: Vec<DefinitionProperty>,
    pub manifested_by_fields: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FieldDefinition {
    pub id: String,
    pub name: String,
    pub rust_type: String,
    pub address_type: String,
    pub value_type: String,
    pub description: String,
    pub kind: FieldDefinitionKind,
    pub source_field_ids: Vec<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FieldDefinitionKind {
    Stored,
    Computed,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KernelDefinition {
    pub id: String,
    pub name: String,
    pub rust_type: String,
    pub description: String,
    pub input_field_ids: Vec<String>,
    pub input_phenomenon_type_ids: Vec<String>,
    pub output_field_ids: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClassifierDefinition {
    pub id: String,
    pub name: String,
    pub rust_type: String,
    pub description: String,
    pub input_field_ids: Vec<String>,
    pub input_phenomenon_type_ids: Vec<String>,
    pub result_rust_type: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SemanticStateDefinition {
    pub id: String,
    pub name: String,
    pub rust_type: String,
    pub description: String,
    pub properties: Vec<DefinitionProperty>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DefinitionProperty {
    pub name: String,
    pub rust_type: String,
    pub description: String,
}
