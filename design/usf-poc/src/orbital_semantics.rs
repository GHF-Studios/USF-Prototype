//! Content-defined orbital semantic state and transition diagnostics.

use crate::{gravity::Vec3, orbit::OrbitalElements};
use usf::{
    field::FieldId,
    semantic_state::{SemanticState, SemanticStateId},
};

pub(crate) const ORBITAL_STATE_DEFINITION_ID: &str = "orbital-semantics";
pub(crate) const ORBITAL_STATE_INSTANCE_ID: &str = "orbital-state/primary";

/// POC model used to advance the current quantitative Phenomenon state.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ActiveModel {
    SoftenedNBody,
    KeplerTwoBody,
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

/// Derived current-run classification and values used by the active model.
///
/// This semantic value belongs to the gravity POC. It does not define a
/// general USF classification, authority, or persistence policy.
#[derive(Clone, Debug, PartialEq)]
pub struct OrbitalSemanticState {
    pub active_model: ActiveModel,
    pub elements: Option<OrbitalElements>,
    pub barycenter: Vec3,
    pub barycenter_velocity: Vec3,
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

pub(crate) fn initial_orbital_semantic_state() -> OrbitalSemanticStateInstance {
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
