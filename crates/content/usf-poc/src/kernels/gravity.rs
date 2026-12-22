use crate::{
    fields::gravity::GravitationalField,
    fields::mass::{MassField, MassSourceField},
    gravity::{GravityError, GravitySettings, Vec3, validate_settings},
};
use usf_core::{
    field::{FieldId, FieldInstance},
    kernel::Kernel,
};

/// Ordinary typed Rust Kernel over the mass Field's sampling and source-domain
/// contract. It does not depend on PointMass or a storage representation.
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

/// Independently selectable inverse-square gravity Kernel with no softening.
/// The POC uses it for the isolated two-body model; it still evaluates a
/// regular point-source Field and reports the singular source location when
/// sampled there.
pub struct UnsoftenedGravityKernel;
impl UnsoftenedGravityKernel {
    pub const DEFINITION_ID: &'static str = "gravity-unsoftened";
    pub const INPUT_FIELD_IDS: &'static [&'static str] =
        &[crate::fields::mass::MassField::DEFINITION_ID];
    pub const OUTPUT_FIELD_IDS: &'static [&'static str] = &[GravitationalField::DEFINITION_ID];
}

/// Explicit input contract for the POC's softened/ordinary gravity evaluation.
pub struct GravityFieldInputs<'a, F> {
    pub mass: &'a FieldInstance<F>,
    pub settings: GravitySettings,
}

/// Explicit input contract for the POC's exact two-body gravity Field.
pub struct UnsoftenedGravityFieldInputs<'a, F> {
    pub mass: &'a FieldInstance<F>,
    pub gravitational_constant: f64,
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
        validate_settings(inputs.settings)?;
        evaluate_sources(
            inputs.mass.representation(),
            inputs.mass.representation().source_positions(),
            inputs.settings.gravitational_constant,
            Some(inputs.settings.softening),
        )
    }
}

impl<'a, F> Kernel<UnsoftenedGravityFieldInputs<'a, F>> for UnsoftenedGravityKernel
where
    F: MassSourceField,
{
    type Output = FieldInstance<GravitationalField>;
    type Error = GravityError;

    fn evaluate(
        &mut self,
        inputs: &UnsoftenedGravityFieldInputs<'a, F>,
    ) -> Result<Self::Output, Self::Error> {
        if inputs.mass.id().as_str() != MassField::DEFINITION_ID {
            return Err(GravityError::UnexpectedMassFieldId);
        }
        if !inputs.gravitational_constant.is_finite() || inputs.gravitational_constant < 0.0 {
            return Err(GravityError::InvalidGravitationalConstant);
        }
        evaluate_sources(
            inputs.mass.representation(),
            inputs.mass.representation().source_positions(),
            inputs.gravitational_constant,
            None,
        )
    }
}

fn evaluate_sources<F, I>(
    mass: &F,
    source_positions: I,
    gravitational_constant: f64,
    softening: Option<f64>,
) -> Result<FieldInstance<GravitationalField>, GravityError>
where
    F: MassSourceField,
    I: IntoIterator<Item = Vec3>,
{
    let mut sources = Vec::new();
    for position in source_positions {
        if !position.is_finite() {
            return Err(GravityError::InvalidSamplePosition);
        }
        if sources.iter().any(|(source, _)| *source == position) {
            continue;
        }
        let value = mass
            .sample(&position)?
            .ok_or(GravityError::MissingMassSample)?;
        if !value.is_finite() || value < 0.0 {
            return Err(GravityError::InvalidMassSample);
        }
        sources.push((position, value));
    }
    Ok(FieldInstance::new(
        FieldId::new(GravitationalField::DEFINITION_ID),
        GravitationalField {
            sources,
            gravitational_constant,
            softening,
        },
    ))
}
