//! Candidate physical-state advancement for the gravity POC's two models.

use crate::{
    gravity::{
        GravitySettings, PointMass, Vec3, drift_targets, kick_targets, step_masses_from_sources,
    },
    gravity_field_integration::unsoftened_gravity_field_from_point_masses,
    orbit::{self, OrbitPair, OrbitalElements},
    transition_error::OrbitalTransitionError,
};

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct KeplerState {
    pub pair: OrbitPair,
    pub elements: OrbitalElements,
    pub barycenter: Vec3,
    pub barycenter_velocity: Vec3,
}

pub(crate) fn advance_n_body(
    masses: &[PointMass],
    sources: &[PointMass],
    settings: GravitySettings,
) -> Result<Vec<PointMass>, OrbitalTransitionError> {
    step_masses_from_sources(masses, sources, settings).map_err(Into::into)
}

pub(crate) fn advance_kepler(
    state: KeplerState,
    masses: &[PointMass],
    settings: GravitySettings,
) -> Result<(Vec<PointMass>, KeplerState), OrbitalTransitionError> {
    let pair_masses = pair_members(state.pair, masses)?;
    let propagated = orbit::pair_state_at(
        state.pair,
        &pair_masses,
        state.elements,
        state.barycenter,
        state.barycenter_velocity,
        settings.gravitational_constant,
        settings.dt,
    )
    .map_err(OrbitalTransitionError::from)?;
    let elements = OrbitalElements {
        mean_anomaly: (state.elements.mean_anomaly
            + orbital_mean_motion(
                state.elements,
                &pair_masses,
                settings.gravitational_constant,
            ) * settings.dt)
            .rem_euclid(std::f64::consts::TAU),
        ..state.elements
    };
    let next = KeplerState {
        elements,
        barycenter: state
            .barycenter
            .add(state.barycenter_velocity.scale(settings.dt)),
        ..state
    };
    let spectators = masses
        .iter()
        .copied()
        .filter(|body| body.phenomenon != state.pair.first && body.phenomenon != state.pair.second)
        .collect::<Vec<_>>();
    if spectators.is_empty() {
        return Ok((propagated.to_vec(), next));
    }
    let initial_field =
        unsoftened_gravity_field_from_point_masses(&pair_masses, settings.gravitational_constant)?;
    let next_field =
        unsoftened_gravity_field_from_point_masses(&propagated, settings.gravitational_constant)?;
    let (drifted, initial_acceleration) = drift_targets(&spectators, &initial_field, settings.dt)?;
    let advanced_spectators =
        kick_targets(drifted, initial_acceleration, &next_field, settings.dt)?;
    let mut updates = propagated
        .into_iter()
        .chain(advanced_spectators)
        .map(|body| (body.phenomenon, body))
        .collect::<std::collections::BTreeMap<_, _>>();
    let next_masses = masses
        .iter()
        .map(|body| {
            updates
                .remove(&body.phenomenon)
                .ok_or(crate::orbit::OrbitError::MissingMember)
        })
        .collect::<Result<Vec<_>, _>>()?;
    Ok((next_masses, next))
}

pub(crate) fn apply_elements(
    state: KeplerState,
    masses: &[PointMass],
    gravitational_constant: f64,
    elements: OrbitalElements,
) -> Result<Vec<PointMass>, OrbitalTransitionError> {
    if !elements.is_valid() {
        return Err(OrbitalTransitionError::Orbit(
            orbit::OrbitError::InvalidInput,
        ));
    }
    let pair_masses = pair_members(state.pair, masses)?;
    let propagated = orbit::pair_state_at(
        state.pair,
        &pair_masses,
        elements,
        state.barycenter,
        state.barycenter_velocity,
        gravitational_constant,
        0.0,
    )?;
    let mut updates = propagated
        .into_iter()
        .map(|body| (body.phenomenon, body))
        .collect::<std::collections::BTreeMap<_, _>>();
    Ok(masses
        .iter()
        .map(|body| updates.remove(&body.phenomenon).unwrap_or(*body))
        .collect())
}

fn pair_members(
    pair: OrbitPair,
    masses: &[PointMass],
) -> Result<Vec<PointMass>, OrbitalTransitionError> {
    let first = masses
        .iter()
        .find(|body| body.phenomenon == pair.first)
        .copied()
        .ok_or(crate::orbit::OrbitError::MissingMember)?;
    let second = masses
        .iter()
        .find(|body| body.phenomenon == pair.second)
        .copied()
        .ok_or(crate::orbit::OrbitError::MissingMember)?;
    Ok(vec![first, second])
}

fn orbital_mean_motion(
    elements: OrbitalElements,
    masses: &[PointMass],
    gravitational_constant: f64,
) -> f64 {
    let mass_sum: f64 = masses.iter().map(|body| body.mass).sum();
    (gravitational_constant * mass_sum / elements.semi_major_axis.powi(3)).sqrt()
}
