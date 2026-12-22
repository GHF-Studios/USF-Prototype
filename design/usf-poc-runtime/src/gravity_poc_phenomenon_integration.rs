//! Projection between Core Phenomenon state and gravity solver snapshots.

use usf_poc::{
    gravity::PointMass,
    phenomena::{PointMassPhenomenon, PointMassState},
    transition_error::OrbitalTransitionError,
};

pub(crate) fn point_mass_phenomenon(body: PointMass) -> PointMassPhenomenon {
    PointMassPhenomenon::new(
        body.phenomenon,
        PointMassState {
            mass: body.mass,
            position: body.position,
            velocity: body.velocity,
        },
    )
}

pub(crate) fn point_mass_snapshot(body: &PointMassPhenomenon) -> PointMass {
    PointMass {
        phenomenon: body.id(),
        mass: body.state().mass,
        position: body.state().position,
        velocity: body.state().velocity,
    }
}

/// Project a prepared PointMass candidate back to the currently installed
/// Phenomena, rejecting any identity change before the caller publishes state.
pub(crate) fn point_mass_candidate_states(
    live: &[PointMassPhenomenon],
    candidate: Vec<PointMass>,
) -> Result<Vec<PointMassState>, OrbitalTransitionError> {
    let candidate = candidate
        .into_iter()
        .map(|body| (body.phenomenon, body))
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
            Ok(PointMassState {
                mass: body.mass,
                position: body.position,
                velocity: body.velocity,
            })
        })
        .collect()
}
