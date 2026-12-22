//! Candidate physical-state advancement for the gravity POC's two models.

use crate::{
    gravity::{step_masses_from_sources, GravitySettings, PointMass, Vec3},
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
    let propagated = orbit::pair_state_at(
        state.pair,
        masses,
        state.elements,
        state.barycenter,
        state.barycenter_velocity,
        settings.gravitational_constant,
        settings.dt,
    )
    .map_err(OrbitalTransitionError::from)?;
    let elements = OrbitalElements {
        mean_anomaly: (state.elements.mean_anomaly
            + orbital_mean_motion(state.elements, masses, settings.gravitational_constant)
                * settings.dt)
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
    Ok((propagated.to_vec(), next))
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
    orbit::pair_state_at(
        state.pair,
        masses,
        elements,
        state.barycenter,
        state.barycenter_velocity,
        gravitational_constant,
        0.0,
    )
    .map(|state| state.to_vec())
    .map_err(Into::into)
}

fn orbital_mean_motion(
    elements: OrbitalElements,
    masses: &[PointMass],
    gravitational_constant: f64,
) -> f64 {
    let mass_sum: f64 = masses.iter().map(|body| body.mass).sum();
    (gravitational_constant * mass_sum / elements.semi_major_axis.powi(3)).sqrt()
}
