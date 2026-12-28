//! Content-defined accepted orbital Semantic State.

pub use crate::orbit::mechanics::{OrbitPair, OrbitalElements};
use usf_core::definition::{DefinitionProperty, SemanticStateDefinition};
use usf_core::{
    field::FieldId,
    semantic_state::{SemanticState, SemanticStateId},
};

pub const ORBITAL_CLASSIFICATION_DEFINITION_ID: &str = "orbital-classification";
pub const ORBITAL_CLASSIFICATION_TYPE_NAME: &str = "OrbitalClassification";
pub const CLASSIFICATION_PROPERTY_ID: &str = "classification";
pub const PAIR_PROPERTY_ID: &str = "pair";
pub const SOURCE_FIELD_PROPERTY_ID: &str = "source_field";
pub const ELEMENTS_PROPERTY_ID: &str = "elements";
pub const BARYCENTER_PROPERTY_ID: &str = "barycenter";
pub const BARYCENTER_VELOCITY_PROPERTY_ID: &str = "barycenter_velocity";

/// Content-defined subject of one accepted orbital classification.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OrbitalClassificationSubject {
    Universe,
    Pair {
        source_field: FieldId,
        pair: OrbitPair,
    },
}

impl OrbitalClassificationSubject {
    pub const fn pair(&self) -> Option<OrbitPair> {
        match self {
            Self::Universe => None,
            Self::Pair { pair, .. } => Some(*pair),
        }
    }

    pub fn source_field(&self) -> Option<FieldId> {
        match self {
            Self::Universe => None,
            Self::Pair { source_field, .. } => Some(source_field.clone()),
        }
    }
}

/// The accepted semantic classification of the current gravitational motion.
///
/// This value describes what the POC recognizes. It does not choose which
/// evolution model is authorized to advance the next state; that is a
/// separate POC model-selection decision held by `OrbitalCoordinator`.
#[derive(Clone, Debug, PartialEq)]
pub enum OrbitalClassification {
    GravitationalTrajectory,
    EllipticPair {
        elements: OrbitalElements,
        barycenter: crate::math::Vec3,
        barycenter_velocity: crate::math::Vec3,
    },
}

impl OrbitalClassification {
    /// Rust-authored description of the accepted classification and its data.
    pub fn definition() -> SemanticStateDefinition {
        SemanticStateDefinition {
            id: ORBITAL_CLASSIFICATION_DEFINITION_ID.into(),
            name: "Orbital classification".into(),
            rust_type: std::any::type_name::<Self>().into(),
            description: "Accepted semantic classification of gravitational motion. Classifier working evidence and evolution-model selection are separate.".into(),
            properties: vec![
                DefinitionProperty { name: CLASSIFICATION_PROPERTY_ID.into(), rust_type: std::any::type_name::<Self>().into(), description: "Recognized gravitational trajectory or persistent elliptic pair.".into() },
                DefinitionProperty { name: PAIR_PROPERTY_ID.into(), rust_type: std::any::type_name::<Option<OrbitPair>>().into(), description: "Pair subject for an elliptic classification; absent for a general trajectory.".into() },
                DefinitionProperty { name: SOURCE_FIELD_PROPERTY_ID.into(), rust_type: std::any::type_name::<Option<FieldId>>().into(), description: "Mass Field governing an elliptic pair classification.".into() },
                DefinitionProperty { name: ELEMENTS_PROPERTY_ID.into(), rust_type: std::any::type_name::<Option<OrbitalElements>>().into(), description: "Current elliptic orbital elements when the pair is classified.".into() },
                DefinitionProperty { name: BARYCENTER_PROPERTY_ID.into(), rust_type: std::any::type_name::<Option<crate::math::Vec3>>().into(), description: "Current barycenter for an elliptic-pair classification.".into() },
                DefinitionProperty { name: BARYCENTER_VELOCITY_PROPERTY_ID.into(), rust_type: std::any::type_name::<Option<crate::math::Vec3>>().into(), description: "Current barycenter velocity for an elliptic-pair classification.".into() },
            ],
        }
    }

    /// Whether the classification agrees with its content-defined subject.
    pub fn is_coherent_with(&self, subject: &OrbitalClassificationSubject) -> bool {
        match (self, subject) {
            (Self::GravitationalTrajectory, OrbitalClassificationSubject::Universe) => true,
            (
                Self::EllipticPair {
                    elements,
                    barycenter,
                    barycenter_velocity,
                },
                OrbitalClassificationSubject::Pair { .. },
            ) => elements.is_valid() && barycenter.is_finite() && barycenter_velocity.is_finite(),
            _ => false,
        }
    }
}

/// Core identity paired with the POC's accepted orbital classification.
pub type OrbitalSemanticStateInstance =
    SemanticState<OrbitalClassification, OrbitalClassificationSubject>;

/// Build the orbital Semantic State instance for one POC scale. Scale is part
/// of instance identity because each domain has independent classifier memory
/// and accepted orbital meaning.
pub fn initial_orbital_semantic_state_at(
    scale: i32,
    classification: OrbitalClassification,
) -> OrbitalSemanticStateInstance {
    SemanticState::new(
        SemanticStateId::new(format!("orbital-classification/scale-{scale}")),
        OrbitalClassificationSubject::Universe,
        classification,
    )
}
