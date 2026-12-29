//! Typed failure causes at the POC's physical/semantic transition boundary.

use crate::usf_content::{
    gravity_model::GravityError, kernels::kepler_pair_evolution::KeplerPairEvolutionError,
    semantic_states::orbit::OrbitError,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OrbitalTransitionError {
    Gravity(GravityError),
    Orbit(OrbitError),
    KeplerEvolution(KeplerPairEvolutionError),
    InvalidCoordinatorState(TransitionStateError),
    CandidatePhenomenonSetChanged,
    ScaleRelationMismatch,
    SemanticStateNotInstalled,
    IncoherentSemanticState,
    FieldRepresentationChanged,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TransitionStateError {
    InconsistentSemanticState,
    NoActivePair,
    NoActiveElements,
    ElementEditRequiresActiveOrbit,
}

impl std::fmt::Display for OrbitalTransitionError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Gravity(error) => write!(formatter, "gravity evolution failed: {error:?}"),
            Self::Orbit(error) => write!(formatter, "orbital evolution failed: {error:?}"),
            Self::KeplerEvolution(error) => {
                write!(formatter, "Kepler pair Kernel failed: {error:?}")
            }
            Self::InvalidCoordinatorState(error) => {
                write!(formatter, "invalid orbital transition state: {error:?}")
            }
            Self::CandidatePhenomenonSetChanged => {
                formatter.write_str("candidate Phenomenon identities do not match live state")
            }
            Self::ScaleRelationMismatch => formatter.write_str(
                "candidate scale representations do not preserve their authored relation",
            ),
            Self::SemanticStateNotInstalled => {
                formatter.write_str("orbital Semantic State is not installed")
            }
            Self::IncoherentSemanticState => {
                formatter.write_str("orbital Semantic State is incoherent")
            }
            Self::FieldRepresentationChanged => {
                formatter.write_str("Field representation type changed at the active scale")
            }
        }
    }
}

impl std::error::Error for OrbitalTransitionError {}

impl From<GravityError> for OrbitalTransitionError {
    fn from(error: GravityError) -> Self {
        Self::Gravity(error)
    }
}

impl From<OrbitError> for OrbitalTransitionError {
    fn from(error: OrbitError) -> Self {
        Self::Orbit(error)
    }
}

impl From<KeplerPairEvolutionError> for OrbitalTransitionError {
    fn from(error: KeplerPairEvolutionError) -> Self {
        Self::KeplerEvolution(error)
    }
}
