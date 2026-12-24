//! Explicit catalogue of concepts available in the gravity POC.
//!
//! Each concept owns its Rust data, behavior, stable identifiers, and
//! inspectable description. This file is only the assembly list: adding a
//! concept means authoring it beside its implementation and listing it here.
//! There is no linker discovery or second copy of the concept metadata.

use crate::{
    fields::{gravity::GravitationalField, mass::MassField},
    kernels::gravity,
    orbital::OrbitalSemanticState,
    orbital_classifier::OrbitalClassifier,
    phenomena::PointMassState,
};
use usf_core::definition::DefinitionInventory;

pub(super) fn build() -> DefinitionInventory {
    DefinitionInventory {
        phenomenon_types: vec![PointMassState::definition()],
        fields: vec![MassField::definition(), GravitationalField::definition()],
        kernels: vec![gravity::definition()],
        classifiers: vec![
            crate::mass_classifier::definition(),
            OrbitalClassifier::definition(),
        ],
        semantic_states: vec![OrbitalSemanticState::definition()],
    }
}
