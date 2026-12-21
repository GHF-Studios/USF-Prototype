//! Backend-neutral descriptions of the concepts authored by a Universe Definition.
//!
//! These records make declared content inspectable. They do not register,
//! execute, validate, or reflect over the Rust implementations they describe.

/// Explicit authored descriptions exposed by one Universe Definition.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DefinitionInventory {
    pub phenomenon_types: Vec<PhenomenonTypeDefinition>,
    pub fields: Vec<FieldDefinition>,
    pub classifiers: Vec<ClassifierDefinition>,
    pub semantic_states: Vec<SemanticStateDefinition>,
}

/// A content-defined kind of Phenomenon, distinct from its runtime instances.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PhenomenonTypeDefinition {
    pub id: String,
    pub name: String,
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

/// A classifier declaration and the semantic-state schema it produces.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClassifierDefinition {
    pub id: String,
    pub name: String,
    pub rust_type: String,
    pub description: String,
    pub input_field_ids: Vec<String>,
    pub output_semantic_state_id: String,
}

/// A declared schema for content-defined semantic state.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SemanticStateDefinition {
    pub id: String,
    pub name: String,
    pub rust_type: String,
    pub description: String,
    pub properties: Vec<DefinitionProperty>,
}

/// One explicitly described named property in a Phenomenon or semantic state.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DefinitionProperty {
    pub name: String,
    pub rust_type: String,
    pub description: String,
}

#[cfg(test)]
mod tests {
    use super::{
        ClassifierDefinition, DefinitionInventory, DefinitionProperty, FieldDefinition,
        FieldDefinitionKind, PhenomenonTypeDefinition, SemanticStateDefinition,
    };

    #[test]
    fn inventory_describes_distinct_categories_and_their_references() {
        let inventory = DefinitionInventory {
            phenomenon_types: vec![PhenomenonTypeDefinition {
                id: "point-mass".into(),
                name: "Point Mass".into(),
                rust_type: "PointMass".into(),
                description: "A mass-bearing phenomenon.".into(),
                properties: vec![DefinitionProperty {
                    name: "mass".into(),
                    rust_type: "f64".into(),
                    description: "Mass in kilograms.".into(),
                }],
                manifested_by_fields: vec!["point-masses".into()],
            }],
            fields: vec![
                FieldDefinition {
                    id: "point-masses".into(),
                    name: "Point Masses".into(),
                    rust_type: "PointMasses".into(),
                    address_type: "SpatialScale".into(),
                    value_type: "Vec<PointMass>".into(),
                    description: "Stored masses by scale.".into(),
                    kind: FieldDefinitionKind::Stored,
                    source_field_ids: vec![],
                },
                FieldDefinition {
                    id: "gravity".into(),
                    name: "Gravity".into(),
                    rust_type: "GravitationalField".into(),
                    address_type: "Vec3".into(),
                    value_type: "Vec3".into(),
                    description: "Acceleration from masses.".into(),
                    kind: FieldDefinitionKind::Computed,
                    source_field_ids: vec!["point-masses".into()],
                },
            ],
            classifiers: vec![ClassifierDefinition {
                id: "orbital-classifier".into(),
                name: "Orbital Classifier".into(),
                rust_type: "OrbitalClassifier".into(),
                description: "Classifies isolated two-body motion.".into(),
                input_field_ids: vec!["point-masses".into()],
                output_semantic_state_id: "orbital-state".into(),
            }],
            semantic_states: vec![SemanticStateDefinition {
                id: "orbital-state".into(),
                name: "Orbital State".into(),
                rust_type: "OrbitalSemanticState".into(),
                description: "Current derived orbital classification.".into(),
                properties: vec![DefinitionProperty {
                    name: "classification".into(),
                    rust_type: "OrbitClassification".into(),
                    description: "Recognized orbital regime.".into(),
                }],
            }],
        };

        assert_eq!(
            inventory.phenomenon_types[0].manifested_by_fields,
            ["point-masses"]
        );
        assert_eq!(inventory.phenomenon_types[0].properties[0].rust_type, "f64");
        assert_eq!(inventory.fields[0].kind, FieldDefinitionKind::Stored);
        assert_eq!(inventory.fields[1].kind, FieldDefinitionKind::Computed);
        assert_eq!(inventory.fields[1].source_field_ids, ["point-masses"]);
        assert_eq!(inventory.classifiers[0].input_field_ids, ["point-masses"]);
        assert_eq!(
            inventory.classifiers[0].output_semantic_state_id,
            "orbital-state"
        );
        assert_eq!(
            inventory.semantic_states[0].properties[0].name,
            "classification"
        );
    }
}
