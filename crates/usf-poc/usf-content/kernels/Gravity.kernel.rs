use crate::{
    math::Vec3,
    usf_content::fields::spherical_mass_index::SphericalMassIndex,
    usf_content::fields::{
        gravity::GravitationalField,
        gravity::GravityFieldProcedure,
        mass::{MassContribution, MassField, MassFieldProcedure, MassProcedureAccess},
    },
    usf_content::gravity_model::{GravityError, GravitySettings},
    usf_content::phenomena::point_mass::PointMassBody,
};
use std::collections::BTreeMap;
use usf_core::definition::KernelDefinition;
use usf_core::{
    field::{Field, FieldId, FieldInstance},
    kernel::Kernel,
};

pub const DEFINITION_ID: &str = "gravity-interaction";
pub const INPUT_FIELD_IDS: &[&str] = &[MassField::DEFINITION_ID];
pub const OUTPUT_FIELD_IDS: &[&str] = &[GravitationalField::DEFINITION_ID];

/// Barnes–Hut opening criterion used by the POC's spatial Gravity Field.
/// Smaller values visit more cells and improve accuracy; larger values accept
/// more distant aggregate cells.
const TREE_OPENING_ANGLE: f64 = 0.5;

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
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GravityKernel;

impl GravityKernel {
    pub(crate) fn point_mass_field(
        &mut self,
        procedures: &[MassContribution],
        settings: GravitySettings,
        baseline_acceleration: Vec3,
    ) -> Result<FieldInstance<GravitationalField>, GravityError> {
        let mass = MassField::instance(0.0, procedures.to_vec())?;
        self.evaluate(&GravityFieldInputs {
            mass: &mass,
            baseline_acceleration,
            gravitational_constant: settings.gravitational_constant,
            softening: Some(settings.softening),
            related_scale_mass: &[],
        })
    }

    pub(crate) fn sample_unsoftened_field(
        &mut self,
        sources: &[PointMassBody],
        gravitational_constant: f64,
        baseline_acceleration: Vec3,
        position: Vec3,
    ) -> Result<Vec3, GravityError> {
        self.unsoftened_point_mass_field(sources, gravitational_constant, baseline_acceleration)?
            .sample(&position)
            .and_then(|sample| sample.ok_or(GravityError::MissingMassSample))
    }

    pub(crate) fn unsoftened_point_mass_field(
        &mut self,
        sources: &[PointMassBody],
        gravitational_constant: f64,
        baseline_acceleration: Vec3,
    ) -> Result<FieldInstance<GravitationalField>, GravityError> {
        let mass = MassField::instance(0.0, mass_procedures_from_semantics(sources))?;
        self.evaluate(&GravityFieldInputs {
            mass: &mass,
            baseline_acceleration,
            gravitational_constant,
            softening: None,
            related_scale_mass: &[],
        })
    }
}

/// Express accepted PointMass state as the corresponding authored Mass Field
/// procedures at the Gravity Kernel input boundary.
pub(crate) fn mass_procedures_from_semantics(masses: &[PointMassBody]) -> Vec<MassContribution> {
    masses
        .iter()
        .map(|body| {
            crate::usf_content::gravity::mass_procedure_from_semantic(body.id(), body.state())
        })
        .collect()
}

/// Carry accepted Field procedures forward with evolved matching bodies while
/// preserving the procedure-owned physical parameters and unrelated sources.
pub(crate) fn synchronize_mass_procedure_kinematics(
    procedures: &mut [MassContribution],
    bodies: &[PointMassBody],
) {
    let bodies = bodies
        .iter()
        .map(|body| (body.id(), body))
        .collect::<BTreeMap<_, _>>();
    for procedure in procedures {
        let Some(body) = bodies.get(&procedure.identity) else {
            continue;
        };
        procedure.position = body.state().position;
        procedure.velocity = body.state().velocity;
    }
}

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
    F: Field,
    F::Procedures: MassProcedureAccess,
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
        let mut unsupported_baseline = false;
        inputs
            .mass
            .procedures()
            .visit_mass_procedures(&mut |procedure| match procedure {
                MassFieldProcedure::BaselineDensity(density) if *density != 0.0 => {
                    unsupported_baseline = true;
                }
                MassFieldProcedure::BaselineDensity(_) => {}
                MassFieldProcedure::UniformSphere(contribution) => {
                    mass_procedures.push(*contribution)
                }
            });
        if unsupported_baseline {
            return Err(GravityError::UnsupportedMassBaseline);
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
