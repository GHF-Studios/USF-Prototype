use crate::{
    math::Vec3,
    poc_mass_field_bridge::mass_procedures_from_bodies,
    usf_content::{
        fields::spherical_mass_procedures::{
            DIRECT_SOURCE_LIMIT, SphericalMassSource, direct_acceleration_samples,
            direct_pair_accelerations,
        },
        gravity_model::{GravityError, GravitySettings},
        kernels::gravity::GravityKernel,
        phenomena::point_mass::{POINT_MASS_TYPE_ID, PointMassBody},
    },
};
use std::collections::{BTreeMap, BTreeSet};
use usf_core::{definition::KernelDefinition, field::Field, kernel::Kernel};

pub const DEFINITION_ID: &str = "newtonian-n-body-evolution";

/// One candidate velocity-Verlet transition for authored point-mass sources.
pub struct NBodyGravityInputs<'a> {
    pub targets: &'a [PointMassBody],
    pub sources: &'a [PointMassBody],
    pub settings: GravitySettings,
    pub baseline_acceleration: Vec3,
    /// The composed Field-derivation Kernel used by the indexed large-source
    /// path. Small sets use its same content law through a fused evaluator.
    pub gravity_field_kernel: GravityKernel,
}

/// Newtonian N-body candidate evolution for the POC's spherical-mass domain.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct NBodyGravityKernel;

pub fn definition() -> KernelDefinition {
    KernelDefinition {
        id: DEFINITION_ID.into(),
        name: "Newtonian N-body evolution".into(),
        rust_type: std::any::type_name::<NBodyGravityKernel>().into(),
        description: "Prepares candidate point-mass states with velocity-Verlet under the POC spherical-mass gravity model. It does not publish accepted state.".into(),
        input_field_ids: Vec::new(),
        input_phenomenon_type_ids: vec![POINT_MASS_TYPE_ID.into()],
        output_field_ids: Vec::new(),
    }
}

impl Kernel<NBodyGravityInputs<'_>> for NBodyGravityKernel {
    type Output = Vec<PointMassBody>;
    type Error = GravityError;

    fn evaluate(&mut self, inputs: &NBodyGravityInputs<'_>) -> Result<Self::Output, Self::Error> {
        evolve(
            inputs.gravity_field_kernel,
            inputs.targets,
            inputs.sources,
            inputs.settings,
            inputs.baseline_acceleration,
        )
    }
}

/// Intermediate velocity-Verlet state shared with analytic-pair spectators.
pub(crate) struct DriftedTarget {
    body: PointMassBody,
    initial_acceleration: Vec3,
}
/// Advance the POC's target Phenomena under a Field sourced by the selected
/// Phenomena. Source membership and evolution membership are independent.
fn evolve(
    mut gravity_field_kernel: GravityKernel,
    targets: &[PointMassBody],
    sources: &[PointMassBody],
    settings: GravitySettings,
    baseline_acceleration: Vec3,
) -> Result<Vec<PointMassBody>, GravityError> {
    validate_settings(settings)?;
    validate_point_masses(targets)?;
    if !std::ptr::eq(targets, sources) {
        validate_point_masses(sources)?;
    }
    if sources.len() <= DIRECT_SOURCE_LIMIT {
        return evolve_direct(targets, sources, settings, baseline_acceleration);
    }
    let initial_field =
        gravity_field_kernel.point_mass_field(sources, settings, baseline_acceleration)?;
    let drifted = drift_targets(targets, &initial_field, settings.dt)?;
    let moved_by_id = drifted
        .iter()
        .map(|target| (target.body.id(), &target.body))
        .collect::<BTreeMap<_, _>>();
    let moved_sources = sources
        .iter()
        .map(|source| {
            moved_by_id
                .get(&source.id())
                .map_or_else(|| source.clone(), |moved| (*moved).clone())
        })
        .collect::<Vec<_>>();
    let next_field =
        gravity_field_kernel.point_mass_field(&moved_sources, settings, baseline_acceleration)?;
    kick_targets(drifted, &next_field, settings.dt)
}

