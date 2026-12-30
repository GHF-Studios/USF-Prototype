use crate::{
    math::Vec3,
    usf_content::fields::spherical_mass_index::{
        DIRECT_SOURCE_LIMIT, SphericalMassSource, direct_acceleration_samples,
    },
    usf_content::{
        fields::mass::{MassContribution, MassField},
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
    /// Accepted local and related-scale Mass Field procedures. This is the
    /// source authority for the force calculation; target Phenomena remain
    /// the state that this Kernel advances.
    pub source_procedures: &'a [MassContribution],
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
        input_field_ids: vec![MassField::DEFINITION_ID.into()],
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
            inputs.source_procedures,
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
    source_procedures: &[MassContribution],
    settings: GravitySettings,
    baseline_acceleration: Vec3,
) -> Result<Vec<PointMassBody>, GravityError> {
    validate_settings(settings)?;
    validate_point_masses(targets)?;
    let mut source_ids = BTreeSet::new();
    if source_procedures
        .iter()
        .any(|procedure| !procedure.is_valid() || !source_ids.insert(procedure.identity))
    {
        return Err(GravityError::InvalidMassContribution);
    }
    if source_procedures.len() <= DIRECT_SOURCE_LIMIT {
        return evolve_direct(targets, source_procedures, settings, baseline_acceleration);
    }
    let initial_field = gravity_field_kernel.point_mass_field(
        source_procedures,
        settings,
        baseline_acceleration,
    )?;
    let drifted = drift_targets(targets, &initial_field, settings.dt)?;
    let moved_sources = move_source_procedures(source_procedures, &drifted);
    let next_field =
        gravity_field_kernel.point_mass_field(&moved_sources, settings, baseline_acceleration)?;
    kick_targets(drifted, &next_field, settings.dt)
}

/// Fused exact evolution for small source sets. The same spherical procedure
/// law used by `GravitationalField::sample` is evaluated in batches, avoiding
/// repeated Field, procedure, and spatial-index construction during a step.
fn evolve_direct(
    targets: &[PointMassBody],
    source_procedures: &[MassContribution],
    settings: GravitySettings,
    baseline_acceleration: Vec3,
) -> Result<Vec<PointMassBody>, GravityError> {
    if !baseline_acceleration.is_finite() {
        return Err(GravityError::InvalidFieldBaseline);
    }
    let target_positions = targets
        .iter()
        .map(|body| body.state().position)
        .collect::<Vec<_>>();
    let same_source_and_target_set = same_procedure_id_sequence(source_procedures, targets);
    let initial_acceleration = acceleration_samples(
        source_procedures,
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

    let next_procedures = move_source_procedures(source_procedures, &drifted);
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

fn move_source_procedures(
    sources: &[MassContribution],
    drifted: &[DriftedTarget],
) -> Vec<MassContribution> {
    let moved_by_id = drifted
        .iter()
        .map(|target| (target.body.id(), &target.body))
        .collect::<BTreeMap<_, _>>();
    sources
        .iter()
        .map(|source| {
            let Some(moved) = moved_by_id.get(&source.identity) else {
                return *source;
            };
            MassContribution {
                identity: source.identity,
                position: moved.state().position,
                velocity: moved.state().velocity,
                radius: source.radius,
                average_density: source.average_density,
            }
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

/// Evaluate an isolated, non-overlapping source/target set by unordered
/// pairs. An overlapping pair falls back to the general directed Field law.
fn direct_pair_accelerations<S: SphericalMassSource>(
    procedures: &[S],
    positions: &[Vec3],
    gravitational_constant: f64,
    softening: f64,
    baseline: Vec3,
) -> Result<Option<Vec<Vec3>>, GravityError> {
    let spheres = procedures
        .iter()
        .filter_map(SphericalMassSource::spherical_mass)
        .map(|contribution| {
            let mass = contribution
                .total_mass()
                .ok_or(GravityError::InvalidMassContribution)?;
            Ok((contribution, mass))
        })
        .collect::<Result<Vec<_>, GravityError>>()?;
    if spheres.len() != positions.len()
        || spheres
            .iter()
            .zip(positions)
            .any(|((sphere, _), position)| sphere.position != *position)
    {
        return Ok(None);
    }

    let mut accelerations = vec![baseline; positions.len()];
    for first in 0..spheres.len() {
        for second in (first + 1)..spheres.len() {
            let displacement = positions[second].subtract(positions[first]);
            let distance_squared = displacement.squared_length();
            if !distance_squared.is_finite() {
                return Err(GravityError::NumericalOverflow);
            }
            let first_radius = spheres[first].0.radius;
            let second_radius = spheres[second].0.radius;
            if distance_squared < first_radius.max(second_radius).powi(2) {
                return Ok(None);
            }

            let softened_distance_squared = distance_squared + softening * softening;
            let scale = gravitational_constant
                / (softened_distance_squared * softened_distance_squared.sqrt());
            accelerations[first] =
                accelerations[first].add(displacement.scale(scale * spheres[second].1));
            accelerations[second] =
                accelerations[second].subtract(displacement.scale(scale * spheres[first].1));
        }
    }
    if accelerations.iter().all(|value| value.is_finite()) {
        Ok(Some(accelerations))
    } else {
        Err(GravityError::NumericalOverflow)
    }
}

fn same_procedure_id_sequence(first: &[MassContribution], second: &[PointMassBody]) -> bool {
    first.len() == second.len()
        && first
            .iter()
            .zip(second)
            .all(|(first, second)| first.identity == second.id())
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
