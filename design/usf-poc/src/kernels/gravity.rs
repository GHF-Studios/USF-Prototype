use crate::{
    fields::gravity::GravitationalField,
    gravity::{validate_bodies, validate_settings, GravityError, GravitySettings, Vec3},
    phenomena::PointMass,
};
use usf::field::FieldRead;

/// Ordinary typed Rust Kernel: the Field supplies mass, Phenomena source locations.
/// Unique source locations are sampled once, including coincident Phenomena.
pub struct GravityKernel;
impl GravityKernel {
    pub fn evaluate<F: FieldRead<Address = Vec3, Value = f64, Error = GravityError>>(
        mass: &F,
        phenomena: &[PointMass],
        settings: GravitySettings,
    ) -> Result<GravitationalField, GravityError> {
        validate_settings(settings)?;
        Self::evaluate_sources(
            mass,
            phenomena,
            settings.gravitational_constant,
            Some(settings.softening),
        )
    }
    pub fn evaluate_unsoftened<F: FieldRead<Address = Vec3, Value = f64, Error = GravityError>>(
        mass: &F,
        phenomena: &[PointMass],
        gravitational_constant: f64,
    ) -> Result<GravitationalField, GravityError> {
        if !gravitational_constant.is_finite() || gravitational_constant < 0.0 {
            return Err(GravityError::InvalidGravitationalConstant);
        }
        Self::evaluate_sources(mass, phenomena, gravitational_constant, None)
    }
    fn evaluate_sources<F: FieldRead<Address = Vec3, Value = f64, Error = GravityError>>(
        mass: &F,
        phenomena: &[PointMass],
        gravitational_constant: f64,
        softening: Option<f64>,
    ) -> Result<GravitationalField, GravityError> {
        validate_bodies(phenomena)?;
        let mut sources = Vec::new();
        for body in phenomena {
            if sources
                .iter()
                .any(|(position, _)| *position == body.position)
            {
                continue;
            }
            let value = mass
                .sample(&body.position)?
                .ok_or(GravityError::MissingMassSample)?;
            if !value.is_finite() || value < 0.0 {
                return Err(GravityError::NumericalOverflow);
            }
            sources.push((body.position, value));
        }
        Ok(GravitationalField {
            sources,
            gravitational_constant,
            softening,
        })
    }
}
