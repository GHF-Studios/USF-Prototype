use crate::{
    math::Vec3,
    poc_mass_field_bridge::{mass_field_from_procedures, mass_procedures_from_bodies},
    usf_content::fields::spherical_mass_procedures::{
        DIRECT_SOURCE_LIMIT, SphericalMassIndex, SphericalMassSource, direct_acceleration_samples,
        direct_pair_accelerations,
    },
    usf_content::fields::{
        gravity::GravitationalField,
        gravity::GravityFieldProcedure,
        mass::{MassContribution, MassField, MassFieldError, MassFieldProcedure},
    },
    usf_content::phenomena::point_mass::PointMassBody,
};
use std::collections::{BTreeMap, BTreeSet};
use usf_core::definition::KernelDefinition;
use usf_core::{
    field::{Field, FieldId, FieldInstance},
    kernel::Kernel,
    phenomenon::PhenomenonId,
};

/// Errors raised by the POC's gravity Field and evolution algorithm.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GravityError {
    InvalidSettings,
    InvalidBody(PhenomenonId),
    DuplicatePhenomenonId(PhenomenonId),
    InvalidMassContribution,
    InvalidMassSample,
    InvalidFieldBaseline,
    UnsupportedMassBaseline,
    UnexpectedMassFieldId,
    InvalidSamplePosition,
    InvalidGravitationalConstant,
    SingularUnsoftenedSample,
    NumericalOverflow,
    IdSpaceExhausted,
    MissingMassSample,
    MassField(MassFieldError),
}

impl From<MassFieldError> for GravityError {
    fn from(error: MassFieldError) -> Self {
        Self::MassField(error)
    }
}

pub const DEFINITION_ID: &str = "gravity-interaction";
pub const INPUT_FIELD_IDS: &[&str] = &[MassField::DEFINITION_ID];
pub const OUTPUT_FIELD_IDS: &[&str] = &[GravitationalField::DEFINITION_ID];

/// Barnes–Hut opening criterion used by the POC's spatial Gravity Field.
/// Smaller values visit more cells and improve accuracy; larger values accept
/// more distant aggregate cells.
const TREE_OPENING_ANGLE: f64 = 0.5;

/// Numerical controls for this POC's gravity integration.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GravitySettings {
    pub dt: f64,
    pub gravitational_constant: f64,
    pub softening: f64,
}

impl Default for GravitySettings {
    fn default() -> Self {
        Self {
            dt: 0.01,
            gravitational_constant: 1.0,
            softening: 0.1,
        }
    }
}

impl GravitySettings {
    pub fn is_valid(self) -> bool {
        let softening_squared = self.softening * self.softening;
        let minimum_denominator = softening_squared.powf(1.5);
        self.dt.is_finite()
            && self.dt > 0.0
            && self.gravitational_constant.is_finite()
            && self.gravitational_constant >= 0.0
            && self.softening.is_finite()
            && self.softening > 0.0
            && softening_squared.is_finite()
            && softening_squared > 0.0
            && minimum_denominator.is_finite()
            && minimum_denominator > 0.0
    }
}

pub(crate) struct DriftedTarget {
    body: PointMassBody,
    initial_acceleration: Vec3,
}

/// Inputs for softened or exact uniform-sphere evaluation.
pub struct GravityFieldInputs<'a, F: Field> {
    pub mass: &'a FieldInstance<F>,
    /// Persistent root contribution in the POC's acceleration Field.
    pub baseline_acceleration: Vec3,
    /// Newton's gravitational constant; finite and nonnegative.
    pub gravitational_constant: f64,
    /// `Some(value)` uses positive finite softening; `None` uses the exact
    /// uniform-sphere law.
    pub softening: Option<f64>,
    /// Scale-related mass procedures expressed in the output Field's chart.
    pub related_scale_mass: &'a [(
        crate::usf_content::universes::poc::PocScale,
        MassContribution,
    )],
}

/// Stateless authored mechanism that evaluates the gravitational Field from
/// the mass Field's exposed procedures.
#[derive(Clone, Copy, Debug, Default)]
pub struct GravityKernel;

/// Declarative information about the gravity Kernel, beside its algorithm.
pub fn definition() -> KernelDefinition {
    KernelDefinition {
        id: DEFINITION_ID.into(),
        name: "Gravity interaction".into(),
        rust_type: std::any::type_name::<GravityKernel>().into(),
        description: "Copies identified spherical procedures from the mass Field into a gravitational-acceleration Field.".into(),
        input_field_ids: INPUT_FIELD_IDS.iter().map(|id| (*id).into()).collect(),
        input_phenomenon_type_ids: Vec::new(),
        output_field_ids: OUTPUT_FIELD_IDS.iter().map(|id| (*id).into()).collect(),
    }
}