/// Fused exact evolution for small source sets. The same spherical procedure
/// law used by `GravitationalField::sample` is evaluated in batches, avoiding
/// repeated Field, procedure, and spatial-index construction during a step.
fn evolve_direct(
    targets: &[PointMassBody],
    sources: &[PointMassBody],
    settings: GravitySettings,
    baseline_acceleration: Vec3,
) -> Result<Vec<PointMassBody>, GravityError> {
    if !baseline_acceleration.is_finite() {
        return Err(GravityError::InvalidFieldBaseline);
    }
    let initial_procedures = mass_procedures_from_bodies(sources);
    let target_positions = targets
        .iter()
        .map(|body| body.state().position)
        .collect::<Vec<_>>();
    let same_source_and_target_set = same_id_sequence(sources, targets);
    let initial_acceleration = acceleration_samples(
        &initial_procedures,
        &target_positions,
        settings,
        baseline_acceleration,
        same_source_and_target_set,
    )?;

    let half_dt_squared = 0.5 * settings.dt * settings.dt;
    let drifted = targets
        .iter()
        .zip(initial_acceleration)
        .map(|(body, initial_acceleration)| {
            let mut body = body.clone();
            body.state_mut().position = body
                .state()
                .position
                .add(body.state().velocity.scale(settings.dt))
                .add(initial_acceleration.scale(half_dt_squared));
            DriftedTarget {
                body,
                initial_acceleration,
            }
        })
        .collect::<Vec<_>>();
    if drifted
        .iter()
        .any(|target| !target.body.state().position.is_finite())
    {
        return Err(GravityError::NumericalOverflow);
    }

    let moved_sources = if same_source_and_target_set {
        drifted
            .iter()
            .map(|target| target.body.clone())
            .collect::<Vec<_>>()
    } else {
        let moved_by_id = drifted
            .iter()
            .map(|target| (target.body.id(), &target.body))
            .collect::<BTreeMap<_, _>>();
        sources
            .iter()
            .map(|source| {
                moved_by_id
                    .get(&source.id())
                    .map_or_else(|| source.clone(), |moved| (*moved).clone())
            })
            .collect::<Vec<_>>()
    };
    let next_procedures = mass_procedures_from_bodies(&moved_sources);
    let drifted_positions = drifted
        .iter()
        .map(|target| target.body.state().position)
        .collect::<Vec<_>>();
    let next_acceleration = acceleration_samples(
        &next_procedures,
        &drifted_positions,
        settings,
        baseline_acceleration,
        same_source_and_target_set,
    )?;
    drifted
        .into_iter()
        .zip(next_acceleration)
        .map(|(target, after)| {
            let mut updated = target.body;
            updated.state_mut().velocity = updated.state().velocity.add(
                target
                    .initial_acceleration
                    .add(after)
                    .scale(0.5 * settings.dt),
            );
            updated
                .state()
                .velocity
                .is_finite()
                .then_some(updated)
                .ok_or(GravityError::NumericalOverflow)
        })
        .collect()
}

fn acceleration_samples<S: SphericalMassSource>(
    procedures: &[S],
    positions: &[Vec3],
    settings: GravitySettings,
    baseline_acceleration: Vec3,
    same_source_and_target_set: bool,
) -> Result<Vec<Vec3>, GravityError> {
    if same_source_and_target_set {
        if let Some(accelerations) = direct_pair_accelerations(
            procedures,
            positions,
            settings.gravitational_constant,
            settings.softening,
            baseline_acceleration,
        )
        .map_err(|_| GravityError::NumericalOverflow)?
        {
            return Ok(accelerations);
        }
    }
    direct_acceleration_samples(
        procedures,
        positions,
        settings.gravitational_constant,
        Some(settings.softening),
        baseline_acceleration,
    )
    .map_err(|_| GravityError::NumericalOverflow)
}

