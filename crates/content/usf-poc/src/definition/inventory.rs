//! Explicit content declarations; Rust implementations remain authoritative.

use crate::{
    fields::{gravity::GravitationalField, mass::MassField},
    gravity::Vec3,
    kernels::gravity::{GravityKernel, UnsoftenedGravityKernel},
    orbit::{OrbitPair, OrbitalElements},
    orbital::{
        ActiveModel, OrbitalSemanticState, ACTIVE_MODEL_PROPERTY_ID, BARYCENTER_PROPERTY_ID,
        BARYCENTER_VELOCITY_PROPERTY_ID, ELEMENTS_PROPERTY_ID, ORBITAL_STATE_DEFINITION_ID,
        PAIR_PROPERTY_ID, SOURCE_FIELD_PROPERTY_ID,
    },
    orbital_classifier::{ClassificationObservation, OrbitalClassifier},
    phenomena::{
        AnchoredMassState, PointMassState, ANCHORED_MASS_MASS_PROPERTY_ID,
        ANCHORED_MASS_POSITION_PROPERTY_ID, ANCHORED_MASS_TYPE_ID, POINT_MASS_MASS_PROPERTY_ID,
        POINT_MASS_POSITION_PROPERTY_ID, POINT_MASS_TYPE_ID, POINT_MASS_VELOCITY_PROPERTY_ID,
    },
};
use usf_core::definition::{
    ClassifierDefinition, DefinitionInventory, DefinitionProperty, FieldDefinition,
    FieldDefinitionKind, KernelDefinition, PhenomenonTypeDefinition, SemanticStateDefinition,
};

fn rust_type<T: 'static>() -> String {
    std::any::type_name::<T>().into()
}

fn property<T: 'static>(name: &str, description: &str) -> DefinitionProperty {
    DefinitionProperty {
        name: name.into(),
        rust_type: rust_type::<T>(),
        description: description.into(),
    }
}

