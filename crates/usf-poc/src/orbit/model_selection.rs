//! POC policy for selecting between the existing orbital evolution regimes.

use crate::usf_content::{
    classifiers::orbit::{ClassificationObservation, EllipticPairClassification},
    phenomena::point_mass::PointMassBody,
    semantic_states::orbit::OrbitPair,
};
use usf_core::field::FieldId;

/// POC policy decision for how accepted state is advanced.
///
/// This is mechanism state, not the semantic classification of the motion.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ActiveModel {
    SoftenedNBody,
    KeplerTwoBody,
}

impl ActiveModel {
    pub(crate) const fn identifier(self) -> &'static str {
        match self {
            Self::SoftenedNBody => "softened-n-body",
            Self::KeplerTwoBody => "kepler-two-body",
        }
    }
}

/// A selection result is a decision about the next regime, not an evolution
/// result or permission to publish state.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum NBodySelection {
    Continue,
    EnterKepler(EllipticPairClassification),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum KeplerSelection {
    Continue(OrbitPair),
    ReturnToNBody(OrbitPair),
}

pub(crate) fn after_n_body(observation: &ClassificationObservation) -> NBodySelection {
    if let ClassificationObservation::Candidate {
        classification,
        evidence,
    } = observation
    {
        if evidence.is_confirmed() {
            return NBodySelection::EnterKepler(classification.clone());
        }
    }
    NBodySelection::Continue
}

pub(crate) fn has_isolated_two_body_sources(
    masses: &[PointMassBody],
    sources: &[PointMassBody],
) -> bool {
    exactly_two_influencing_sources(sources).is_some_and(|ids| {
        ids.into_iter()
            .all(|id| masses.iter().any(|body| body.id() == id))
    })
}

pub(crate) fn during_kepler(
    pair: OrbitPair,
    semantic_source_field: Option<FieldId>,
    source_field: &FieldId,
    masses: &[PointMassBody],
    sources: &[PointMassBody],
) -> KeplerSelection {
    let subject_is_current = semantic_source_field.as_ref() == Some(source_field);
    let pair_is_present = contains_pair(pair, masses);
    let pair_is_complete_source_set = is_pair_sources(pair, sources);
    if subject_is_current && pair_is_present && pair_is_complete_source_set {
        KeplerSelection::Continue(pair)
    } else {
        KeplerSelection::ReturnToNBody(pair)
    }
}

pub(crate) fn is_pair_sources(pair: OrbitPair, sources: &[PointMassBody]) -> bool {
    exactly_two_influencing_sources(sources)
        .is_some_and(|ids| ids.contains(&pair.first) && ids.contains(&pair.second))
}

fn exactly_two_influencing_sources(
    sources: &[PointMassBody],
) -> Option<[usf_core::phenomenon::PhenomenonId; 2]> {
    let mut ids = sources
        .iter()
        .filter(|source| source.state().mass().is_some_and(|mass| mass > 0.0))
        .map(PointMassBody::id);
    let pair = [ids.next()?, ids.next()?];
    ids.next().is_none().then_some(pair)
}

pub(crate) fn contains_pair(pair: OrbitPair, bodies: &[PointMassBody]) -> bool {
    bodies.iter().any(|body| body.id() == pair.first)
        && bodies.iter().any(|body| body.id() == pair.second)
}
