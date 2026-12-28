//! Candidate physical-state advancement for the gravity POC's two models.

use super::mechanics::{self as orbit, OrbitError, OrbitPair, OrbitalElements};
use crate::{
    math::Vec3,
    transition_error::OrbitalTransitionError,
    usf_content::{
        kernels::gravity::{self as gravity_kernel, GravitySettings},
        phenomena::point_mass::PointMassBody,
    },
};

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct KeplerState {
    pub pair: OrbitPair,
    pub elements: OrbitalElements,
    pub barycenter: Vec3,
    pub barycenter_velocity: Vec3,
}

pub(crate) fn advance_n_body(
    masses: &[PointMassBody],
    sources: &[PointMassBody],
    settings: GravitySettings,
    baseline_acceleration: Vec3,
) -> Result<Vec<PointMassBody>, OrbitalTransitionError> {
    gravity_kernel::evolve(masses, sources, settings, baseline_acceleration).map_err(Into::into)
}

pub(crate) fn advance_kepler(
    state: KeplerState,
    masses: &[PointMassBody],
    settings: GravitySettings,
    baseline_acceleration: Vec3,
) -> Result<(Vec<PointMassBody>, KeplerState), OrbitalTransitionError> {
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
    let mean_motion = orbital_mean_motion(
        state.elements,
        &pair_masses,
        settings.gravitational_constant,
    )
    .map_err(OrbitalTransitionError::from)?;
    let elements = OrbitalElements {
        mean_anomaly: (state.elements.mean_anomaly + mean_motion * settings.dt)
            .rem_euclid(std::f64::consts::TAU),
        ..state.elements
    };
    let next = KeplerState {
        elements,
        barycenter: state
            .barycenter
            .add(state.barycenter_velocity.scale(settings.dt))
            .add(baseline_acceleration.scale(0.5 * settings.dt * settings.dt)),
        barycenter_velocity: state
            .barycenter_velocity
            .add(baseline_acceleration.scale(settings.dt)),
        ..state
    };
    let spectators = masses
        .iter()
        .cloned()
        .filter(|body| body.id() != state.pair.first && body.id() != state.pair.second)
        .collect::<Vec<_>>();
    let barycenter_displacement = baseline_acceleration.scale(0.5 * settings.dt * settings.dt);
    let translate_pair = |mut body: PointMassBody| {
        body.state_mut().position = body.state().position.add(barycenter_displacement);
        body.state_mut().velocity = body
            .state()
            .velocity
            .add(baseline_acceleration.scale(settings.dt));
        body
    };
    let propagated = propagated.map(translate_pair);
    if spectators.is_empty() {
        return Ok((propagated.to_vec(), next));
    }
    let initial_field = gravity_kernel::unsoftened_point_mass_field(
        &pair_masses,
        settings.gravitational_constant,
        baseline_acceleration,
    )?;
    let next_field = gravity_kernel::unsoftened_point_mass_field(
        &propagated,
        settings.gravitational_constant,
        baseline_acceleration,
    )?;
    let drifted = gravity_kernel::drift_targets(&spectators, &initial_field, settings.dt)?;
    let advanced_spectators = gravity_kernel::kick_targets(drifted, &next_field, settings.dt)?;
    let mut updates = propagated
        .into_iter()
        .chain(advanced_spectators)
        .map(|body| (body.id(), body))
        .collect::<std::collections::BTreeMap<_, _>>();
    let next_masses = masses
        .iter()
        .map(|body| {
            updates
                .remove(&body.id())
                .ok_or(crate::orbit::mechanics::OrbitError::MissingMember)
        })
        .collect::<Result<Vec<_>, _>>()?;
    Ok((next_masses, next))
}

pub(crate) fn apply_elements(
    state: KeplerState,
    masses: &[PointMassBody],
    gravitational_constant: f64,
    elements: OrbitalElements,
) -> Result<Vec<PointMassBody>, OrbitalTransitionError> {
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
        .map(|body| (body.id(), body))
        .collect::<std::collections::BTreeMap<_, _>>();
    Ok(masses
        .iter()
        .map(|body| updates.remove(&body.id()).unwrap_or_else(|| body.clone()))
        .collect())
}

fn pair_members(
    pair: OrbitPair,
    masses: &[PointMassBody],
) -> Result<Vec<PointMassBody>, OrbitalTransitionError> {
    let first = masses
        .iter()
        .find(|body| body.id() == pair.first)
        .cloned()
        .ok_or(crate::orbit::mechanics::OrbitError::MissingMember)?;
    let second = masses
        .iter()
        .find(|body| body.id() == pair.second)
        .cloned()
        .ok_or(crate::orbit::mechanics::OrbitError::MissingMember)?;
    Ok(vec![first, second])
}

fn orbital_mean_motion(
    elements: OrbitalElements,
    masses: &[PointMassBody],
    gravitational_constant: f64,
) -> Result<f64, OrbitError> {
    let mass_sum = masses
        .iter()
        .try_fold(0.0, |sum, body| body.state().mass().map(|mass| sum + mass))
        .ok_or(OrbitError::InvalidInput)?;
    let mean_motion = (gravitational_constant * mass_sum / elements.semi_major_axis.powi(3)).sqrt();
    mean_motion
        .is_finite()
        .then_some(mean_motion)
        .ok_or(OrbitError::NumericalFailure)
}
