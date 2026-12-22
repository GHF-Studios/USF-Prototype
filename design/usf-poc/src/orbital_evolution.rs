//! Candidate physical-state advancement for the gravity POC's two models.

use crate::{
    gravity::{step_masses, GravitySettings, PointMass, Vec3},
    orbit::{self, OrbitPair, OrbitalElements},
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
    settings: GravitySettings,
) -> Result<Vec<PointMass>, String> {
    step_masses(masses, settings).map_err(|error| format!("{error:?}"))
}

pub(crate) fn advance_kepler(
    state: KeplerState,
    masses: &[PointMass],
    settings: GravitySettings,
) -> Result<(Vec<PointMass>, KeplerState), String> {
    let propagated = orbit::pair_state_at(
        state.pair,
        masses,
        state.elements,
        state.barycenter,
        state.barycenter_velocity,
        settings.gravitational_constant,
        settings.dt,
    )
    .map_err(|error| format!("{error:?}"))?;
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
) -> Result<Vec<PointMass>, String> {
    if !elements.is_valid() {
        return Err("orbital elements are outside the supported finite elliptic domain".into());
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
    .map_err(|error| format!("{error:?}"))
}

fn orbital_mean_motion(
    elements: OrbitalElements,
    masses: &[PointMass],
    gravitational_constant: f64,
) -> f64 {
    let mass_sum: f64 = masses.iter().map(|body| body.mass).sum();
    (gravitational_constant * mass_sum / elements.semi_major_axis.powi(3)).sqrt()
}
