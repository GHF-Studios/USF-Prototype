//! Orbital semantic data and POC classification/evolution integration.

#[path = "orbital_coordinator.rs"]
mod coordinator;
#[path = "orbital_model_selection.rs"]
mod model_selection;
#[path = "orbital_semantics.rs"]
mod semantics;

pub use crate::orbital_classifier::{
    ClassificationEvidence, ClassificationObservation, EllipticPairClassification,
    OrbitalClassificationInputs, OrbitalClassifier, OrbitalClassifierDefinition,
};
pub use coordinator::{OrbitalCoordinator, PreparedOrbitalStep};
pub use semantics::{
    ActiveModel, OrbitalDiagnostics, OrbitalProvenance, OrbitalSemanticState,
    OrbitalSemanticStateInstance, OrbitalSemanticSubject,
};

pub use semantics::{initial_orbital_semantic_state, ORBITAL_STATE_INSTANCE_ID};
pub use semantics::{
    ACTIVE_MODEL_PROPERTY_ID, BARYCENTER_PROPERTY_ID, BARYCENTER_VELOCITY_PROPERTY_ID,
    ELEMENTS_PROPERTY_ID, ORBITAL_STATE_DEFINITION_ID, ORBITAL_STATE_TYPE_NAME, PAIR_PROPERTY_ID,
    SOURCE_FIELD_PROPERTY_ID,
};