pub(super) fn build() -> DefinitionInventory {
    DefinitionInventory {
        phenomenon_types: vec![
            PhenomenonTypeDefinition {
                id: POINT_MASS_TYPE_ID.into(),
                name: "Point mass".into(),
                rust_type: rust_type::<PointMassState>(),
                description: "A PointMass Phenomenon owns its identity, mass, position, and velocity. The Universe hierarchy root is a POC presentation grouping.".into(),
                properties: vec![
                    property::<f64>(POINT_MASS_MASS_PROPERTY_ID, "Finite nonnegative mass."),
                    property::<Vec3>(POINT_MASS_POSITION_PROPERTY_ID, "Position in world coordinates."),
                    property::<Vec3>(POINT_MASS_VELOCITY_PROPERTY_ID, "Velocity in world coordinates."),
                ],
                manifested_by_fields: vec![MassField::DEFINITION_ID.into()],
            },
            PhenomenonTypeDefinition {
                id: ANCHORED_MASS_TYPE_ID.into(),
                name: "Anchored mass".into(),
                rust_type: rust_type::<AnchoredMassState>(),
                description: "A fixed POC Phenomenon that contributes mass at a world position and has no velocity or evolution state.".into(),
                properties: vec![
                    property::<f64>(ANCHORED_MASS_MASS_PROPERTY_ID, "Finite nonnegative mass."),
                    property::<Vec3>(ANCHORED_MASS_POSITION_PROPERTY_ID, "Fixed world position."),
                ],
                manifested_by_fields: vec![MassField::DEFINITION_ID.into()],
            },
        ],
        fields: vec![
            FieldDefinition {
                id: MassField::DEFINITION_ID.into(),
                name: "Mass".into(),
                rust_type: rust_type::<MassField>(),
                address_type: rust_type::<Vec3>(),
                value_type: rust_type::<f64>(),
                description: "Exact point-source scalar mass: coincident Phenomena sum; other world positions are zero. This is not a continuous density.".into(),
                kind: FieldDefinitionKind::Computed,
                source_field_ids: vec![],
            },
            FieldDefinition {
                id: GravitationalField::DEFINITION_ID.into(),
                name: "Gravitational acceleration".into(),
                rust_type: rust_type::<GravitationalField>(),
                address_type: rust_type::<Vec3>(),
                value_type: rust_type::<Vec3>(),
                description: "Continuous computed acceleration sampled at a world position from masses at the selected scale; softened N-body or exact isolated two-body law according to the active model. No stored grid is allocated.".into(),
                kind: FieldDefinitionKind::Computed,
                source_field_ids: GravitationalField::SOURCE_FIELD_IDS
                    .iter()
                    .map(|id| (*id).into())
                    .collect(),
            },
        ],
        kernels: vec![
            KernelDefinition {
                id: GravityKernel::DEFINITION_ID.into(),
                name: "Gravity interaction (softened)".into(),
                rust_type: rust_type::<GravityKernel>(),
                description: "Samples the scalar mass Field at each source address it exposes, then evaluates the softened vector acceleration Field.".into(),
                input_field_ids: GravityKernel::INPUT_FIELD_IDS
                    .iter()
                    .map(|id| (*id).into())
                    .collect(),
                input_phenomenon_type_ids: vec![],
                output_field_ids: GravityKernel::OUTPUT_FIELD_IDS
                    .iter()
                    .map(|id| (*id).into())
                    .collect(),
            },
            KernelDefinition {
                id: UnsoftenedGravityKernel::DEFINITION_ID.into(),
                name: "Gravity interaction (unsoftened)".into(),
                rust_type: rust_type::<UnsoftenedGravityKernel>(),
                description: "Samples the scalar mass Field at each source address it exposes, then evaluates the unsoftened inverse-square acceleration Field.".into(),
                input_field_ids: UnsoftenedGravityKernel::INPUT_FIELD_IDS
                    .iter()
                    .map(|id| (*id).into())
                    .collect(),
                input_phenomenon_type_ids: vec![],
                output_field_ids: UnsoftenedGravityKernel::OUTPUT_FIELD_IDS
                    .iter()
                    .map(|id| (*id).into())
                    .collect(),
            },
        ],
        classifiers: vec![ClassifierDefinition {
            id: OrbitalClassifier::DEFINITION_ID.into(),
            name: "Orbital classifier".into(),
            rust_type: rust_type::<OrbitalClassifier>(),
            description: "Recognizes stable isolated elliptic two-body motion with entry hysteresis and exposes classification evidence for the orbital coordinator.".into(),
            input_field_ids: OrbitalClassifier::INPUT_FIELD_IDS
                .iter()
                .map(|id| (*id).into())
                .collect(),
            input_phenomenon_type_ids: OrbitalClassifier::INPUT_PHENOMENON_TYPE_IDS
                .iter()
                .map(|id| (*id).into())
                .collect(),
            result_rust_type: rust_type::<ClassificationObservation>(),
        }],
        semantic_states: vec![SemanticStateDefinition {
            id: ORBITAL_STATE_DEFINITION_ID.into(),
            name: "Orbital semantic state".into(),
            rust_type: rust_type::<OrbitalSemanticState>(),
            description: "The accepted current-run orbital mode and values used to evolve Phenomena. Its active model is the single published evolution-regime choice; classifier evidence, transition diagnostics, and trajectory provenance are separate.".into(),
            properties: vec![
                property::<ActiveModel>(
                    ACTIVE_MODEL_PROPERTY_ID,
                    "Selected evolution regime recorded by the current orbital Semantic State; classifier candidates are separate.",
                ),
                property::<Option<OrbitPair>>(
                    PAIR_PROPERTY_ID,
                    "Recognized pair; absent in trajectory mode.",
                ),
                property::<Option<usf_core::FieldId>>(
                    SOURCE_FIELD_PROPERTY_ID,
                    "Mass Field whose contributor relation produced the recognized pair; absent in trajectory mode.",
                ),
                property::<Option<OrbitalElements>>(
                    ELEMENTS_PROPERTY_ID,
                    &format!(
                        "Active elliptic elements; absent without a valid orbit. Editable scalar fields: {}.",
                        OrbitalElements::PROPERTY_IDS.join(", ")
                    ),
                ),
                property::<Vec3>(
                    BARYCENTER_PROPERTY_ID,
                    "Active pair barycenter in world coordinates.",
                ),
                property::<Vec3>(
                    BARYCENTER_VELOCITY_PROPERTY_ID,
                    "Active pair barycenter velocity.",
                ),
            ],
        }],
    }
}
