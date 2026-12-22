//! Validation and staging at the Phenomenon-to-Bevy state publication boundary.

use usf_poc::{
    phenomena::{PointMassPhenomenon, PointMassState},
    transition_error::OrbitalTransitionError,
};

/// Validate candidate identities, then extract typed states in current host
/// order for publication into the host's separate PhenomenonState components.
pub(crate) fn point_mass_candidate_states(
    live: &[PointMassPhenomenon],
    candidate: Vec<PointMassPhenomenon>,
) -> Result<Vec<PointMassState>, OrbitalTransitionError> {
    let candidate = candidate
        .into_iter()
        .map(|body| (body.id(), body))
        .collect::<std::collections::BTreeMap<_, _>>();
    let live_ids = live
        .iter()
        .map(PointMassPhenomenon::id)
        .collect::<std::collections::BTreeSet<_>>();
    let candidate_ids = candidate
        .keys()
        .copied()
        .collect::<std::collections::BTreeSet<_>>();
    if live_ids.len() != live.len() || live_ids != candidate_ids {
        return Err(OrbitalTransitionError::CandidatePhenomenonSetChanged);
    }

    live.iter()
        .map(|phenomenon| {
            let body = candidate
                .get(&phenomenon.id())
                .ok_or(OrbitalTransitionError::CandidatePhenomenonSetChanged)?;
            Ok(*body.state())
        })
        .collect()
}
