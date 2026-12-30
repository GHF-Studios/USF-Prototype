//! Typed failure causes at the POC's physical/semantic transition boundary.

use crate::usf_content::{
    gravity_model::GravityError, kernels::kepler_pair_evolution::KeplerPairEvolutionError,
    semantic_states::orbit::OrbitError, universes::poc::PocScale,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PocTransitionError {
    Gravity(GravityError),
    Orbit(OrbitError),
    KeplerEvolution(KeplerPairEvolutionError),
    InvalidCoordinatorState(TransitionStateError),
    InvalidTimeInterval,
    RuntimeStateNotInstalled,
    ScaleRuntimeDataMissing(PocScale),
    CandidatePhenomenonSetChanged,
    ParticipantStateOutOfSync,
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

impl std::fmt::Display for PocTransitionError {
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
            Self::InvalidTimeInterval => formatter.write_str(
                "canonical or scale-local time interval is invalid or cannot be represented",
            ),
            Self::RuntimeStateNotInstalled => {
                formatter.write_str("required POC runtime state is not installed")
            }
            Self::ScaleRuntimeDataMissing(scale) => {
                write!(
                    formatter,
                    "runtime data for POC scale {} is missing",
                    scale.label()
                )
            }
            Self::CandidatePhenomenonSetChanged => {
                formatter.write_str("candidate Phenomenon identities do not match live state")
            }
            Self::ParticipantStateOutOfSync => formatter.write_str(
                "accepted Phenomenon, Semantic State, and Field procedure values are inconsistent",
            ),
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

impl std::error::Error for PocTransitionError {}

impl From<GravityError> for PocTransitionError {
    fn from(error: GravityError) -> Self {
        Self::Gravity(error)
    }
}

impl From<OrbitError> for PocTransitionError {
    fn from(error: OrbitError) -> Self {
        Self::Orbit(error)
    }
}

impl From<KeplerPairEvolutionError> for PocTransitionError {
    fn from(error: KeplerPairEvolutionError) -> Self {
        Self::KeplerEvolution(error)
    }
}
