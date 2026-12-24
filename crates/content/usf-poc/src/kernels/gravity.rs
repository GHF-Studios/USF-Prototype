use crate::{
    fields::gravity::GravitationalField,
    fields::mass::{MassField, MassSourceField},
    gravity::GravityError,
};
use usf_core::{
    field::{FieldId, FieldInstance},
    kernel::Kernel,
};

/// Typed Rust Kernel over the mass Field's sampling and source-domain
/// contract. It copies source procedures rather than reconstructing them from
/// samples, and does not depend on Phenomenon state or Field storage.
pub struct GravityKernel;
impl GravityKernel {
    /// Stable content identity shared with the authored definition inventory.
    pub const DEFINITION_ID: &'static str = "gravity-interaction";
    /// Field dependencies consumed by this Kernel.
    pub const INPUT_FIELD_IDS: &'static [&'static str] =
        &[crate::fields::mass::MassField::DEFINITION_ID];
    /// Fields computed by this Kernel.
    pub const OUTPUT_FIELD_IDS: &'static [&'static str] = &[GravitationalField::DEFINITION_ID];
}

/// Inputs for softened or exact uniform-sphere evaluation.
pub struct GravityFieldInputs<'a, F> {
    pub mass: &'a FieldInstance<F>,
    /// Newton's gravitational constant; finite and nonnegative.
    pub gravitational_constant: f64,
    /// `Some(value)` uses positive finite softening; `None` uses the exact
    /// exact uniform-sphere law.
    pub softening: Option<f64>,
}

impl<'a, F> Kernel<GravityFieldInputs<'a, F>> for GravityKernel
where
    F: MassSourceField,
{
    type Output = FieldInstance<GravitationalField>;
    type Error = GravityError;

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
        evaluate_sources(
            inputs.mass.representation().mass_sources(),
            inputs.gravitational_constant,
            inputs.softening,
        )
    }
}

fn evaluate_sources(
    mass_sources: &[crate::fields::mass::MassSource],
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
