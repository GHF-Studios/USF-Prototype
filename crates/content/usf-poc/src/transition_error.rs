//! Typed failure causes at the gravity POC's physical/semantic transition boundary.

use crate::{gravity::GravityError, orbit::OrbitError};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OrbitalTransitionError {
    Gravity(GravityError),
    Orbit(OrbitError),
    InvalidCoordinatorState(TransitionStateError),
    CandidatePhenomenonSetChanged,
    SemanticStateNotInstalled,
    IncoherentSemanticState,
    FieldRepresentationChanged,
    MissingPreparedStep,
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
            Self::InvalidCoordinatorState(error) => {
                write!(formatter, "invalid orbital transition state: {error:?}")
            }
            Self::CandidatePhenomenonSetChanged => {
                formatter.write_str("candidate Phenomenon identities do not match live state")
            }
            Self::SemanticStateNotInstalled => {
                formatter.write_str("orbital Semantic State is not installed")
            }
            Self::IncoherentSemanticState => {
                formatter.write_str("orbital Semantic State is incoherent")
            }
            Self::FieldRepresentationChanged => {
                formatter.write_str("Field representation type changed at the active scale")
            }
            Self::MissingPreparedStep => {
                formatter.write_str("gravity evolution did not prepare a transition")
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
