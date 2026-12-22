use crate::{
    fields::gravity::GravitationalField,
    fields::mass::MassSourceField,
    gravity::{validate_settings, GravityError, GravitySettings, Vec3},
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

    pub fn evaluate<F>(
        mass: &F,
        settings: GravitySettings,
    ) -> Result<GravitationalField, GravityError>
    where
        F: MassSourceField,
    {
        validate_settings(settings)?;
        Self::evaluate_sources(
            mass,
            mass.source_positions(),
            settings.gravitational_constant,
            Some(settings.softening),
        )
    }
    pub fn evaluate_unsoftened<F>(
        mass: &F,
        gravitational_constant: f64,
    ) -> Result<GravitationalField, GravityError>
    where
        F: MassSourceField,
    {
        if !gravitational_constant.is_finite() || gravitational_constant < 0.0 {
            return Err(GravityError::InvalidGravitationalConstant);
        }
        Self::evaluate_sources(mass, mass.source_positions(), gravitational_constant, None)
    }
    fn evaluate_sources<F, I>(
        mass: &F,
        source_positions: I,
        gravitational_constant: f64,
        softening: Option<f64>,
    ) -> Result<GravitationalField, GravityError>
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
        Ok(GravitationalField {
            sources,
            gravitational_constant,
            softening,
        })
    }
}
