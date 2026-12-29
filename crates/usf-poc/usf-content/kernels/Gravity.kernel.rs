use crate::{
    math::Vec3,
    poc_mass_field_bridge::{mass_field_from_procedures, mass_procedures_from_bodies},
    usf_content::fields::spherical_mass_procedures::{
        SphericalMassIndex, direct_acceleration_samples,
    },
    usf_content::fields::{
        gravity::GravitationalField,
        gravity::GravityFieldProcedure,
        mass::{MassContribution, MassField, MassFieldError, MassFieldProcedure},
    },
    usf_content::phenomena::point_mass::PointMassBody,
};
use usf_core::definition::KernelDefinition;
use usf_core::{
    field::{Field, FieldId, FieldInstance},
    kernel::Kernel,
    phenomenon::PhenomenonId,
};

/// Errors raised by the POC's gravity Field and evolution mechanisms.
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

/// Numerical controls shared by this POC's Newtonian gravity mechanisms.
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

fn validate_settings(settings: GravitySettings) -> Result<(), GravityError> {
    settings
        .is_valid()
        .then_some(())
        .ok_or(GravityError::InvalidSettings)
}

pub(crate) fn point_mass_field(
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