fn same_id_sequence(first: &[PointMassBody], second: &[PointMassBody]) -> bool {
    first.len() == second.len()
        && first
            .iter()
            .zip(second)
            .all(|(first, second)| first.id() == second.id())
}

/// Apply the velocity-Verlet position step using one computed Field. This
/// shared primitive is also used for non-pair targets in the Kepler regime.
pub(crate) fn drift_targets<F>(
    targets: &[PointMassBody],
    field: &F,
    dt: f64,
) -> Result<Vec<DriftedTarget>, GravityError>
where
    F: Field<Address = Vec3, Value = Vec3, Error = GravityError>,
{
    if !dt.is_finite() || dt <= 0.0 {
        return Err(GravityError::InvalidSettings);
    }
    validate_point_masses(targets)?;
    let acceleration = targets
        .iter()
        .map(|body| {
            field
                .sample(&body.state().position)?
                .ok_or(GravityError::MissingMassSample)
        })
        .collect::<Result<Vec<_>, _>>()?;
    let half_dt_squared = 0.5 * dt * dt;
    let drifted = targets
        .iter()
        .zip(&acceleration)
        .map(|(body, initial_acceleration)| {
            let mut body = body.clone();
            body.state_mut().position = body
                .state()
                .position
                .add(body.state().velocity.scale(dt))
                .add(initial_acceleration.scale(half_dt_squared));
            DriftedTarget {
                body,
                initial_acceleration: *initial_acceleration,
            }
        })
        .collect::<Vec<_>>();
    if drifted
        .iter()
        .any(|target| !target.body.state().position.is_finite())
    {
        return Err(GravityError::NumericalOverflow);
    }
    Ok(drifted)
}

/// Apply the velocity-Verlet velocity step using the final Field for targets
/// already drifted to the endpoint.
pub(crate) fn kick_targets<F>(
    drifted: Vec<DriftedTarget>,
    field: &F,
    dt: f64,
) -> Result<Vec<PointMassBody>, GravityError>
where
    F: Field<Address = Vec3, Value = Vec3, Error = GravityError>,
{
    if !dt.is_finite() || dt <= 0.0 {
        return Err(GravityError::InvalidSettings);
    }
    let next_acceleration = drifted
        .iter()
        .map(|target| {
            field
                .sample(&target.body.state().position)?
                .ok_or(GravityError::MissingMassSample)
        })
        .collect::<Result<Vec<_>, _>>()?;
    drifted
        .into_iter()
        .zip(next_acceleration)
        .map(|(target, after)| {
            let mut updated = target.body;
            updated.state_mut().velocity = updated
                .state()
                .velocity
                .add(target.initial_acceleration.add(after).scale(0.5 * dt));
            updated
                .state()
                .velocity
                .is_finite()
                .then_some(updated)
                .ok_or(GravityError::NumericalOverflow)
        })
        .collect()
}

pub(crate) fn validate_point_masses(bodies: &[PointMassBody]) -> Result<(), GravityError> {
    let mut ids = BTreeSet::new();
    for body in bodies {
        if !body.state().radius.is_finite()
            || body.state().radius <= 0.0
            || !body.state().radius.powi(2).is_finite()
            || !body.state().average_density.is_finite()
            || body.state().average_density < 0.0
            || body.state().mass().is_none()
            || !body.state().position.is_finite()
            || !body.state().velocity.is_finite()
        {
            return Err(GravityError::InvalidBody(body.id()));
        }
        if !ids.insert(body.id()) {
            return Err(GravityError::DuplicatePhenomenonId(body.id()));
        }
    }
    Ok(())
}

fn validate_settings(settings: GravitySettings) -> Result<(), GravityError> {
    settings
        .is_valid()
        .then_some(())
        .ok_or(GravityError::InvalidSettings)
}
