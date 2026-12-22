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

pub use semantics::ORBITAL_STATE_DEFINITION_ID;
pub use semantics::{ORBITAL_STATE_INSTANCE_ID, initial_orbital_semantic_state};
