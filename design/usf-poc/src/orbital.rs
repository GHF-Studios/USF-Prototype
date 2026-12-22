//! Orbital semantic data, classification, and POC integration.
//!
//! The semantic value and its inspection projection are separate from the
//! coordinator that integrates classification with numerical evolution.

#[path = "orbital_coordinator.rs"]
mod coordinator;
#[path = "orbital_inspection.rs"]
mod inspection;
#[path = "orbital_semantics.rs"]
mod semantics;

pub use crate::orbital_classifier::{
    ClassificationObservation, EllipticPairClassification, OrbitalClassificationInputs,
    OrbitalClassifier,
};
pub use coordinator::{OrbitalCoordinator, PreparedOrbitalStep};
pub use inspection::orbital_semantic_state_value;
pub use semantics::{
    ActiveModel, OrbitalDiagnostics, OrbitalProvenance, OrbitalSemanticState,
    OrbitalSemanticStateInstance, OrbitalSemanticSubject,
};

pub(crate) use inspection::{
    ACTIVE_MODEL_PROPERTY_ID, ARGUMENT_PERIAPSIS_PROPERTY_ID, BARYCENTER_PROPERTY_ID,
    BARYCENTER_VELOCITY_PROPERTY_ID, ECCENTRICITY_PROPERTY_ID, ELEMENTS_PROPERTY_ID,
    INCLINATION_PROPERTY_ID, LONGITUDE_ASCENDING_NODE_PROPERTY_ID, MEAN_ANOMALY_PROPERTY_ID,
    PAIR_PROPERTY_ID, SEMI_MAJOR_AXIS_PROPERTY_ID, SOURCE_FIELD_PROPERTY_ID,
};
pub(crate) use semantics::ORBITAL_STATE_DEFINITION_ID;
