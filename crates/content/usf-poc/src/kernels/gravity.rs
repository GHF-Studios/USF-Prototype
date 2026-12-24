use crate::{
    fields::gravity::GravitationalField,
    fields::mass::{MassField, MassSource, MassSourceField},
    gravity::GravityError,
};
use usf_core::{
    definition::KernelDefinition,
    field::{FieldId, FieldInstance},
};

pub const DEFINITION_ID: &str = "gravity-interaction";
pub const INPUT_FIELD_IDS: &[&str] = &[MassField::DEFINITION_ID];
pub const OUTPUT_FIELD_IDS: &[&str] = &[GravitationalField::DEFINITION_ID];

/// Inputs for softened or exact uniform-sphere evaluation.
pub struct GravityFieldInputs<'a, F> {
    pub mass: &'a FieldInstance<F>,
    /// Newton's gravitational constant; finite and nonnegative.
    pub gravitational_constant: f64,
    /// `Some(value)` uses positive finite softening; `None` uses the exact
    /// uniform-sphere law.
    pub softening: Option<f64>,
}

/// Declarative information about the gravity Kernel, beside its algorithm.
pub fn definition() -> KernelDefinition {
    KernelDefinition {
        id: DEFINITION_ID.into(),
        name: "Gravity interaction".into(),
        rust_type: std::any::type_name::<
            fn(
                &GravityFieldInputs<'static, MassField>,
            ) -> Result<FieldInstance<GravitationalField>, GravityError>,
        >()
        .into(),
        description: "Copies spherical source procedures from the mass Field into a gravitational-acceleration Field.".into(),
        input_field_ids: INPUT_FIELD_IDS.iter().map(|id| (*id).into()).collect(),
        input_phenomenon_type_ids: Vec::new(),
        output_field_ids: OUTPUT_FIELD_IDS.iter().map(|id| (*id).into()).collect(),
    }
}

/// Build the gravitational Field from the procedural source data exposed by
/// the same Mass Field instance used by the rest of the POC.
pub fn evaluate<F>(
    inputs: &GravityFieldInputs<'_, F>,
) -> Result<FieldInstance<GravitationalField>, GravityError>
where
    F: MassSourceField,
{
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
    evaluate_sources(
        inputs.mass.representation().mass_sources(),
        inputs.gravitational_constant,
        inputs.softening,
    )
}

fn evaluate_sources(
    mass_sources: &[MassSource],
    gravitational_constant: f64,
    softening: Option<f64>,
) -> Result<FieldInstance<GravitationalField>, GravityError> {
    for source in mass_sources {
        if !source.position.is_finite()
            || !source.radius.is_finite()
            || source.radius <= 0.0
            || !source.radius.powi(2).is_finite()
            || !source.average_density.is_finite()
            || source.average_density < 0.0
            || !source.total_mass().is_finite()
        {
            return Err(GravityError::InvalidMassSource);
        }
    }
    Ok(FieldInstance::new(
        FieldId::new(GravitationalField::DEFINITION_ID),
        GravitationalField {
            sources: mass_sources.to_vec(),
            gravitational_constant,
            softening,
        },
    ))
}
