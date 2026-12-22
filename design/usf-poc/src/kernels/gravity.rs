use crate::{
    fields::gravity::GravitationalField,
    gravity::{validate_settings, GravityError, GravitySettings, Vec3},
};
use usf::field::FieldRead;

/// Ordinary typed Rust Kernel: the Field supplies mass, Phenomena source locations.
/// Unique source locations are sampled once, including coincident Phenomena.
pub struct GravityKernel;
impl GravityKernel {
    pub fn evaluate<F, I>(
        mass: &F,
        source_positions: I,
        settings: GravitySettings,
    ) -> Result<GravitationalField, GravityError>
    where
        F: FieldRead<Address = Vec3, Value = f64, Error = GravityError>,
        I: IntoIterator<Item = Vec3>,
    {
        validate_settings(settings)?;
        Self::evaluate_sources(
            mass,
            source_positions,
            settings.gravitational_constant,
            Some(settings.softening),
        )
    }
    pub fn evaluate_unsoftened<F, I>(
        mass: &F,
        source_positions: I,
        gravitational_constant: f64,
    ) -> Result<GravitationalField, GravityError>
    where
        F: FieldRead<Address = Vec3, Value = f64, Error = GravityError>,
        I: IntoIterator<Item = Vec3>,
    {
        if !gravitational_constant.is_finite() || gravitational_constant < 0.0 {
            return Err(GravityError::InvalidGravitationalConstant);
        }
        Self::evaluate_sources(mass, source_positions, gravitational_constant, None)
    }
    fn evaluate_sources<F, I>(
        mass: &F,
        source_positions: I,
        gravitational_constant: f64,
        softening: Option<f64>,
    ) -> Result<GravitationalField, GravityError>
    where
        F: FieldRead<Address = Vec3, Value = f64, Error = GravityError>,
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
