//! POC adapters between model selection and authored evolution Kernels.

use crate::{
    math::Vec3,
    transition_error::OrbitalTransitionError,
    usf_content::{
        fields::mass::MassContribution,
        gravity_model::GravitySettings,
        kernels::{
            gravity::GravityKernel,
            kepler_pair_evolution::{
                KeplerPairEvolutionInput, KeplerPairEvolutionKernel, KeplerPairEvolutionSettings,
                KeplerPairState,
            },
            n_body_gravity::{NBodyGravityInputs, NBodyGravityKernel},
        },
        phenomena::point_mass::PointMassBody,
        semantic_states::orbit::OrbitalElements,
    },
};
use usf_core::kernel::Kernel;

pub(crate) fn advance_n_body(
    mut kernel: NBodyGravityKernel,
    gravity_field_kernel: GravityKernel,
    masses: &[PointMassBody],
    source_procedures: &[MassContribution],
    settings: GravitySettings,
    baseline_acceleration: Vec3,
) -> Result<Vec<PointMassBody>, OrbitalTransitionError> {
    kernel
        .evaluate(&NBodyGravityInputs {
            targets: masses,
            source_procedures,
            settings,
            baseline_acceleration,
            gravity_field_kernel,
        })
        .map_err(Into::into)
}

pub(crate) fn advance_kepler(
    mut kernel: KeplerPairEvolutionKernel,
    gravity_field_kernel: GravityKernel,
    state: KeplerPairState,
    masses: &[PointMassBody],
    source_procedures: &[MassContribution],
    settings: GravitySettings,
    baseline_acceleration: Vec3,
) -> Result<(Vec<PointMassBody>, KeplerPairState), OrbitalTransitionError> {
    let output = kernel.evaluate(&KeplerPairEvolutionInput {
        state,
        masses,
        source_procedures,
        settings: KeplerPairEvolutionSettings {
            dt: settings.dt,
            gravitational_constant: settings.gravitational_constant,
        },
        baseline_acceleration,
        gravity_field_kernel,
    })?;
    Ok((output.masses, output.state))
}

pub(crate) fn apply_elements(
    kernel: KeplerPairEvolutionKernel,
    state: KeplerPairState,
    masses: &[PointMassBody],
    gravitational_constant: f64,
    elements: OrbitalElements,
) -> Result<Vec<PointMassBody>, OrbitalTransitionError> {
    kernel
        .apply_elements(state, masses, gravitational_constant, elements)
        .map_err(Into::into)
}
