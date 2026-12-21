//! Explicit content declarations; Rust implementations remain authoritative.

use super::GravityDefinition;
use crate::phenomena::POINT_MASS_TYPE_ID;
use usf::definition::{
    ClassifierDefinition, DefinitionInventory, DefinitionProperty, FieldDefinition,
    FieldDefinitionKind, PhenomenonTypeDefinition, SemanticStateDefinition,
};

pub(crate) const POINT_MASSES_ID: &str = "point-masses";
pub(crate) const GRAVITY_ACCELERATION_ID: &str = "gravity-acceleration";
pub(crate) const ORBITAL_CLASSIFIER_ID: &str = "orbital-classifier";
pub(crate) const ORBITAL_STATE_ID: &str = "orbital-semantics";

fn property(name: &str, rust_type: &str, description: &str) -> DefinitionProperty {
    DefinitionProperty {
        name: name.into(),
        rust_type: rust_type.into(),
        description: description.into(),
    }
}

impl GravityDefinition {
    pub fn inventory(&self) -> DefinitionInventory {
        DefinitionInventory {
            phenomenon_types: vec![PhenomenonTypeDefinition {
                id: POINT_MASS_TYPE_ID.into(),
                name: "Point mass".into(),
                rust_type: "usf_poc::gravity::PointMass".into(),
                description: "A mass-bearing Phenomenon manifested quantitatively in PointMasses. The Universe hierarchy root is a POC presentation grouping.".into(),
                properties: vec![
                    property("phenomenon", "usf::phenomenon::PhenomenonId", "Stable Phenomenon identity associated with this manifestation."),
                    property("mass", "f64", "Finite positive mass."),
                    property("position", "usf_poc::gravity::Vec3", "Position in world coordinates."),
                    property("velocity", "usf_poc::gravity::Vec3", "Velocity in world coordinates."),
                ],
                manifested_by_fields: vec![POINT_MASSES_ID.into()],
            }],
            fields: vec![
                FieldDefinition {
                    id: POINT_MASSES_ID.into(), name: "PointMasses".into(),
                    rust_type: "usf_poc::gravity::PointMasses".into(),
                    address_type: "usf_poc::runtime::SpatialScale".into(),
                    value_type: "Vec<usf_poc::gravity::PointMass>".into(),
                    description: "Stored quantitative manifestations of the point-mass Phenomena, initialized at Scale 0.".into(),
                    kind: FieldDefinitionKind::Stored, source_field_ids: vec![],
                },
                FieldDefinition {
                    id: GRAVITY_ACCELERATION_ID.into(), name: "Gravitational acceleration".into(),
                    rust_type: "usf_poc::gravity::GravitationalField".into(),
                    address_type: "(usf_poc::runtime::SpatialScale, usf_poc::gravity::Vec3)".into(),
                    value_type: "usf_poc::gravity::Vec3".into(),
                    description: "Continuous computed acceleration sampled at a world position from masses at the selected scale; softened N-body or exact isolated two-body law according to the active model. No stored grid is allocated.".into(),
                    kind: FieldDefinitionKind::Computed, source_field_ids: vec![POINT_MASSES_ID.into()],
                },
            ],
            classifiers: vec![ClassifierDefinition {
                id: ORBITAL_CLASSIFIER_ID.into(), name: "Orbital classifier".into(),
                rust_type: "usf_poc::orbital::OrbitalClassifier".into(),
                description: "Recognizes stable isolated elliptic two-body motion with entry hysteresis and switches to full N-body trajectories when external bodies occur.".into(),
                input_field_ids: vec![POINT_MASSES_ID.into()], output_semantic_state_id: ORBITAL_STATE_ID.into(),
            }],
            semantic_states: vec![SemanticStateDefinition {
                id: ORBITAL_STATE_ID.into(), name: "Orbital semantic state".into(),
                rust_type: "usf_poc::orbital::OrbitalSemanticState".into(),
                description: "Derived current-run POC classification and values driving evolution. Entry evidence, diagnostics, and trajectory provenance are separate; no general authority or persistence policy is implied.".into(),
                properties: vec![
                    property("active_model", "usf_poc::orbital::ActiveModel", "Active motion classification and evolution model."),
                    property("pair", "Option<usf_poc::orbit::OrbitPair>", "Recognized pair; absent in trajectory mode."),
                    property("elements", "Option<usf_poc::orbit::OrbitalElements>", "Active elliptic elements; absent without a valid orbit."),
                    property("barycenter", "usf_poc::gravity::Vec3", "Active pair barycenter in world coordinates."),
                    property("barycenter_velocity", "usf_poc::gravity::Vec3", "Active pair barycenter velocity."),
                ],
            }],
        }
    }
}
