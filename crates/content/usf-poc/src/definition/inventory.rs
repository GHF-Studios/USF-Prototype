//! Explicit content declarations; Rust implementations remain authoritative.

use crate::{
    fields::{gravity::GravitationalField, mass::MassField},
    gravity::Vec3,
    kernels::gravity::GravityKernel,
    mass_classifier::{MassClassification, MassClassifier},
    orbit::{OrbitPair, OrbitalElements},
    orbital::{
        ACTIVE_MODEL_PROPERTY_ID, ActiveModel, BARYCENTER_PROPERTY_ID,
        BARYCENTER_VELOCITY_PROPERTY_ID, ELEMENTS_PROPERTY_ID, ORBITAL_STATE_DEFINITION_ID,
        OrbitalSemanticState, PAIR_PROPERTY_ID, SOURCE_FIELD_PROPERTY_ID,
    },
    orbital_classifier::{ClassificationObservation, OrbitalClassifier},
    phenomena::{
        POINT_MASS_DENSITY_PROPERTY_ID, POINT_MASS_POSITION_PROPERTY_ID,
        POINT_MASS_RADIUS_PROPERTY_ID, POINT_MASS_TYPE_ID, POINT_MASS_VELOCITY_PROPERTY_ID,
        PointMassState,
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
                name: "Uniform-density sphere".into(),
                rust_type: rust_type::<PointMassState>(),
                description: "A spherical mass Phenomenon owns its identity, radius, average density, position, and velocity. Total mass is derived from sphere volume and density. The Universe hierarchy root is a POC presentation grouping.".into(),
                properties: vec![
                    property::<f64>("mass", "Derived total mass classified from radius and average density; read-only."),
                    property::<f64>(POINT_MASS_RADIUS_PROPERTY_ID, "Finite positive spherical radius in world units."),
                    property::<f64>(POINT_MASS_DENSITY_PROPERTY_ID, "Finite nonnegative uniform average density; total mass is derived from this value and radius."),
                    property::<Vec3>(POINT_MASS_POSITION_PROPERTY_ID, "Position in world coordinates."),
                    property::<Vec3>(POINT_MASS_VELOCITY_PROPERTY_ID, "Velocity in world coordinates."),
                ],
                manifested_by_fields: vec![MassField::DEFINITION_ID.into()],
            },
        ],
        fields: vec![
            FieldDefinition {
                id: MassField::DEFINITION_ID.into(),
                name: "Mass density".into(),
                rust_type: rust_type::<MassField>(),
                address_type: rust_type::<Vec3>(),
                value_type: rust_type::<f64>(),
                description: "Analytical scalar density Field. Each uniform spherical mass contributes its average density inside its radius; overlapping distributions add. The Kernel also consumes the source definitions directly.".into(),
                kind: FieldDefinitionKind::Computed,
                source_field_ids: vec![],
            },
            FieldDefinition {
                id: GravitationalField::DEFINITION_ID.into(),
                name: "Gravitational acceleration".into(),
                rust_type: rust_type::<GravitationalField>(),
                address_type: rust_type::<Vec3>(),
                value_type: rust_type::<Vec3>(),
                description: "Continuous acceleration Field derived from uniform spherical mass distributions. It is linear inside each sphere and inverse-square outside; optional numerical softening is applied in N-body mode.".into(),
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
                name: "Gravity interaction".into(),
                rust_type: rust_type::<GravityKernel>(),
                description: "Copies spherical source definitions from the scalar density Field into the vector acceleration Field. It does not reconstruct the source procedure from sampled density values.".into(),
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
        ],
        classifiers: vec![
            ClassifierDefinition {
                id: MassClassifier::DEFINITION_ID.into(),
                name: "Spherical mass classifier".into(),
                rust_type: rust_type::<MassClassifier>(),
                description: "Derives total mass from a spherical Phenomenon's radius and average density. This content model supports uniform-density spheres.".into(),
                input_field_ids: Vec::new(),
                input_phenomenon_type_ids: MassClassifier::INPUT_PHENOMENON_TYPE_IDS
                    .iter()
                    .map(|id| (*id).into())
                    .collect(),
                result_rust_type: rust_type::<Option<MassClassification>>(),
            },
            ClassifierDefinition {
                id: OrbitalClassifier::DEFINITION_ID.into(),
                name: "Orbital classifier".into(),
                rust_type: rust_type::<OrbitalClassifier>(),
                description: "Recognizes stable, non-overlapping isolated elliptic two-body motion with entry hysteresis and exposes classification evidence for the orbital coordinator.".into(),
                input_field_ids: OrbitalClassifier::INPUT_FIELD_IDS
                    .iter()
                    .map(|id| (*id).into())
                    .collect(),
                input_phenomenon_type_ids: OrbitalClassifier::INPUT_PHENOMENON_TYPE_IDS
                    .iter()
                    .map(|id| (*id).into())
                    .collect(),
                result_rust_type: rust_type::<ClassificationObservation>(),
            },
        ],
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
