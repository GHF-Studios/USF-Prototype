//! Orbital semantic data and POC classification/evolution integration.

#[path = "orbital_coordinator.rs"]
mod coordinator;
#[path = "orbital_semantics.rs"]
mod semantics;

pub use crate::orbital_classifier::{
    ClassificationObservation, EllipticPairClassification, OrbitalClassificationInputs,
    OrbitalClassifier,
};
pub use coordinator::{OrbitalCoordinator, PreparedOrbitalStep};
pub use semantics::{
    ActiveModel, OrbitalDiagnostics, OrbitalProvenance, OrbitalSemanticState,
    OrbitalSemanticStateInstance, OrbitalSemanticSubject,
};

pub use semantics::ORBITAL_STATE_DEFINITION_ID;