impl<'a, F> Kernel<GravityFieldInputs<'a, F>> for GravityKernel
where
    F: Field<Procedure = MassFieldProcedure>,
{
    type Output = FieldInstance<GravitationalField>;
    type Error = GravityError;

    /// Build the gravitational Field from procedures exposed by the same
    /// Mass Field instance used by the rest of the POC.
    fn evaluate(
        &mut self,
        inputs: &GravityFieldInputs<'a, F>,
    ) -> Result<Self::Output, Self::Error> {
        if inputs.mass.id().as_str() != MassField::DEFINITION_ID {
            return Err(GravityError::UnexpectedMassFieldId);
        }
        if !inputs.gravitational_constant.is_finite() || inputs.gravitational_constant < 0.0 {
            return Err(GravityError::InvalidGravitationalConstant);
        }
        if let Some(softening) = inputs.softening {
            if !softening.is_finite() || softening <= 0.0 {
                return Err(GravityError::InvalidSettings);
            }
        }
        if !inputs.baseline_acceleration.is_finite() {
            return Err(GravityError::InvalidFieldBaseline);
        }
        let mut mass_procedures = Vec::new();
        for procedure in inputs.mass.procedures() {
            match procedure {
                MassFieldProcedure::BaselineDensity(density) if *density != 0.0 => {
                    return Err(GravityError::UnsupportedMassBaseline);
                }
                MassFieldProcedure::BaselineDensity(_) => {}
                MassFieldProcedure::UniformSphere(contribution) => {
                    mass_procedures.push(*contribution)
                }
            }
        }
        evaluate_sources(
            &mass_procedures,
            inputs.related_scale_mass,
            inputs.baseline_acceleration,
            inputs.gravitational_constant,
            inputs.softening,
        )
    }
}

/// Advance the POC's target Phenomena under a Field sourced by the selected
/// Phenomena. Source membership and evolution membership are independent.
pub(crate) fn evolve(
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
    let initial_field = point_mass_field(sources, settings, baseline_acceleration)?;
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
    let next_field = point_mass_field(&moved_sources, settings, baseline_acceleration)?;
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

/// Sample an external-only procedural source set for the POC's scale-coupling
/// frame calculation. These sources are not Phenomena owned by the recipient
/// scale and therefore do not pass through its Mass Field classifier.
pub(crate) fn external_acceleration_samples(
    sources: &[MassContribution],
    positions: &[Vec3],
    settings: GravitySettings,
) -> Result<Vec<Vec3>, GravityError> {
    validate_settings(settings)?;
    if sources.iter().any(|source| !source.is_valid())
        || positions.iter().any(|position| !position.is_finite())
    {
        return Err(GravityError::InvalidMassContribution);
    }
    direct_acceleration_samples(
        sources,
        positions,
        settings.gravitational_constant,
        Some(settings.softening),
        Vec3([0.0; 3]),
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

/// Apply the position half of velocity-Verlet using one computed gravity Field.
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

/// Apply the velocity half of velocity-Verlet using the final gravity Field.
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

fn point_mass_field(
    sources: &[PointMassBody],
    settings: GravitySettings,
    baseline_acceleration: Vec3,
) -> Result<FieldInstance<GravitationalField>, GravityError> {
    let mass = mass_field_from_procedures(mass_procedures_from_bodies(sources), 0.0)?;
    GravityKernel.evaluate(&GravityFieldInputs {
        mass: &mass,
        baseline_acceleration,
        gravitational_constant: settings.gravitational_constant,
        softening: Some(settings.softening),
        related_scale_mass: &[],
    })
}

pub(crate) fn unsoftened_point_mass_field(
    sources: &[PointMassBody],
    gravitational_constant: f64,
    baseline_acceleration: Vec3,
) -> Result<FieldInstance<GravitationalField>, GravityError> {
    let mass = mass_field_from_procedures(mass_procedures_from_bodies(sources), 0.0)?;
    GravityKernel.evaluate(&GravityFieldInputs {
        mass: &mass,
        baseline_acceleration,
        gravitational_constant,
        softening: None,
        related_scale_mass: &[],
    })
}

pub(crate) fn sample_unsoftened_field(
    sources: &[PointMassBody],
    gravitational_constant: f64,
    baseline_acceleration: Vec3,
    position: Vec3,
) -> Result<Vec3, GravityError> {
    unsoftened_point_mass_field(sources, gravitational_constant, baseline_acceleration)?
        .sample(&position)
        .and_then(|sample| sample.ok_or(GravityError::MissingMassSample))
}

fn evaluate_sources(
    mass_procedures: &[MassContribution],
    related_scale_mass: &[(
        crate::usf_content::universes::poc::PocScale,
        MassContribution,
    )],
    baseline_acceleration: Vec3,
    gravitational_constant: f64,
    softening: Option<f64>,
) -> Result<FieldInstance<GravitationalField>, GravityError> {
    if mass_procedures
        .iter()
        .any(|contribution| !contribution.is_valid())
    {
        return Err(GravityError::InvalidMassContribution);
    }
    if related_scale_mass
        .iter()
        .any(|(_, contribution)| !contribution.is_valid())
    {
        return Err(GravityError::InvalidMassContribution);
    }
    let mut procedures = Vec::with_capacity(mass_procedures.len() + related_scale_mass.len() + 1);
    procedures.push(GravityFieldProcedure::BaselineAcceleration(
        baseline_acceleration,
    ));
    procedures.extend(
        mass_procedures
            .iter()
            .copied()
            .map(GravityFieldProcedure::SphericalMass),
    );
    procedures.extend(
        related_scale_mass
            .iter()
            .map(
                |(source_scale, contribution)| GravityFieldProcedure::RelatedScaleMass {
                    source_scale: *source_scale,
                    contribution: *contribution,
                },
            ),
    );
    let spatial_index =
        SphericalMassIndex::new(&procedures).map_err(|_| GravityError::NumericalOverflow)?;
    Ok(FieldInstance::new(
        FieldId::new(GravitationalField::DEFINITION_ID),
        GravitationalField {
            procedures,
            spatial_index,
            gravitational_constant,
            softening,
            opening_angle: TREE_OPENING_ANGLE,
        },
    ))
}
