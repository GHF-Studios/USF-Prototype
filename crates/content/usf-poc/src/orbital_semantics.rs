//! Content-defined orbital semantic state and transition diagnostics.

use crate::{gravity::Vec3, orbit::OrbitalElements};
use usf_core::{
    definition::{DefinitionProperty, SemanticStateDefinition},
    field::FieldId,
    semantic_state::{SemanticState, SemanticStateId},
};

pub const ORBITAL_STATE_DEFINITION_ID: &str = "orbital-semantics";
pub const ORBITAL_STATE_INSTANCE_ID: &str = "orbital-state/primary";
pub const ORBITAL_STATE_TYPE_NAME: &str = "OrbitalSemanticState";
pub const ACTIVE_MODEL_PROPERTY_ID: &str = "active_model";
pub const PAIR_PROPERTY_ID: &str = "pair";
pub const SOURCE_FIELD_PROPERTY_ID: &str = "source_field";
pub const ELEMENTS_PROPERTY_ID: &str = "elements";
pub const BARYCENTER_PROPERTY_ID: &str = "barycenter";
pub const BARYCENTER_VELOCITY_PROPERTY_ID: &str = "barycenter_velocity";

/// Selected POC evolution regime recorded in the authoritative orbital
/// Semantic State. This is not the classifier's candidate classification;
/// the POC model selector proposes changes, and evolution consumes the
/// accepted regime from Semantic State.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActiveModel {
    SoftenedNBody,
    KeplerTwoBody,
}

impl ActiveModel {
    /// Stable content key used when this value crosses the app inspection DTO.
    pub const fn identifier(self) -> &'static str {
        match self {
            Self::SoftenedNBody => "softened-n-body",
            Self::KeplerTwoBody => "kepler-two-body",
        }
    }
}

/// Content-defined scope of the orbital state. In trajectory mode the state
/// describes the Universe; when an isolated orbit is recognized, it describes
/// that Phenomenon pair.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OrbitalSemanticSubject {
    Universe,
    Pair {
        source_field: FieldId,
        pair: crate::orbit::OrbitPair,
    },
}

impl OrbitalSemanticSubject {
    pub const fn pair(&self) -> Option<crate::orbit::OrbitPair> {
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

/// Accepted current-run orbital mode and values used to evolve Phenomena.
///
/// `active_model` is the single published choice of evolution regime for this
/// POC state. Candidate observations and selection policy live in the
/// classifier and model-selection integration; diagnostics and provenance are
/// stored separately by the coordinator. This content-defined semantic value
/// does not define a general USF classification, authority, or persistence
/// policy.
#[derive(Clone, Debug, PartialEq)]
pub struct OrbitalSemanticState {
    pub active_model: ActiveModel,
    pub elements: Option<OrbitalElements>,
    pub barycenter: Vec3,
    pub barycenter_velocity: Vec3,
}

impl OrbitalSemanticState {
    /// Rust-authored description of the semantic value and its editable data.
    pub fn definition() -> SemanticStateDefinition {
        SemanticStateDefinition {
            id: ORBITAL_STATE_DEFINITION_ID.into(),
            name: "Orbital semantic state".into(),
            rust_type: std::any::type_name::<Self>().into(),
            description: "Accepted current-run orbital mode and values used to evolve Phenomena. Classifier evidence and transition diagnostics remain separate.".into(),
            properties: vec![
                DefinitionProperty { name: ACTIVE_MODEL_PROPERTY_ID.into(), rust_type: std::any::type_name::<ActiveModel>().into(), description: "Selected evolution regime.".into() },
                DefinitionProperty { name: PAIR_PROPERTY_ID.into(), rust_type: std::any::type_name::<Option<crate::orbit::OrbitPair>>().into(), description: "Recognized pair; absent in trajectory mode.".into() },
                DefinitionProperty { name: SOURCE_FIELD_PROPERTY_ID.into(), rust_type: std::any::type_name::<Option<FieldId>>().into(), description: "Mass Field that produced the recognized pair; absent in trajectory mode.".into() },
                DefinitionProperty { name: ELEMENTS_PROPERTY_ID.into(), rust_type: std::any::type_name::<Option<OrbitalElements>>().into(), description: "Active elliptic elements; absent without a valid orbit.".into() },
                DefinitionProperty { name: BARYCENTER_PROPERTY_ID.into(), rust_type: std::any::type_name::<Vec3>().into(), description: "Active pair barycenter in world coordinates.".into() },
                DefinitionProperty { name: BARYCENTER_VELOCITY_PROPERTY_ID.into(), rust_type: std::any::type_name::<Vec3>().into(), description: "Active pair barycenter velocity.".into() },
            ],
        }
    }

    /// Whether this accepted POC mode and its subject describe a valid state.
    pub fn is_coherent_with(&self, subject: &OrbitalSemanticSubject) -> bool {
        let mode_matches_subject = match self.active_model {
            ActiveModel::SoftenedNBody => {
                matches!(subject, OrbitalSemanticSubject::Universe) && self.elements.is_none()
            }
            ActiveModel::KeplerTwoBody => {
                matches!(subject, OrbitalSemanticSubject::Pair { .. })
                    && self.elements.is_some_and(OrbitalElements::is_valid)
            }
        };
        mode_matches_subject && self.barycenter.is_finite() && self.barycenter_velocity.is_finite()
    }
}

/// Core identity paired with this POC's content-defined semantic value.
pub type OrbitalSemanticStateInstance = SemanticState<OrbitalSemanticState, OrbitalSemanticSubject>;

/// Recognition diagnostics, kept outside the semantic classification value.
#[derive(Clone, Debug, PartialEq)]
pub struct OrbitalDiagnostics {
    pub perturbation_ratio: f64,
    pub reason: String,
}

/// Time and trajectory provenance for this runtime instance.
#[derive(Clone, Debug, PartialEq)]
pub struct OrbitalProvenance {
    pub simulation_time: f64,
    pub segment_id: u64,
}

pub fn initial_orbital_semantic_state() -> OrbitalSemanticStateInstance {
    SemanticState::new(
        SemanticStateId::new(ORBITAL_STATE_INSTANCE_ID),
        OrbitalSemanticSubject::Universe,
        OrbitalSemanticState {
            active_model: ActiveModel::SoftenedNBody,
            elements: None,
            barycenter: Vec3([0.0; 3]),
            barycenter_velocity: Vec3([0.0; 3]),
        },
    )
}
